use crate::errors::StakingError;
use crate::seeds::*;
use crate::state::Config;
use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenInterface};
use mpl_core::{accounts::BaseCollectionV1, ID as MPL_CORE_ID};

#[derive(Accounts)]
pub struct InitConfig<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    /// CHECK: Owned by mpl-core; deserialized and validated in the handler
    #[account(owner = MPL_CORE_ID)]
    pub collection: UncheckedAccount<'info>,

    /// CHECK: PDA Update authority
    #[account(
        seeds = [UPDATE_AUTHORITY_SEED, collection.key().as_ref()],
        bump
    )]
    pub update_authority: UncheckedAccount<'info>,

    #[account(
        init,
        payer = admin,
        space = 8 + Config::INIT_SPACE,
        seeds = [CONFIG_SEED, collection.key().as_ref()],
        bump
    )]
    pub config: Box<Account<'info, Config>>,

    #[account(
        init,
        payer = admin,
        mint::decimals = 6,
        mint::authority = config,
        seeds = [REWARDS_SEED, config.key().as_ref()],
        bump
    )]
    pub rewards_mint: InterfaceAccount<'info, Mint>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
}

impl InitConfig<'_> {
    pub fn init_config(
        &mut self,
        points_per_stake: u32,
        freeze_period: u8,
        bumps: &InitConfigBumps,
    ) -> Result<()> {
        // Collection must be a Core collection controlled by this program's PDA.
        let base_collection = BaseCollectionV1::try_from(&self.collection.to_account_info())?;
        require_keys_eq!(
            base_collection.update_authority,
            self.update_authority.key(),
            StakingError::InvalidAuthority
        );

        self.config.set_inner(Config {
            freeze_period,
            points_per_stake,
            rewards_bump: bumps.rewards_mint,
            config_bump: bumps.config,
        });

        Ok(())
    }
}
