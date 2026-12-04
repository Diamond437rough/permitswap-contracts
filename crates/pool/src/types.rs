use soroban_sdk::{contracterror, contracttype, Address};

pub const MAX_FEE_BPS: u32 = 1_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub token_a: Address,
    pub token_b: Address,
    pub lp_token: Address,
    pub hook: Address,
    pub fee_bps: u32,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Amounts {
    pub a: i128,
    pub b: i128,
}

#[contracttype]
pub enum DataKey {
    Config,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum PoolError {
    /// `initialize` was called on a contract that is already set up.
    AlreadyInitialized = 1,
    /// A function was called before `initialize` completed.
    NotInitialized = 2,
    /// `token_a` and `token_b` must be different.
    SameToken = 3,
    /// `fee_bps` exceeds `MAX_FEE_BPS` (1 000, i.e. 10 percent).
    InvalidFee = 4,
    /// An amount argument was zero or negative.
    InvalidAmount = 5,
    /// The pool has no liquidity to service the operation.
    InsufficientLiquidity = 6,
    /// The output would fall below the caller's `min` or `min_out` guard.
    SlippageExceeded = 7,
    /// The token passed does not belong to this pool.
    UnknownToken = 8,
    /// The swap or withdrawal would produce zero output tokens.
    ZeroOutput = 9,
    /// An intermediate arithmetic result overflowed i128 or u256.
    Overflow = 10,
    /// Attempted to redeem the minimum-liquidity shares locked at first deposit.
    LockedLiquidity = 11,
    /// The swap would leave the pool with a lower k than before.
    InvariantViolated = 12,
    DeadlineExceeded = 13,
    ExactOutTooLarge = 14,
}
