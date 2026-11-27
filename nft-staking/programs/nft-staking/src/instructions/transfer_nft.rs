use crate::seeds::*;
use anchor_lang::prelude::*;
use mpl_core::ID as MPL_CORE_ID;

/// Task 2: transfer an NFT; Core consults the Oracle plugin on the collection.
#[derive(Accounts)]
pub struct TransferNft<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    /// CHECK: any wallet can receive the NFT
    pub new_owner: UncheckedAccount<'info>,

    /// CHECK: NFT account will be checked by the mpl core program
    #[account(mut, owner = MPL_CORE_ID)]
    pub nft: UncheckedAccount<'info>,

    /// CHECK: Collection account will be checked by the mpl core program
    #[account(mut, owner = MPL_CORE_ID)]
    pub collection: UncheckedAccount<'info>,

    /// CHECK: Oracle PDA; Core must be able to read it during the transfer lifecycle check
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

impl<'info> TransferNft<'info> {
    /// Requirements:
    /// - CPI `TransferV1` with `user` as owner/authority and `new_owner` as recipient.
    /// - Pass the oracle account to Core (e.g. as a remaining account on the CPI)
    ///   so the external plugin can validate; Core rejects outside the window.
    pub fn transfer_nft(&mut self) -> Result<()> {
        todo!("Task 2: transfer_nft")
    }
}
