#![no_std]

mod math;
mod storage;
mod types;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, Address, Env};

pub use types::{Config, PoolError, MAX_FEE_BPS};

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
        storage::write_reserves(&env, 0, 0);
        storage::bump(&env);
        Ok(())
    }

    pub fn config(env: Env) -> Result<Config, PoolError> {
        storage::bump(&env);
        storage::read_config(&env)
    }

    pub fn reserves(env: Env) -> Result<(i128, i128), PoolError> {
        storage::read_config(&env)?;
        storage::bump(&env);
        Ok(storage::read_reserves(&env))
    }
}
