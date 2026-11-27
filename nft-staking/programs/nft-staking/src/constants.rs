use anchor_lang::prelude::*;

pub const SECONDS_PER_DAY: i64 = 86_400;

// ---------- Task 1.2: Burn-to-Earn ----------

/// One-time bonus (reward-mint base units) minted when a staked NFT is burned,
/// on top of any rewards accrued so far.
#[constant]
pub const BURN_BONUS: u64 = 1_000_000_000; // 1,000 tokens (6 decimals)

// ---------- Task 1.3: Collection stats ----------

/// Attribute key on the Collection's Attributes plugin.
#[constant]
pub const TOTAL_STAKED_KEY: &str = "total_staked";

// ---------- Task 1.1: Claim rewards ----------

/// Asset attribute recording the last time rewards were paid out
/// (claim or unstake), so the same days are never paid twice.
#[constant]
pub const LAST_CLAIMED_AT_KEY: &str = "last_claimed_at";

// ---------- Task 2: Oracle time-based transfer ----------

/// Transfers are allowed in [TRANSFER_WINDOW_START_HOUR, TRANSFER_WINDOW_END_HOUR) UTC.
#[constant]
pub const TRANSFER_WINDOW_START_HOUR: u8 = 9;
#[constant]
pub const TRANSFER_WINDOW_END_HOUR: u8 = 17;

/// Reward (reward-mint base units) paid to whoever cranks `update_oracle`
/// when it actually flips the transfer state.
#[constant]
pub const CRANK_REWARD: u64 = 1_000_000; // 1 token (6 decimals)
