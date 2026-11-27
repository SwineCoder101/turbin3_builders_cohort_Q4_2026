//! PDA seed prefixes. Every PDA in the program is derived from one of these.

use anchor_lang::prelude::*;

/// Collection update authority: ["update_authority", collection]
#[constant]
pub const UPDATE_AUTHORITY_SEED: &[u8] = b"update_authority";

/// Staking config: ["config", collection]
#[constant]
pub const CONFIG_SEED: &[u8] = b"config";

/// Rewards mint: ["rewards", config]
#[constant]
pub const REWARDS_SEED: &[u8] = b"rewards";

/// Transfer-window oracle: ["oracle", collection]
#[constant]
pub const ORACLE_SEED: &[u8] = b"oracle";
