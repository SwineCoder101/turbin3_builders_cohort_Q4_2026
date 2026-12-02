use anchor_lang::error_code;

#[error_code]
pub enum StakingError {
    #[msg("NFT owner key mismatch")]
    InvalidOwner,
    #[msg("Invalid update authority")]
    InvalidAuthority,
    #[msg("NFT already staked")]
    AlreadyStaked,
    #[msg("NFT not staked")]
    NotStaked,
    #[msg("Invalid timestamp value")]
    InvalidTimestamp,
    #[msg("NFT freeze period not elapsed")]
    FreezePeriodNotElapsed,
    #[msg("Overflow")]
    Overflow,
    // ---------- Task 1 ----------
    #[msg("No rewards to claim yet")]
    NothingToClaim,
    #[msg("Collection total_staked attribute is not a valid number")]
    InvalidTotalStaked,
    // ---------- Task 2 ----------
    #[msg("Oracle state already matches the current time window")]
    OracleAlreadyUpToDate,
}
