#![no_std]

use permitswap_hook_interface::{HookError, SwapInfo};
use soroban_sdk::{contract, contractimpl, contracttype, token::StellarAssetClient, Address, Env};

const DAY: u32 = 17_280;
const BUMP_THRESHOLD: u32 = 30 * DAY;
const BUMP_TO: u32 = 60 * DAY;

#[contracttype]
#[derive(Clone)]
pub struct Tokens {
    pub a: Address,
    pub b: Address,
}

#[contracttype]
pub enum DataKey {
    Pool(Address),
}

fn tokens_of(env: &Env, pool: &Address) -> Result<Tokens, HookError> {
    let key = DataKey::Pool(pool.clone());
    let tokens: Tokens = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(HookError::PoolNotRegistered)?;
    env.storage()
        .persistent()
        .extend_ttl(&key, BUMP_THRESHOLD, BUMP_TO);
    Ok(tokens)
}

fn is_authorized(env: &Env, token: &Address, who: &Address) -> bool {
    StellarAssetClient::new(env, token).authorized(who)
}

fn on_both(env: &Env, tokens: &Tokens, who: &Address) -> bool {
    is_authorized(env, &tokens.a, who) && is_authorized(env, &tokens.b, who)
}

/// Reads the issuer's own authorization list through the Stellar Asset
/// Contract, so there is no second registry to keep in sync.
#[contract]
pub struct SacAuthHook;

#[contractimpl]
impl SacAuthHook {
    pub fn on_pool_init(
        env: Env,
        pool: Address,
        token_a: Address,
        token_b: Address,
    ) -> Result<(), HookError> {
        pool.require_auth();
        let key = DataKey::Pool(pool.clone());
        if env.storage().persistent().has(&key) {
            return Err(HookError::AlreadyRegistered);
        }
        // fails the whole creation if either token isn't a stellar asset contract
        is_authorized(&env, &token_a, &pool);
        is_authorized(&env, &token_b, &pool);
        env.storage().persistent().set(
            &key,
            &Tokens {
                a: token_a,
                b: token_b,
            },
        );
        env.storage()
            .persistent()
            .extend_ttl(&key, BUMP_THRESHOLD, BUMP_TO);
        Ok(())
    }

    /// Under AUTH_REQUIRED the pool address has to be authorized by each
    /// issuer before it can hold their asset. Frontends use this to tell a
    /// new pool that is waiting for the issuer from one that is live.
    pub fn pool_cleared(env: Env, pool: Address) -> Result<bool, HookError> {
        let tokens = tokens_of(&env, &pool)?;
        Ok(on_both(&env, &tokens, &pool))
    }

    /// The trader must be cleared for what they pay with, the recipient for
    /// what they receive.
    pub fn before_swap(
        env: Env,
        pool: Address,
        swap: SwapInfo,
        base_fee_bps: u32,
    ) -> Result<u32, HookError> {
        tokens_of(&env, &pool)?;
        if !is_authorized(&env, &swap.token_in, &swap.sender) {
            return Err(HookError::NotAuthorized);
        }
        if !is_authorized(&env, &swap.token_out, &swap.recipient) {
            return Err(HookError::RecipientNotAuthorized);
        }
        Ok(base_fee_bps)
    }

    pub fn after_swap(
        _env: Env,
        _pool: Address,
        _swap: SwapInfo,
        _amount_out: i128,
        _reserve_a: i128,
        _reserve_b: i128,
    ) -> Result<(), HookError> {
        Ok(())
    }

    pub fn before_add_liquidity(
        env: Env,
        pool: Address,
        provider: Address,
        lp_recipient: Address,
    ) -> Result<(), HookError> {
        let tokens = tokens_of(&env, &pool)?;
        if !on_both(&env, &tokens, &provider) {
            return Err(HookError::NotAuthorized);
        }
        if !on_both(&env, &tokens, &lp_recipient) {
            return Err(HookError::RecipientNotAuthorized);
        }
        Ok(())
    }

    pub fn before_remove_liquidity(
        env: Env,
        pool: Address,
        owner: Address,
        recipient: Address,
    ) -> Result<(), HookError> {
        let tokens = tokens_of(&env, &pool)?;
        if !on_both(&env, &tokens, &owner) {
            return Err(HookError::NotAuthorized);
        }
        if !on_both(&env, &tokens, &recipient) {
            return Err(HookError::RecipientNotAuthorized);
        }
        Ok(())
    }

    /// Shares are exposure to both assets, so both ends of a transfer must be
    /// cleared on both. Without this an unauthorized wallet could buy its way
    /// in through the LP token.
    pub fn before_lp_transfer(
        env: Env,
        pool: Address,
        from: Address,
        to: Address,
    ) -> Result<(), HookError> {
        let tokens = tokens_of(&env, &pool)?;
        if !on_both(&env, &tokens, &from) {
            return Err(HookError::NotAuthorized);
        }
        if !on_both(&env, &tokens, &to) {
            return Err(HookError::RecipientNotAuthorized);
        }
        Ok(())
    }
}
