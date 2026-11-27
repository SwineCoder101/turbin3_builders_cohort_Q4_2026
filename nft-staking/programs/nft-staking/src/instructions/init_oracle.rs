use crate::seeds::*;
use crate::state::Oracle;
use anchor_lang::prelude::*;
use mpl_core::ID as MPL_CORE_ID;

/// Task 2: create the Oracle account that Core reads transfer validation from.
#[derive(Accounts)]
pub struct InitOracle<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: Owned by mpl-core; must be controlled by our update authority PDA
    #[account(owner = MPL_CORE_ID)]
    pub collection: UncheckedAccount<'info>,

    #[account(
        init,
        payer = payer,
        space = 8 + Oracle::INIT_SPACE,
        seeds = [ORACLE_SEED, collection.key().as_ref()],
        bump
    )]
    pub oracle: Account<'info, Oracle>,

    pub system_program: Program<'info, System>,
}

impl<'info> InitOracle<'info> {
    /// Requirements:
    /// - Validate the collection is controlled by our update authority PDA.
    /// - Initialise `validation` to `V1 { create: Pass, transfer: <current window>, burn: Pass, update: Pass }`
    ///   where transfer is Approved inside the UTC window, Rejected outside it.
    /// - Store the bump.
    pub fn init_oracle(&mut self, _bumps: &InitOracleBumps) -> Result<()> {
        todo!("Task 2: init_oracle")
    }
}
