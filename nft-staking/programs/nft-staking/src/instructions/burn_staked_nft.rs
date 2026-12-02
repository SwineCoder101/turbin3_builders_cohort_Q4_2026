use crate::constants::{BURN_BONUS, LAST_CLAIMED_AT_KEY, SECONDS_PER_DAY};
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
    instructions::{BurnV1CpiBuilder, UpdatePluginV1CpiBuilder},
    types::{Attributes, FreezeDelegate, Plugin, PluginType, UpdateAuthority},
    ID as MPL_CORE_ID,
};

/// Task 1.2: Burn-to-Earn with BurnDelegate.
#[derive(Accounts)]
pub struct BurnStakedNft<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    /// CHECK: PDA Update authority (BurnDelegate / FreezeDelegate authority)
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

impl<'info> BurnStakedNft<'info> {
    /// Requirements:
    /// - Same owner / collection / update-authority checks as `unstake`.
    /// - NFT must be staked, else `NotStaked`.
    /// - Reward = unclaimed accrued rewards + `BURN_BONUS`; mint to `user_rewards_ata`.
    /// - Burn the NFT via the BurnDelegate plugin (authority = update authority PDA).
    ///   A frozen asset can't be burned, so thaw it first.
    /// - No freeze-period check: burning is allowed at any time.
    pub fn burn_staked_nft(&mut self, bumps: &BurnStakedNftBumps) -> Result<()> {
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

        // 1. Read the staking attributes.
        let (_, fetched, _) = fetch_plugin::<BaseAssetV1, Attributes>(
            &self.nft.to_account_info(),
            PluginType::Attributes,
        )
        .map_err(|_| StakingError::NotStaked)?;

        let mut staked: Option<String> = None;
        let mut staked_at: Option<String> = None;
        let mut last_claimed_at: Option<String> = None;
        for attribute in fetched.attribute_list {
            match attribute.key.as_str() {
                "staked" => staked = Some(attribute.value),
                "staked_at" => staked_at = Some(attribute.value),
                LAST_CLAIMED_AT_KEY => last_claimed_at = Some(attribute.value),
                _ => {}
            }
        }
        require!(staked.as_deref() == Some("true"), StakingError::NotStaked);

        let staked_at = parse_timestamp(staked_at)?;
        // Older stakes may not have last_claimed_at yet: fall back to staked_at.
        let accrue_from = match last_claimed_at {
            Some(v) => staked_at.max(parse_timestamp(Some(v))?),
            None => staked_at,
        };

        // 2. Unclaimed whole days + the burn bonus.
        let now = Clock::get()?.unix_timestamp;
        let unpaid = now
            .checked_sub(accrue_from)
            .ok_or(StakingError::InvalidTimestamp)?;
        require!(unpaid >= 0, StakingError::InvalidTimestamp);
        let days = unpaid / SECONDS_PER_DAY;

        let amount = (days as u64)
            .checked_mul(self.config.points_per_stake as u64)
            .and_then(|r| r.checked_add(BURN_BONUS))
            .ok_or(StakingError::Overflow)?;

        let collection_key = self.collection.key();
        let ua_seeds: &[&[u8]] = &[
            UPDATE_AUTHORITY_SEED,
            collection_key.as_ref(),
            &[bumps.update_authority],
        ];

        // 3. Thaw, then burn through the BurnDelegate (both held by the PDA).
        UpdatePluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
            .asset(&self.nft.to_account_info())
            .collection(Some(&self.collection.to_account_info()))
            .payer(&self.user.to_account_info())
            .authority(Some(&self.update_authority.to_account_info()))
            .system_program(&self.system_program.to_account_info())
            .plugin(Plugin::FreezeDelegate(FreezeDelegate { frozen: false }))
            .invoke_signed(&[ua_seeds])?;

        BurnV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
            .asset(&self.nft.to_account_info())
            .collection(Some(&self.collection.to_account_info()))
            .payer(&self.user.to_account_info())
            .authority(Some(&self.update_authority.to_account_info()))
            .system_program(Some(&self.system_program.to_account_info()))
            .invoke_signed(&[ua_seeds])?;

        collection_stats::adjust_total_staked(
            &self.mpl_core_program.to_account_info(),
            &self.collection.to_account_info(),
            &self.update_authority.to_account_info(),
            &self.user.to_account_info(),
            &self.system_program.to_account_info(),
            ua_seeds,
            -1,
        )?;

        // 4. Mint rewards + bonus.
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

        Ok(())
    }
}

fn parse_timestamp(value: Option<String>) -> Result<i64> {
    value
        .ok_or(StakingError::InvalidTimestamp)?
        .parse()
        .map_err(|_| error!(StakingError::InvalidTimestamp))
}
