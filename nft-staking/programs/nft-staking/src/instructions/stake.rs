use crate::constants::LAST_CLAIMED_AT_KEY;
use crate::errors::StakingError;
use crate::instructions::collection_stats;
use crate::seeds::*;
use crate::state::Config;
use anchor_lang::prelude::*;
use mpl_core::{
    accounts::{BaseAssetV1, BaseCollectionV1},
    fetch_plugin,
    instructions::{AddPluginV1CpiBuilder, UpdatePluginV1CpiBuilder},
    types::{
        Attribute, Attributes, BurnDelegate, FreezeDelegate, Plugin, PluginAuthority, PluginType,
        UpdateAuthority,
    },
    ID as MPL_CORE_ID,
};

#[derive(Accounts)]
pub struct Stake<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    /// CHECK: PDA Update authority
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
}

impl<'info> Stake<'info> {
    pub fn stake(&mut self, bumps: &StakeBumps) -> Result<()> {
        // Verify NFT owner, that the NFT belongs to this collection,
        // and that the collection is controlled by our PDA.
        let base_asset = BaseAssetV1::try_from(&self.nft.to_account_info())?;
        require_keys_eq!(
            base_asset.owner,
            self.user.key(),
            StakingError::InvalidOwner
        );
        require!(
            base_asset.update_authority == UpdateAuthority::Collection(self.collection.key()),
            StakingError::InvalidAuthority
        );
        let base_collection = BaseCollectionV1::try_from(&self.collection.to_account_info())?;
        require_keys_eq!(
            base_collection.update_authority,
            self.update_authority.key(),
            StakingError::InvalidAuthority
        );

        let collection_key = self.collection.key();
        let signer_seeds: &[&[u8]] = &[
            UPDATE_AUTHORITY_SEED,
            collection_key.as_ref(),
            &[bumps.update_authority],
        ];

        let now = Clock::get()?.unix_timestamp.to_string();

        // 1. Set `staked = true` and `staked_at = now` in the Attributes plugin.
        match fetch_plugin::<BaseAssetV1, Attributes>(
            &self.nft.to_account_info(),
            PluginType::Attributes,
        ) {
            Err(_) => {
                // First stake: add the Attributes plugin (managed by the update authority PDA,
                // so the owner cannot tamper with the staking attributes).
                AddPluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
                    .asset(&self.nft.to_account_info())
                    .collection(Some(&self.collection.to_account_info()))
                    .payer(&self.user.to_account_info())
                    .authority(Some(&self.update_authority.to_account_info()))
                    .system_program(&self.system_program.to_account_info())
                    .plugin(Plugin::Attributes(Attributes {
                        attribute_list: vec![
                            attr("staked", "true"),
                            attr("staked_at", &now),
                            attr(LAST_CLAIMED_AT_KEY, &now),
                        ],
                    }))
                    .init_authority(PluginAuthority::UpdateAuthority)
                    .invoke_signed(&[signer_seeds])?;
            }
            Ok((_, fetched, _)) => {
                // Re-stake: keep any unrelated attributes, overwrite ours.
                let mut attribute_list: Vec<Attribute> =
                    Vec::with_capacity(fetched.attribute_list.len() + 2);
                for attribute in fetched.attribute_list {
                    match attribute.key.as_str() {
                        "staked" => {
                            require!(attribute.value != "true", StakingError::AlreadyStaked)
                        }
                        "staked_at" | LAST_CLAIMED_AT_KEY => {}
                        _ => attribute_list.push(attribute),
                    }
                }
                attribute_list.push(attr("staked", "true"));
                attribute_list.push(attr("staked_at", &now));
                // Reset so claim_rewards / unstake only pay for this staking session.
                attribute_list.push(attr(LAST_CLAIMED_AT_KEY, &now));

                UpdatePluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
                    .asset(&self.nft.to_account_info())
                    .collection(Some(&self.collection.to_account_info()))
                    .payer(&self.user.to_account_info())
                    .authority(Some(&self.update_authority.to_account_info()))
                    .system_program(&self.system_program.to_account_info())
                    .plugin(Plugin::Attributes(Attributes { attribute_list }))
                    .invoke_signed(&[signer_seeds])?;
            }
        }

        // 2. Freeze the NFT in the user's wallet.
        match fetch_plugin::<BaseAssetV1, FreezeDelegate>(
            &self.nft.to_account_info(),
            PluginType::FreezeDelegate,
        ) {
            Err(_) => {
                // FreezeDelegate is owner-managed, so the owner adds it, but delegates
                // its authority to the update authority PDA so the program can thaw it later.
                AddPluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
                    .asset(&self.nft.to_account_info())
                    .collection(Some(&self.collection.to_account_info()))
                    .payer(&self.user.to_account_info())
                    .authority(Some(&self.user.to_account_info()))
                    .system_program(&self.system_program.to_account_info())
                    .plugin(Plugin::FreezeDelegate(FreezeDelegate { frozen: true }))
                    .init_authority(PluginAuthority::UpdateAuthority)
                    .invoke()?;
            }
            Ok(_) => {
                // Plugin already exists from a previous stake/unstake cycle: just re-freeze.
                UpdatePluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
                    .asset(&self.nft.to_account_info())
                    .collection(Some(&self.collection.to_account_info()))
                    .payer(&self.user.to_account_info())
                    .authority(Some(&self.update_authority.to_account_info()))
                    .system_program(&self.system_program.to_account_info())
                    .plugin(Plugin::FreezeDelegate(FreezeDelegate { frozen: true }))
                    .invoke_signed(&[signer_seeds])?;
            }
        }

        // 3. Delegate burning to the update authority PDA so `burn_staked_nft` can burn
        //    the asset. Owner-managed like FreezeDelegate, so the owner adds it. It stays
        //    on after unstake; the program only burns NFTs that are currently staked.
        if fetch_plugin::<BaseAssetV1, BurnDelegate>(
            &self.nft.to_account_info(),
            PluginType::BurnDelegate,
        )
        .is_err()
        {
            AddPluginV1CpiBuilder::new(&self.mpl_core_program.to_account_info())
                .asset(&self.nft.to_account_info())
                .collection(Some(&self.collection.to_account_info()))
                .payer(&self.user.to_account_info())
                .authority(Some(&self.user.to_account_info()))
                .system_program(&self.system_program.to_account_info())
                .plugin(Plugin::BurnDelegate(BurnDelegate {}))
                .init_authority(PluginAuthority::UpdateAuthority)
                .invoke()?;
        }

        collection_stats::adjust_total_staked(
            &self.mpl_core_program.to_account_info(),
            &self.collection.to_account_info(),
            &self.update_authority.to_account_info(),
            &self.user.to_account_info(),
            &self.system_program.to_account_info(),
            signer_seeds,
            1,
        )?;

        Ok(())
    }
}

fn attr(key: &str, value: &str) -> Attribute {
    Attribute {
        key: key.to_string(),
        value: value.to_string(),
    }
}
