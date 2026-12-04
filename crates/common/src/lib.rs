#![no_std]

/// One Stellar ledger round closes roughly every 5 seconds; 17_280 per day.
pub const DAY_IN_LEDGERS: u32 = 17_280;

/// Extend instance storage when less than 30 days of TTL remain.
pub const INSTANCE_BUMP_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;

/// Bump instance storage to 60 days when the threshold is crossed.
pub const INSTANCE_BUMP_TO: u32 = 60 * DAY_IN_LEDGERS;

/// LP token persistent storage threshold: 60 days, doubled so position data
/// survives a quiet period without the pool being active.
pub const LP_BUMP_THRESHOLD: u32 = 60 * DAY_IN_LEDGERS;

/// LP token persistent storage target: 120 days.
pub const LP_BUMP_TO: u32 = 120 * DAY_IN_LEDGERS;
