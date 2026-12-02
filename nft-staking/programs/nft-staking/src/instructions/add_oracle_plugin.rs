use crate::seeds::*;
use crate::state::Oracle;
use anchor_lang::prelude::*;
use mpl_core::{
    instructions::AddCollectionExternalPluginAdapterV1CpiBuilder,
    types::{
        ExternalCheckResult, ExternalPluginAdapterInitInfo, HookableLifecycleEvent,
        OracleInitInfo, ValidationResultsOffset,
    },
    ID as MPL_CORE_ID,
};

/// `ExternalCheckResult` flag bits: bit 0 = can listen, 1 = can approve, 2 = can reject.
const CAN_REJECT: u32 = 1 << 2;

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

    /// Oracle PDA; typed so the plugin can't be attached before `init_oracle` has run.
    #[account(
        seeds = [ORACLE_SEED, collection.key().as_ref()],
        bump = oracle.bump
    )]
    pub oracle: Account<'info, Oracle>,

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
    pub fn add_oracle_plugin(&mut self, bumps: &AddOraclePluginBumps) -> Result<()> {
        let collection_key = self.collection.key();
        let signer_seeds: &[&[u8]] = &[
            UPDATE_AUTHORITY_SEED,
            collection_key.as_ref(),
            &[bumps.update_authority],
        ];

        AddCollectionExternalPluginAdapterV1CpiBuilder::new(
            &self.mpl_core_program.to_account_info(),
        )
        .collection(&self.collection.to_account_info())
        .payer(&self.payer.to_account_info())
        .authority(Some(&self.update_authority.to_account_info()))
        .system_program(&self.system_program.to_account_info())
        .init_info(ExternalPluginAdapterInitInfo::Oracle(OracleInitInfo {
            base_address: self.oracle.key(),
            init_plugin_authority: None,
            // Only veto transfers; Core skips the oracle for every other event.
            lifecycle_checks: vec![(
                HookableLifecycleEvent::Transfer,
                ExternalCheckResult { flags: CAN_REJECT },
            )],
            base_address_config: None,
            // Our Oracle is an Anchor account: skip the 8-byte discriminator.
            results_offset: Some(ValidationResultsOffset::Anchor),
        }))
        .invoke_signed(&[signer_seeds])?;

        Ok(())
    }
}
