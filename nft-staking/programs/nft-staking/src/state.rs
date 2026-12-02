use anchor_lang::prelude::*;
use crate::constants::{SECONDS_PER_DAY, TRANSFER_WINDOW_END_HOUR, TRANSFER_WINDOW_START_HOUR};

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub freeze_period: u8,
    pub points_per_stake: u32,
    pub rewards_bump: u8,
    pub config_bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum ExternalValidationResult {
    Approved,
    Rejected,
    Pass,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum OracleValidation {
    Uninitialized,
    V1 {
        create: ExternalValidationResult,
        transfer: ExternalValidationResult,
        burn: ExternalValidationResult,
        update: ExternalValidationResult,
    },
}

#[account]
#[derive(InitSpace)]
pub struct Oracle {
    pub validation: OracleValidation,
    pub bump: u8,
}

impl OracleValidation {
    /// What the oracle should say at `unix_timestamp`: Transfer is Approved inside
    /// [TRANSFER_WINDOW_START_HOUR, TRANSFER_WINDOW_END_HOUR) UTC, Rejected otherwise.
    /// Every other lifecycle event is Pass (the plugin only checks transfers).
    pub fn for_time(unix_timestamp: i64) -> Self {
        let hour = (unix_timestamp.rem_euclid(SECONDS_PER_DAY) / 3_600) as u8;
        let transfer = if (TRANSFER_WINDOW_START_HOUR..TRANSFER_WINDOW_END_HOUR).contains(&hour) {
            ExternalValidationResult::Approved
        } else {
            ExternalValidationResult::Rejected
        };
        OracleValidation::V1 {
            create: ExternalValidationResult::Pass,
            transfer,
            burn: ExternalValidationResult::Pass,
            update: ExternalValidationResult::Pass,
        }
    }
}
