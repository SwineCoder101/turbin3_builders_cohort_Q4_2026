pub mod collection_stats;
pub mod create_collection;
pub mod init_config;
pub mod mint_nft;
pub mod stake;
pub mod unstake;

// Task 1
pub mod burn_staked_nft;
pub mod claim_rewards;

// Task 2
pub mod add_oracle_plugin;
pub mod init_oracle;
pub mod transfer_nft;
pub mod update_oracle;

pub use create_collection::*;
pub use init_config::*;
pub use mint_nft::*;
pub use stake::*;
pub use unstake::*;

pub use burn_staked_nft::*;
pub use claim_rewards::*;

pub use add_oracle_plugin::*;
pub use init_oracle::*;
pub use transfer_nft::*;
pub use update_oracle::*;
