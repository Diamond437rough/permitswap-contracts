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
    AlreadyInitialized = 1,
    NotInitialized = 2,
    SameToken = 3,
    InvalidFee = 4,
    InvalidAmount = 5,
    InsufficientLiquidity = 6,
    SlippageExceeded = 7,
    UnknownToken = 8,
    ZeroOutput = 9,
    Overflow = 10,
    LockedLiquidity = 11,
    InvariantViolated = 12,
    DeadlineExceeded = 13,
    ExactOutTooLarge = 14,
}
