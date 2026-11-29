#![no_std]

mod lp;
mod math;
mod storage;
mod types;

#[cfg(test)]
mod test;

use permitswap_hook_interface::HookClient;
use soroban_sdk::{contract, contractevent, contractimpl, token::TokenClient, Address, Env};

use lp::LpClient;
use math::MIN_LIQUIDITY;
pub use types::{Amounts, Config, PoolError, MAX_FEE_BPS};

#[contractevent]
pub struct LiquidityAdded {
    #[topic]
    provider: Address,
    lp_recipient: Address,
    amount_a: i128,
    amount_b: i128,
    shares: i128,
}

#[contractevent]
pub struct LiquidityRemoved {
    #[topic]
    owner: Address,
    recipient: Address,
    amount_a: i128,
    amount_b: i128,
    shares: i128,
}

// reserves are the pool's real token balances. an issuer clawback shrinks them
// and the pool prices off what is actually there, nothing stale to reconcile
fn balances(env: &Env, config: &Config) -> (i128, i128) {
    let me = env.current_contract_address();
    (
        TokenClient::new(env, &config.token_a).balance(&me),
        TokenClient::new(env, &config.token_b).balance(&me),
    )
}

#[contract]
pub struct Pool;

#[contractimpl]
impl Pool {
    /// The factory deploys and initializes in one transaction, so nobody can
    /// get in between and set their own hook.
    pub fn initialize(
        env: Env,
        token_a: Address,
        token_b: Address,
        lp_token: Address,
        hook: Address,
        fee_bps: u32,
    ) -> Result<(), PoolError> {
        if storage::has_config(&env) {
            return Err(PoolError::AlreadyInitialized);
        }
        if token_a == token_b {
            return Err(PoolError::SameToken);
        }
        if fee_bps > MAX_FEE_BPS {
            return Err(PoolError::InvalidFee);
        }
        storage::write_config(
            &env,
            &Config {
                token_a,
                token_b,
                lp_token,
                hook,
                fee_bps,
            },
        );
        storage::bump(&env);
        Ok(())
    }

    pub fn config(env: Env) -> Result<Config, PoolError> {
        storage::bump(&env);
        storage::read_config(&env)
    }

    pub fn reserves(env: Env) -> Result<(i128, i128), PoolError> {
        let config = storage::read_config(&env)?;
        storage::bump(&env);
        Ok(balances(&env, &config))
    }

    /// Deposits at the pool ratio. If the offered amounts don't match the
    /// ratio only the matching part is taken. `min` guards against the price
    /// moving between signing and landing.
    pub fn add_liquidity(
        env: Env,
        provider: Address,
        lp_recipient: Address,
        desired: Amounts,
        min: Amounts,
    ) -> Result<i128, PoolError> {
        provider.require_auth();
        let config = storage::read_config(&env)?;
        storage::bump(&env);
        let pool = env.current_contract_address();

        HookClient::new(&env, &config.hook).before_add_liquidity(&pool, &provider, &lp_recipient);

        let lp = LpClient::new(&env, &config.lp_token);
        let supply = lp.total_supply();
        let (reserve_a, reserve_b) = balances(&env, &config);

        let (amount_a, amount_b, shares) = if supply == 0 {
            let shares = math::initial_shares(&env, desired.a, desired.b)?;
            (desired.a, desired.b, shares)
        } else {
            let (a, b) = optimal_amounts(&env, desired, reserve_a, reserve_b)?;
            let shares = math::shares_for_deposit(&env, a, b, reserve_a, reserve_b, supply)?;
            (a, b, shares)
        };
        if amount_a < min.a || amount_b < min.b {
            return Err(PoolError::SlippageExceeded);
        }
        if shares <= 0 {
            return Err(PoolError::ZeroOutput);
        }

        TokenClient::new(&env, &config.token_a).transfer(&provider, &pool, &amount_a);
        TokenClient::new(&env, &config.token_b).transfer(&provider, &pool, &amount_b);

        if supply == 0 {
            lp.pool_mint(&pool, &MIN_LIQUIDITY);
        }
        lp.pool_mint(&lp_recipient, &shares);

        LiquidityAdded {
            provider,
            lp_recipient,
            amount_a,
            amount_b,
            shares,
        }
        .publish(&env);
        Ok(shares)
    }

    /// Burns `shares` from `owner` and sends the matching slice of both
    /// reserves to `recipient`. The shares locked at the first deposit are
    /// never redeemable.
    pub fn remove_liquidity(
        env: Env,
        owner: Address,
        recipient: Address,
        shares: i128,
        min: Amounts,
    ) -> Result<Amounts, PoolError> {
        owner.require_auth();
        let config = storage::read_config(&env)?;
        storage::bump(&env);
        let pool = env.current_contract_address();
        if owner == pool {
            return Err(PoolError::LockedLiquidity);
        }

        HookClient::new(&env, &config.hook).before_remove_liquidity(&pool, &owner, &recipient);

        let lp = LpClient::new(&env, &config.lp_token);
        let (reserve_a, reserve_b) = balances(&env, &config);
        let (amount_a, amount_b) =
            math::amounts_for_shares(&env, shares, reserve_a, reserve_b, lp.total_supply())?;
        if amount_a < min.a || amount_b < min.b {
            return Err(PoolError::SlippageExceeded);
        }
        if amount_a == 0 && amount_b == 0 {
            return Err(PoolError::ZeroOutput);
        }

        lp.pool_burn(&owner, &shares);
        TokenClient::new(&env, &config.token_a).transfer(&pool, &recipient, &amount_a);
        TokenClient::new(&env, &config.token_b).transfer(&pool, &recipient, &amount_b);

        LiquidityRemoved {
            owner,
            recipient,
            amount_a,
            amount_b,
            shares,
        }
        .publish(&env);
        Ok(Amounts {
            a: amount_a,
            b: amount_b,
        })
    }
}

fn optimal_amounts(
    env: &Env,
    desired: Amounts,
    reserve_a: i128,
    reserve_b: i128,
) -> Result<(i128, i128), PoolError> {
    if reserve_a <= 0 || reserve_b <= 0 {
        return Err(PoolError::InsufficientLiquidity);
    }
    let b_for_a = math::mul_div(env, desired.a, reserve_b, reserve_a)?;
    if b_for_a <= desired.b {
        return Ok((desired.a, b_for_a));
    }
    let a_for_b = math::mul_div(env, desired.b, reserve_a, reserve_b)?;
    Ok((a_for_b, desired.b))
}
