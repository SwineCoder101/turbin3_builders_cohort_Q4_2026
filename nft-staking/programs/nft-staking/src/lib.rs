use anchor_lang::prelude::*;
use instructions::*;

pub mod constants;
mod errors;
mod instructions;
pub mod seeds;
mod state;

declare_id!("78hdgF289tsahHfNS9LRqNFJiwDADVDADQ5K23eisSTP");

#[program]
pub mod nft_staking {
    use super::*;

    pub fn create_collection(
        ctx: Context<CreateCollection>,
        name: String,
        uri: String,
    ) -> Result<()> {
        ctx.accounts.create_collection(name, uri, &ctx.bumps)
    }

    pub fn mint_nft(ctx: Context<MintNft>, name: String, uri: String) -> Result<()> {
        ctx.accounts.mint_nft(name, uri, &ctx.bumps)
    }

    pub fn init_config(
        ctx: Context<InitConfig>,
        points_per_stake: u32,
        freeze_period: u8,
    ) -> Result<()> {
        ctx.accounts
            .init_config(points_per_stake, freeze_period, &ctx.bumps)
    }

    pub fn stake(ctx: Context<Stake>) -> Result<()> {
        ctx.accounts.stake(&ctx.bumps)
    }

    pub fn unstake(ctx: Context<Unstake>) -> Result<()> {
        ctx.accounts.unstake(&ctx.bumps)
    }

    // ---------- Task 1: Core plugins ----------

    pub fn claim_rewards(ctx: Context<ClaimRewards>) -> Result<()> {
        ctx.accounts.claim_rewards(&ctx.bumps)
    }

    pub fn burn_staked_nft(ctx: Context<BurnStakedNft>) -> Result<()> {
        ctx.accounts.burn_staked_nft(&ctx.bumps)
    }

    // ---------- Task 2: Oracle plugin ----------

    pub fn init_oracle(ctx: Context<InitOracle>) -> Result<()> {
        ctx.accounts.init_oracle(&ctx.bumps)
    }

    pub fn add_oracle_plugin(ctx: Context<AddOraclePlugin>) -> Result<()> {
        ctx.accounts.add_oracle_plugin(&ctx.bumps)
    }

    pub fn update_oracle(ctx: Context<UpdateOracle>) -> Result<()> {
        ctx.accounts.update_oracle()
    }

    pub fn transfer_nft(ctx: Context<TransferNft>) -> Result<()> {
        ctx.accounts.transfer_nft()
    }
}
