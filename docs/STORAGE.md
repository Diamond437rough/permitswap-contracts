# Storage layout and TTL policy

All TTL constants live in `crates/common/src/lib.rs` and are shared across
every contract in the workspace.

## Constants

| Name | Value | Purpose |
|------|-------|---------|
| `DAY_IN_LEDGERS` | 17 280 | Ledgers per calendar day (~5 s each) |
| `INSTANCE_BUMP_THRESHOLD` | 30 days | Extend instance storage when less than this remains |
| `INSTANCE_BUMP_TO` | 60 days | Target TTL after a bump |
| `LP_BUMP_THRESHOLD` | 60 days | Threshold for LP token persistent storage |
| `LP_BUMP_TO` | 120 days | Target for LP token persistent storage |

## Pool contract (`permitswap-pool`)

Storage kind: **instance**.
Key: `DataKey::Config` - a single `Config` struct holding both token addresses,
the LP token address, the hook address and the fee in basis points.

Bump policy: `storage::bump` is called at the start of every public function.
The TTL is extended from 30 days to 60 days on each call, so the pool remains
live as long as it is used at least once every 30 days.

## Factory contract (`permitswap-factory`)

Storage kind: **instance** for the pool registry.
Keys: `DataKey::ByKey(PoolKey)` for forward lookup and `DataKey::At(u32)` for
paginated listing.

Bump policy: same 30/60-day instance bump on every write and read.

## LP token contract (`permitswap-lp-token`)

| Key | Storage kind | Bump threshold | Bump to |
|-----|-------------|----------------|---------|
| `DataKey::Meta` | instance | 30 days | 60 days |
| `DataKey::TotalSupply` | instance | 30 days | 60 days |
| `DataKey::Balance(Address)` | persistent | 60 days | 120 days |
| `DataKey::Allowance(AllowanceKey)` | temporary | allowance expiry | allowance expiry |

Balance and supply are on separate storage types so a balance entry outlives
the instance storage without being upgraded automatically. LP holders who go
60 days without any pool activity should call any read function to bump their
balance entry.

Allowances use temporary storage and expire at the ledger sequence set by the
caller, never bumped independently.
