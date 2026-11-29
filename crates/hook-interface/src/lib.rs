#![no_std]

use soroban_sdk::{contractclient, contracterror, contracttype, Address, Env};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum HookError {
    NotAuthorized = 1,
    RecipientNotAuthorized = 2,
    PoolNotRegistered = 3,
    InvalidFee = 4,
    AlreadyRegistered = 5,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapInfo {
    pub sender: Address,
    pub recipient: Address,
    pub token_in: Address,
    pub token_out: Address,
    pub amount_in: i128,
}

/// A hook is fixed on a pool when the pool is created and is called by the
/// pool, or by the pool's LP token for share transfers. Soroban forbids re-entrancy, so a hook cannot call back into
/// the pool. Everything it may need is passed in as arguments. A hook rejects
/// an action by returning an error, which aborts the whole transaction.
///
/// Stateful hooks must call `pool.require_auth()` first. When the pool is the
/// direct invoker that check passes, and it stops anyone else writing state
/// on the pool's behalf.
#[contractclient(name = "HookClient")]
pub trait Hook {
    /// Called once by the pool from its own `initialize`, so the invoker is
    /// the pool and `pool.require_auth()` holds. A hook can't ask the pool
    /// for its tokens later, that would be a re-entrant call, so this is
    /// where it learns them. Returning an error blocks the pool's creation.
    fn on_pool_init(
        env: Env,
        pool: Address,
        token_a: Address,
        token_b: Address,
    ) -> Result<(), HookError>;

    /// Returns the fee in basis points to charge on this swap. Static hooks
    /// hand back `base_fee_bps` unchanged.
    fn before_swap(
        env: Env,
        pool: Address,
        swap: SwapInfo,
        base_fee_bps: u32,
    ) -> Result<u32, HookError>;

    fn after_swap(
        env: Env,
        pool: Address,
        swap: SwapInfo,
        amount_out: i128,
        reserve_a: i128,
        reserve_b: i128,
    ) -> Result<(), HookError>;

    /// `provider` supplies the tokens, `lp_recipient` receives the shares.
    fn before_add_liquidity(
        env: Env,
        pool: Address,
        provider: Address,
        lp_recipient: Address,
    ) -> Result<(), HookError>;

    /// `owner` burns the shares, `recipient` receives the tokens.
    fn before_remove_liquidity(
        env: Env,
        pool: Address,
        owner: Address,
        recipient: Address,
    ) -> Result<(), HookError>;

    /// Called by the pool's LP token on every share transfer, so the direct
    /// invoker is the LP token, not the pool. Keep this one read-only.
    fn before_lp_transfer(
        env: Env,
        pool: Address,
        from: Address,
        to: Address,
    ) -> Result<(), HookError>;
}
