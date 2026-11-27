use crate::constants::SECONDS_PER_DAY;
use crate::state::Config;
use crate::{errors::StakingError, seeds::*};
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

/// Task 1.1: Claim rewards without unstaking.
#[derive(Accounts)]
pub struct ClaimRewards<'info> {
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

impl<'info> ClaimRewards<'info> {
    /// Requirements:
    /// - Whole days since then * `points_per_stake`; if 0 -> `NothingToClaim`.
    pub fn claim_rewards(&mut self, _bumps: &ClaimRewardsBumps) -> Result<()> {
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

        require!(
            self.user_rewards_ata.amount >= 0,
            StakingError::NothingToClaim
        );

        let (_, fetched, _) = fetch_plugin::<BaseAssetV1, Attributes>(
            &self.nft.to_account_info(),
            PluginType::Attributes,
        )
        .map_err(|_| StakingError::NotStaked)?;

        let mut staked: Option<String> = None;
        let mut staked_at: Option<String> = None;
        let mut attribute_list: Vec<Attribute> = Vec::with_capacity(fetched.attribute_list.len());
        let mut last_claimed_at: Option<String> = None;

        for attribute in fetched.attribute_list {
            match attribute.key.as_str() {
                "staked" => staked = Some(attribute.value),
                "staked_at" => staked_at = Some(attribute.value),
                "last_claimed_at" => last_claimed_at = Some(attribute.value),
                _ => attribute_list.push(attribute),
            }
        }

        require!(staked.as_deref() == Some("true"), StakingError::NotStaked);

        let now = Clock::get()?.unix_timestamp;

        let staked_at: i64 = staked_at
            .ok_or(StakingError::InvalidTimestamp)?
            .parse()
            .map_err(|_| StakingError::InvalidTimestamp)?;

        let elapsed = now
            .checked_sub(staked_at)
            .ok_or(StakingError::InvalidTimestamp)?;
        require!(elapsed >= 0, StakingError::InvalidTimestamp);
        let staked_days = elapsed / SECONDS_PER_DAY;

        require!(
            staked_days >= self.config.freeze_period as i64,
            StakingError::FreezePeriodNotElapsed
        );

        attribute_list.push(Attribute {
            key: "last_claimed_at".to_string(),
            value: now.to_string(),
        });

        let amount_to_claim = (staked_days as u64)
            .checked_mul(self.config.points_per_stake as u64)
            .ok_or(StakingError::Overflow)?;

        let collection_key = self.collection.key();
        let config_seeds: &[&[u8]] = &[
            CONFIG_SEED,
            collection_key.as_ref(),
            &[self.config.config_bump],
        ];
        let signer: &[&[&[u8]]] = &[config_seeds];

        let cpi_ctx = CpiContext::new_with_signer(
            self.token_program.to_account_info(),
            MintToChecked {
                mint: self.rewards_mint.to_account_info(),
                to: self.user_rewards_ata.to_account_info(),
                authority: self.config.to_account_info(),
            },
            signer,
        );
        mint_to_checked(cpi_ctx, amount_to_claim, self.rewards_mint.decimals)?;

        Ok(())
    }
}
