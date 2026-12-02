use crate::constants::TOTAL_STAKED_KEY;
use crate::errors::StakingError;
use anchor_lang::prelude::*;
use mpl_core::{
    accounts::BaseCollectionV1,
    fetch_plugin,
    instructions::{AddCollectionPluginV1CpiBuilder, UpdateCollectionPluginV1CpiBuilder},
    types::{Attribute, Attributes, Plugin, PluginAuthority, PluginType},
};

/// Task 1.3: shared helper used by `stake` (+1), `unstake` (-1) and `burn_staked_nft` (-1).
///
/// - Reads the collection's Attributes plugin (it may not exist yet).
/// - Applies `delta` to `TOTAL_STAKED_KEY` (missing = 0) with checked math;
///   going below zero is an error.
/// - Adds the plugin (first time) or updates it, keeping any other attributes,
///   signed by the update authority PDA (`signer_seeds`).
#[allow(clippy::too_many_arguments)]
pub fn adjust_total_staked<'info>(
    mpl_core_program: &AccountInfo<'info>,
    collection: &AccountInfo<'info>,
    update_authority: &AccountInfo<'info>,
    payer: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    signer_seeds: &[&[u8]],
    delta: i64,
) -> Result<()> {
    let existing = fetch_plugin::<BaseCollectionV1, Attributes>(collection, PluginType::Attributes)
        .ok()
        .map(|(_, attributes, _)| attributes.attribute_list);
    let plugin_exists = existing.is_some();

    // Split out the current count, keeping every other attribute as-is.
    let mut current: u64 = 0;
    let mut attribute_list: Vec<Attribute> = Vec::new();
    for attribute in existing.unwrap_or_default() {
        if attribute.key == TOTAL_STAKED_KEY {
            current = attribute
                .value
                .parse()
                .map_err(|_| StakingError::InvalidTotalStaked)?;
        } else {
            attribute_list.push(attribute);
        }
    }

    let updated = current
        .checked_add_signed(delta)
        .ok_or(StakingError::Overflow)?;
    attribute_list.push(Attribute {
        key: TOTAL_STAKED_KEY.to_string(),
        value: updated.to_string(),
    });
    let plugin = Plugin::Attributes(Attributes { attribute_list });

    if plugin_exists {
        UpdateCollectionPluginV1CpiBuilder::new(mpl_core_program)
            .collection(collection)
            .payer(payer)
            .authority(Some(update_authority))
            .system_program(system_program)
            .plugin(plugin)
            .invoke_signed(&[signer_seeds])?;
    } else {
        AddCollectionPluginV1CpiBuilder::new(mpl_core_program)
            .collection(collection)
            .payer(payer)
            .authority(Some(update_authority))
            .system_program(system_program)
            .plugin(plugin)
            .init_authority(PluginAuthority::UpdateAuthority)
            .invoke_signed(&[signer_seeds])?;
    }

    Ok(())
}
