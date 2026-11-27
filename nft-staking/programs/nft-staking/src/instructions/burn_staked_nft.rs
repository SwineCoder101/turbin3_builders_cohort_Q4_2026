use crate::seeds::*;
use crate::state::Config;
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};
use mpl_core::ID as MPL_CORE_ID;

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
    /// - Burn the NFT via the BurnDelegate plugin (authority = update authority PDA),
    ///   which `stake` must add (see TODO in stake.rs).
    ///   Hint: a frozen asset can't be burned; thaw it first.
    /// - Decrement the collection's `total_staked` (Task 1.3).
    pub fn burn_staked_nft(&mut self, _bumps: &BurnStakedNftBumps) -> Result<()> {
        todo!("Task 1.2: burn_staked_nft")
    }
}
