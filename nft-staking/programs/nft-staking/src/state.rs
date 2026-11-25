use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub freeze_period: u8,
    pub points_per_stake: u32,
    pub rewards_bump: u8,
    pub config_bump: u8,
}
