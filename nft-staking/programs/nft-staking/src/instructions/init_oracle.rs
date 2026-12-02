use crate::errors::StakingError;
use crate::seeds::*;
use crate::state::{Oracle, OracleValidation};
use anchor_lang::prelude::*;
use mpl_core::{accounts::BaseCollectionV1, ID as MPL_CORE_ID};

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
    pub fn init_oracle(&mut self, bumps: &InitOracleBumps) -> Result<()> {
        // Only collections whose update authority is our PDA can get an oracle.
        let base_collection = BaseCollectionV1::try_from(&self.collection.to_account_info())?;
        let (expected_update_authority, _) = Pubkey::find_program_address(
            &[UPDATE_AUTHORITY_SEED, self.collection.key().as_ref()],
            &crate::ID,
        );
        require_keys_eq!(
            base_collection.update_authority,
            expected_update_authority,
            StakingError::InvalidAuthority
        );

        self.oracle.set_inner(Oracle {
            validation: OracleValidation::for_time(Clock::get()?.unix_timestamp),
            bump: bumps.oracle,
        });

        Ok(())
    }
}
