use crate::seeds::*;
use anchor_lang::prelude::*;
use mpl_core::ID as MPL_CORE_ID;

/// Task 2: attach the Oracle external plugin adapter to the collection.
#[derive(Accounts)]
pub struct AddOraclePlugin<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: PDA Update authority (signs the CPI)
    #[account(
        seeds = [UPDATE_AUTHORITY_SEED, collection.key().as_ref()],
        bump
    )]
    pub update_authority: UncheckedAccount<'info>,

    /// CHECK: Collection account will be checked by the mpl core program
    #[account(mut, owner = MPL_CORE_ID)]
    pub collection: UncheckedAccount<'info>,

    /// CHECK: Oracle PDA, must already be initialised via `init_oracle`
    #[account(
        seeds = [ORACLE_SEED, collection.key().as_ref()],
        bump
    )]
    pub oracle: UncheckedAccount<'info>,

    /// CHECK: This is the ID of the Metaplex Core program
    #[account(address = MPL_CORE_ID)]
    pub mpl_core_program: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

impl<'info> AddOraclePlugin<'info> {
    /// Requirements:
    /// - CPI `AddCollectionExternalPluginAdapterV1` signed by the update authority PDA.
    /// - `ExternalPluginAdapterInitInfo::Oracle(OracleInitInfo { .. })` with:
    ///   - `base_address` = oracle PDA
    ///   - `lifecycle_checks` = [(Transfer, CAN_REJECT)]
    ///   - `results_offset` = `ValidationResultsOffset::Anchor`
    pub fn add_oracle_plugin(&mut self, _bumps: &AddOraclePluginBumps) -> Result<()> {
        todo!("Task 2: add_oracle_plugin")
    }
}
