# Constant-Product AMM (CPMM)

A Solana constant-product automated market maker built with Anchor 1.2.2.

Liquidity providers (LPs) deposit two tokens, X and Y, into a pool and receive LP tokens. Traders swap X for Y (or Y for X) against the pool, paying a fee. The fee is split between the LPs (it stays in the pool) and the protocol (it goes to a treasury).

## Roles

| Role | What they do |
|---|---|
| **Pool authority** | Creates the pool, sets the fees, initializes the treasury |
| **Liquidity provider (LP)** | Deposits X and Y, receives LP tokens, earns swap fees, withdraws |
| **Trader** | Swaps one token for the other |

## Accounts

| Account | Type | Seeds / derivation | Purpose |
|---|---|---|---|
| `config` | PDA | `["config", seed (u64 LE)]` | Pool settings: mints, fees, authority, bumps |
| `mint_lp` | PDA mint | `["lp", config]` | LP token. Mint authority: `config` |
| `vault_x`, `vault_y` | ATAs | owner = `config` | Pool reserves of X and Y |
| `treasury` | PDA | `["treasury", config]` | Protocol fee settings |
| `treasury_ata_x`, `treasury_ata_y` | ATAs | owner = `treasury` | Collected protocol fees |

```rust
pub struct Config {
    pub seed: u64,
    pub authority: Option<Pubkey>,
    pub mint_x: Pubkey,
    pub mint_y: Pubkey,
    pub fee: u16,              // total swap fee, bps
    pub withdraw_lp_fee: u16,  // stored, not yet used
    pub locked: bool,
    pub config_bump: u8,
    pub lp_bump: u8,
}

pub struct Treasury {
    pub config: Pubkey,
    pub authority: Pubkey,
    pub protocol_fee_bps: u16, // protocol's part of `fee`, <= config.fee
    pub bump: u8,
}
```

## How a constant-product AMM works

### The invariant

The pool holds reserves `x` and `y`. Swaps must keep their product from decreasing:

```
x · y = k
```

The price is the ratio of the reserves. A pool with 200 X and 200 Y prices 1 X = 1 Y. Buying Y makes Y scarcer in the pool, so each extra unit costs more (price impact). Large trades relative to the pool move the price more.

### Swap output

For `a` tokens of X in, with a fee of `f` bps:

```
a_after_fee = a · (10,000 − f) / 10,000
y_out       = y − k / (x + a_after_fee)
```

The output is priced on `a_after_fee`, but the pool keeps more than that, so `k` grows with every swap. That growth is the LPs' yield.

### LP tokens

An LP token is a proportional claim on the pool:

```
share = lp_amount / lp_supply
x_out = x · share
y_out = y · share
```

- **Deposits** must match the pool's current ratio. The LP chooses how many LP tokens to mint, and the program calculates the X and Y to pay in.
- **Withdrawals** pay out a proportional slice of the *current* reserves. Fees earned since the deposit are included automatically. No per-LP accounting is needed.
- The **first deposit** sets the starting price, since there is no ratio yet.

### Fee split

```
trader pays amount_in
 ├─ protocol cut = amount_in · protocol_fee_bps / 10,000  → treasury
 └─ the rest                                              → vault (includes the LPs' share of the fee)
```

With `fee = 30` and `protocol_fee_bps = 5`, LPs earn 25 bps and the protocol 5 bps of every swap. The trader's price depends only on `fee`, not on how it's split.

### Worked example

A pool with 200 X, 200 Y and 100 LP; `fee = 30`, `protocol_fee_bps = 5`.

1. **Swap 10 X for Y:**
   - `a_after_fee = 10 × 0.997 = 9.97`
   - `y_out = 200 − 40,000 / 209.97 ≈ 9.4966 Y`
   - Protocol cut `= 10 × 0.0005 = 0.005 X` → treasury
   - The vault receives `9.995 X`
   - Reserves: **209.995 X, 190.5034 Y**. `k` rose from 40,000 to about 40,004.76.
2. **An LP burns 50 LP (half the supply):**
   - Receives `104.9975 X + 95.2517 Y`. That's half of the current reserves, including half of the LPs' share of the fee.

## Instruction flow

### Lifecycle

```mermaid
flowchart LR
    A[initialize] --> B[initialize_treasury]
    B --> C[deposit<br/>first LP sets price]
    C --> D[swap]
    D --> D
    C --> E[deposit<br/>more LPs]
    D --> F[withdraw]
    E --> F
```

A pool can accept deposits right after `initialize`, but **swaps fail until `initialize_treasury` has run**.

### 1. `initialize(seed, withdraw_lp_fee, fee, authority)`: create the pool

```mermaid
sequenceDiagram
    actor Authority
    participant Program
    Authority->>Program: initialize(seed, withdraw_lp_fee, fee, authority)
    Program->>Program: create config PDA ["config", seed]
    Program->>Program: create LP mint PDA ["lp", config] (authority = config)
    Program->>Program: create vault_x / vault_y ATAs (owner = config)
```

- **Signer:** the initializer (pays rent).
- `authority` should be `Some(pubkey)`. Without an authority, the treasury can never be initialized, so the pool can never be swapped.

### 2. `initialize_treasury(protocol_fee_bps)`: set up protocol fees

```mermaid
sequenceDiagram
    actor Authority
    participant Program
    Authority->>Program: initialize_treasury(protocol_fee_bps)
    Program->>Program: signer == config.authority? else InvalidAuthority
    Program->>Program: protocol_fee_bps <= config.fee? else ProtocolFeeTooHigh
    Program->>Program: create treasury PDA ["treasury", config]
    Program->>Program: create treasury_ata_x / treasury_ata_y (owner = treasury)
```

- **Signer:** `config.authority`.
- Runs once per pool (`init`), so the protocol fee can't be changed by calling it again.

### 3. `deposit(amount, max_x, max_y)`: provide liquidity

```mermaid
sequenceDiagram
    actor LP
    participant Program
    participant Vaults
    LP->>Program: deposit(amount, max_x, max_y)
    Program->>Program: first deposit? use max_x / max_y as given
    Program->>Program: else x, y = reserves · amount / lp_supply
    Program->>Program: x <= max_x and y <= max_y? else SlippageExceeded
    LP->>Vaults: transfer X and Y (LP signs)
    Program->>LP: mint `amount` LP tokens (config PDA signs)
```

- **Signer:** the LP. Their X and Y ATAs must already exist; the LP token ATA is created if needed.
- `amount` is the number of **LP tokens to mint**. `max_x` and `max_y` cap what the LP is willing to pay if the price moves first.

### 4. `swap(is_x, amount_in, min_out)`: trade

```mermaid
sequenceDiagram
    actor Trader
    participant Program
    participant Vaults
    participant Treasury
    Trader->>Program: swap(is_x, amount_in, min_out)
    Program->>Program: quote: apply fee, price on x·y=k
    Program->>Program: amount_out >= min_out? else SlippageExceeded
    Trader->>Vaults: amount_in − protocol cut (trader signs)
    Trader->>Treasury: protocol cut, in the input token (trader signs)
    Vaults->>Trader: amount_out of the other token (config PDA signs)
```

- **Signer:** the trader. Both their X and Y ATAs must already exist.
- `is_x = true` sends X and receives Y; `is_x = false` sends Y and receives X.
- Set `min_out` slightly below the quoted output (e.g. 0.5–1%) to protect against price movement and sandwich attacks.
- Fails with `InvalidAmount` if the output would round to 0, and `NoLiquidityInPool` if either reserve is empty.

### 5. `withdraw(amount, min_x, min_y)`: remove liquidity

```mermaid
sequenceDiagram
    actor LP
    participant Program
    participant Vaults
    LP->>Program: withdraw(amount, min_x, min_y)
    Program->>Program: quote: x, y = reserves · amount / lp_supply
    Program->>Program: x >= min_x and y >= min_y? else SlippageExceeded
    Vaults->>LP: transfer X and Y (config PDA signs)
    Program->>Program: burn `amount` LP from the LP (LP signs)
```

- **Signer:** the LP.
- `amount` is the number of **LP tokens to burn**. The payouts are calculated before the burn, because they depend on the current LP supply.

### Quotes

| Instruction | Returns |
|---|---|
| `quote_swap(amount, is_x)` | `Quote { x, y }`: the amount of each token that moves (the input side is `amount`, the other is the output) |
| `quote_lp(amount)` | `Quote { x, y }`: what burning `amount` LP pays out |

Both take the full `Swap` / `Withdraw` accounts. Clients can also calculate quotes off-chain from the vault balances and the LP supply, using the formulas above.

## Who can do what

| Instruction | Signer | Notes |
|---|---|---|
| `initialize` | Anyone | Becomes the pool creator; sets `authority` |
| `initialize_treasury` | `config.authority` | Once per pool |
| `deposit` | Any LP | |
| `swap` | Any trader | Requires the treasury to exist |
| `withdraw` | Any LP holder | |

## Errors

| Error | When |
|---|---|
| `PoolLocked` | The pool is locked |
| `InvalidAmount` | Zero amount, or a swap whose output rounds to 0 |
| `SlippageExceeded` | Deposit cost > `max_x`/`max_y`, withdrawal < `min_x`/`min_y`, or swap output < `min_out` |
| `InsufficientBalance` | Withdrawing more LP than the total supply |
| `NoLiquidityInPool` | Swapping while a reserve is empty |
| `InvalidFee` | `config.fee` > 10,000 bps |
| `NoAuthoritySet` / `InvalidAuthority` | Treasury init on a pool without an authority, or by the wrong signer |
| `ProtocolFeeTooHigh` | `protocol_fee_bps` > `config.fee` |
| `AccountNotInitialized` | Swapping before `initialize_treasury` |

## Testing

Tests use [LiteSVM](https://github.com/LiteSVM/litesvm) and load the compiled program:

```bash
anchor build
cargo test
```

`tests/ix_handlers/` has one instruction builder per instruction; `tests/tests.rs` contains the scenarios. They cover initialization, deposits, withdrawals (partial, full, slippage, invalid amounts), swaps in both directions with exact output checks, `k` growth, slippage and zero-output rejection, treasury setup and permissions, and the fee split between LPs and the treasury.

## Not implemented yet

- **Withdrawing from the treasury.** Protocol fees collect in `treasury_ata_x` / `treasury_ata_y`, but there is no instruction to move them out yet.
- **Locking or unlocking the pool.** `config.locked` is checked, but nothing sets it.
- **Updating fees.** `fee` and `protocol_fee_bps` are fixed once set.
- **`withdraw_lp_fee`** is stored in `Config` but not applied.
- **Token-2022.** Only classic SPL Token mints are supported.
