use crate::seeds::*;
use crate::state::{Config, Oracle};
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};

/// Task 2: permissionless crank that syncs the oracle with the current UTC hour.
#[derive(Accounts)]
pub struct UpdateOracle<'info> {
    /// Anyone can crank.
    #[account(mut)]
    pub cranker: Signer<'info>,

    /// CHECK: only used for PDA derivation
    pub collection: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [ORACLE_SEED, collection.key().as_ref()],
        bump = oracle.bump
    )]
    pub oracle: Account<'info, Oracle>,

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
        payer = cranker,
        associated_token::mint = rewards_mint,
        associated_token::authority = cranker,
        associated_token::token_program = token_program,
    )]
    pub cranker_rewards_ata: InterfaceAccount<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
}

impl<'info> UpdateOracle<'info> {
    /// Requirements:
    /// - Read `Clock::unix_timestamp`, compute the UTC hour.
    /// - Desired transfer state: Approved in
    ///   [TRANSFER_WINDOW_START_HOUR, TRANSFER_WINDOW_END_HOUR), Rejected otherwise.
    /// - If it already matches -> `OracleAlreadyUpToDate` (no reward for useless cranks).
    /// - Otherwise write the new state and mint `CRANK_REWARD` to the cranker.
    pub fn update_oracle(&mut self) -> Result<()> {
        todo!("Task 2: update_oracle")
    }
}
