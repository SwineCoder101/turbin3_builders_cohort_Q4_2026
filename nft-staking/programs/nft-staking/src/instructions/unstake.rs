use crate::constants::{LAST_CLAIMED_AT_KEY, SECONDS_PER_DAY};
use crate::errors::StakingError;
use crate::instructions::collection_stats;
use crate::seeds::*;
use crate::state::Config;
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{mint_to_checked, Mint, MintToChecked, TokenAccount, TokenInterface},
};
use mpl_core::{
    accounts::{BaseAssetV1, BaseCollectionV1},
    fetch_plugin,
    instructions::UpdatePluginV1CpiBuilder,
    types::{Attribute, Attributes, FreezeDelegate, Plugin, PluginType, UpdateAuthority},
    ID as MPL_CORE_ID,
};

#[derive(Accounts)]
pub struct Unstake<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    /// CHECK: PDA Update authority
    #[account(
        seeds = [UPDATE_AUTHORITY_SEED, collection.key().as_ref()],
        bump
    )]
    pub update_authority: UncheckedAccount<'info>,

    #[account(
        seeds = [CONFIG_SEED, collection.key().as_ref()],
        bump = config.config_bump
    )]
    pub config: Account<'info, Config>,

    #[account(
        mut,
        seeds = [REWARDS_SEED, config.key().as_ref()],
        bump = config.rewards_bump
    )]
    pub rewards_mint: InterfaceAccount<'info, Mint>,

    #[account(
        init_if_needed,
        payer = user,
        associated_token::mint = rewards_mint,
        associated_token::authority = user,
        associated_token::token_program = token_program,
    )]
    pub user_rewards_ata: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: NFT account will be checked by the mpl core program
    #[account(mut, owner = MPL_CORE_ID)]
    pub nft: UncheckedAccount<'info>,

    /// CHECK: Collection account will be checked by the mpl core program
    #[account(mut, owner = MPL_CORE_ID)]
    pub collection: UncheckedAccount<'info>,

    /// CHECK: This is the ID of the Metaplex Core program
    #[account(address = MPL_CORE_ID)]
    pub mpl_core_program: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
}

impl<'info> Unstake<'info> {
    pub fn unstake(&mut self, bumps: &UnstakeBumps) -> Result<()> {
        // Same ownership / collection checks as stake.
        let base_asset = BaseAssetV1::try_from(&self.nft.to_account_info())?;
        require_keys_eq!(
            base_asset.owner,
            self.user.key(),
            StakingError::InvalidOwner
        );
        require!(
            base_asset.update_authority == UpdateAuthority::Collection(self.collection.key()),
            StakingError::InvalidAuthority
        );
        let base_collection = BaseCollectionV1::try_from(&self.collection.to_account_info())?;
        require_keys_eq!(
            base_collection.update_authority,
            self.update_authority.key(),
            StakingError::InvalidAuthority
        );

        let collection_key = self.collection.key();
        let signer_seeds: &[&[u8]] = &[
            UPDATE_AUTHORITY_SEED,
            collection_key.as_ref(),
            &[bumps.update_authority],
        ];

        let now = Clock::get()?.unix_timestamp;

        // 1. Read staking attributes; reset them to the "unstaked" state.
        let (_, fetched, _) = fetch_plugin::<BaseAssetV1, Attributes>(
            &self.nft.to_account_info(),
            PluginType::Attributes,
        )
        .map_err(|_| StakingError::NotStaked)?;

        let mut staked: Option<String> = None;
        let mut staked_at: Option<String> = None;
        let mut last_claimed_at: Option<String> = None;
        let mut attribute_list: Vec<Attribute> = Vec::with_capacity(fetched.attribute_list.len());
        for attribute in fetched.attribute_list {
            match attribute.key.as_str() {
                "staked" => staked = Some(attribute.value),
                "staked_at" => staked_at = Some(attribute.value),
                LAST_CLAIMED_AT_KEY => last_claimed_at = Some(attribute.value),
                _ => attribute_list.push(attribute),
            }
        }
        require!(staked.as_deref() == Some("true"), StakingError::NotStaked);

        let staked_at: i64 = staked_at
            .ok_or(StakingError::InvalidTimestamp)?
            .parse()
            .map_err(|_| StakingError::InvalidTimestamp)?;

        // Rewards accrue from the later of staked_at and the last claim.
        // Older stakes may not have last_claimed_at yet: fall back to staked_at.
        let accrue_from = match last_claimed_at {
            Some(v) => staked_at.max(
                v.parse::<i64>()
                    .map_err(|_| StakingError::InvalidTimestamp)?,
            ),
            None => staked_at,
        };

        // 2. Enforce the freeze period (measured from staked_at).
        let elapsed = now
            .checked_sub(staked_at)
            .ok_or(StakingError::InvalidTimestamp)?;
        require!(elapsed >= 0, StakingError::InvalidTimestamp);
        require!(
            elapsed / SECONDS_PER_DAY >= self.config.freeze_period as i64,
            StakingError::FreezePeriodNotElapsed
        );

        // Whole days not yet paid out.
        let unpaid = now
            .checked_sub(accrue_from)
            .ok_or(StakingError::InvalidTimestamp)?;
        require!(unpaid >= 0, StakingError::InvalidTimestamp);
        let staked_days = unpaid / SECONDS_PER_DAY;

        attribute_list.push(Attribute {
            key: "staked".to_string(),
            value: "false".to_string(),
        });
        attribute_list.push(Attribute {
            key: "staked_at".to_string(),
            value: "0".to_string(),
        });
        attribute_list.push(Attribute {
            key: LAST_CLAIMED_AT_KEY.to_string(),
            value: now.to_string(),
        });

        UpdatePluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
            .asset(&self.nft.to_account_info())
            .collection(Some(&self.collection.to_account_info()))
            .payer(&self.user.to_account_info())
            .authority(Some(&self.update_authority.to_account_info()))
            .system_program(&self.system_program.to_account_info())
            .plugin(Plugin::Attributes(Attributes { attribute_list }))
            .invoke_signed(&[signer_seeds])?;

        // 3. Thaw the NFT.
        UpdatePluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
            .asset(&self.nft.to_account_info())
            .collection(Some(&self.collection.to_account_info()))
            .payer(&self.user.to_account_info())
            .authority(Some(&self.update_authority.to_account_info()))
            .system_program(&self.system_program.to_account_info())
            .plugin(Plugin::FreezeDelegate(FreezeDelegate { frozen: false }))
            .invoke_signed(&[signer_seeds])?;

        collection_stats::adjust_total_staked(
            &self.mpl_core_program.to_account_info(),
            &self.collection.to_account_info(),
            &self.update_authority.to_account_info(),
            &self.user.to_account_info(),
            &self.system_program.to_account_info(),
            signer_seeds,
            -1,
        )?;

        // 4. Mint rewards: points_per_stake per full day staked.
        let amount = (staked_days as u64)
            .checked_mul(self.config.points_per_stake as u64)
            .ok_or(StakingError::Overflow)?;

        if amount > 0 {
            let config_seeds: &[&[u8]] = &[
                CONFIG_SEED,
                collection_key.as_ref(),
                &[self.config.config_bump],
            ];
            let config_signer: &[&[&[u8]]] = &[config_seeds];
            let cpi_ctx = CpiContext::new_with_signer(
                self.token_program.to_account_info(),
                MintToChecked {
                    mint: self.rewards_mint.to_account_info(),
                    to: self.user_rewards_ata.to_account_info(),
                    authority: self.config.to_account_info(),
                },
                config_signer,
            );
            mint_to_checked(cpi_ctx, amount, self.rewards_mint.decimals)?;
        }

        Ok(())
    }
}
