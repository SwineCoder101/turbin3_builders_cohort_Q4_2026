use anchor_lang::prelude::*;

/// Task 1.3: shared helper used by `stake` (+1), `unstake` (-1) and `burn_staked_nft` (-1).
///
/// Requirements:
/// - Read the collection's Attributes plugin (it may not exist yet).
/// - Apply `delta` to `TOTAL_STAKED_KEY` (missing = 0), using checked math.
/// - Add the plugin (first time) or update it, keeping any other attributes,
///   signed by the update authority PDA (`signer_seeds`).
#[allow(clippy::too_many_arguments)]
pub fn adjust_total_staked<'info>(
    _mpl_core_program: &AccountInfo<'info>,
    _collection: &AccountInfo<'info>,
    _update_authority: &AccountInfo<'info>,
    _payer: &AccountInfo<'info>,
    _system_program: &AccountInfo<'info>,
    _signer_seeds: &[&[u8]],
    _delta: i64,
) -> Result<()> {
    todo!("Task 1.3: adjust_total_staked")
}
