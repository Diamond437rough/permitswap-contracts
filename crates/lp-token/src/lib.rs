#![no_std]

mod storage;

#[cfg(test)]
mod test;

use permitswap_hook_interface::HookClient;
use soroban_sdk::{
    contract, contractevent, contractimpl, token::TokenInterface, Address, Env, MuxedAddress,
    String,
};

pub use storage::TokenError;
use storage::*;

#[contractevent]
pub struct Transfer {
    #[topic]
    from: Address,
    #[topic]
    to: Address,
    amount: i128,
}

#[contractevent]
pub struct Approve {
    #[topic]
    from: Address,
    #[topic]
    spender: Address,
    amount: i128,
    live_until_ledger: u32,
}

#[contractevent]
pub struct Burn {
    #[topic]
    from: Address,
    amount: i128,
}

#[contractevent]
pub struct Mint {
    #[topic]
    to: Address,
    amount: i128,
}

fn check_amount(env: &Env, amount: i128) {
    if amount < 0 {
        soroban_sdk::panic_with_error!(env, TokenError::InvalidAmount);
    }
}

fn meta(env: &Env) -> Meta {
    read_meta(env).unwrap_or_else(|e| soroban_sdk::panic_with_error!(env, e))
}

fn spend(env: &Env, from: &Address, amount: i128) {
    let bal = read_balance(env, from);
    if bal < amount {
        soroban_sdk::panic_with_error!(env, TokenError::InsufficientBalance);
    }
    write_balance(env, from, bal - amount);
}

fn move_shares(env: &Env, meta: &Meta, from: &Address, to: &Address, amount: i128) {
    if amount < 0 {
        soroban_sdk::panic_with_error!(env, TokenError::InvalidAmount);
    }
    HookClient::new(env, &meta.hook).before_lp_transfer(&meta.pool, from, to);
    spend(env, from, amount);
    write_balance(env, to, read_balance(env, to) + amount);
}

#[contract]
pub struct LpToken;

#[contractimpl]
impl LpToken {
    pub fn initialize(
        env: Env,
        pool: Address,
        hook: Address,
        decimals: u32,
        name: String,
        symbol: String,
    ) -> Result<(), TokenError> {
        if has_meta(&env) {
            return Err(TokenError::AlreadyInitialized);
        }
        write_meta(
            &env,
            &Meta {
                pool,
                hook,
                decimals,
                name,
                symbol,
            },
        );
        write_supply(&env, 0);
        bump(&env);
        Ok(())
    }

    pub fn total_supply(env: Env) -> i128 {
        bump(&env);
        read_supply(&env)
    }

    /// Pool only. The hook check for who may receive shares happens in the
    /// pool before it calls this.
    pub fn pool_mint(env: Env, to: Address, amount: i128) -> Result<(), TokenError> {
        let meta = read_meta(&env)?;
        meta.pool.require_auth();
        if amount <= 0 {
            return Err(TokenError::InvalidAmount);
        }
        write_balance(&env, &to, read_balance(&env, &to) + amount);
        write_supply(&env, read_supply(&env) + amount);
        Mint { to, amount }.publish(&env);
        Ok(())
    }

    /// Pool only. The pool has already checked that `from` authorized the
    /// withdrawal.
    pub fn pool_burn(env: Env, from: Address, amount: i128) -> Result<(), TokenError> {
        let meta = read_meta(&env)?;
        meta.pool.require_auth();
        if amount <= 0 {
            return Err(TokenError::InvalidAmount);
        }
        spend(&env, &from, amount);
        write_supply(&env, read_supply(&env) - amount);
        Burn { from, amount }.publish(&env);
        Ok(())
    }
}

#[contractimpl]
impl TokenInterface for LpToken {
    fn allowance(env: Env, from: Address, spender: Address) -> i128 {
        bump(&env);
        read_allowance(&env, &from, &spender).amount
    }

    fn approve(env: Env, from: Address, spender: Address, amount: i128, live_until_ledger: u32) {
        from.require_auth();
        check_amount(&env, amount);
        if amount > 0 && live_until_ledger < env.ledger().sequence() {
            soroban_sdk::panic_with_error!(&env, TokenError::BadExpiration);
        }
        bump(&env);
        write_allowance(&env, &from, &spender, amount, live_until_ledger);
        Approve {
            from,
            spender,
            amount,
            live_until_ledger,
        }
        .publish(&env);
    }

    fn balance(env: Env, id: Address) -> i128 {
        bump(&env);
        read_balance(&env, &id)
    }

    fn transfer(env: Env, from: Address, to: MuxedAddress, amount: i128) {
        from.require_auth();
        let meta = meta(&env);
        let to_addr = to.address();
        move_shares(&env, &meta, &from, &to_addr, amount);
        Transfer {
            from,
            to: to_addr,
            amount,
        }
        .publish(&env);
    }

    fn transfer_from(env: Env, spender: Address, from: Address, to: Address, amount: i128) {
        spender.require_auth();
        let meta = meta(&env);
        let allowance = read_allowance(&env, &from, &spender);
        if allowance.amount < amount {
            soroban_sdk::panic_with_error!(&env, TokenError::InsufficientAllowance);
        }
        move_shares(&env, &meta, &from, &to, amount);
        write_allowance(
            &env,
            &from,
            &spender,
            allowance.amount - amount,
            allowance.live_until,
        );
        Transfer { from, to, amount }.publish(&env);
    }

    fn burn(env: Env, from: Address, amount: i128) {
        from.require_auth();
        check_amount(&env, amount);
        bump(&env);
        spend(&env, &from, amount);
        write_supply(&env, read_supply(&env) - amount);
        Burn { from, amount }.publish(&env);
    }

    fn burn_from(env: Env, spender: Address, from: Address, amount: i128) {
        spender.require_auth();
        check_amount(&env, amount);
        bump(&env);
        let allowance = read_allowance(&env, &from, &spender);
        if allowance.amount < amount {
            soroban_sdk::panic_with_error!(&env, TokenError::InsufficientAllowance);
        }
        spend(&env, &from, amount);
        write_supply(&env, read_supply(&env) - amount);
        write_allowance(
            &env,
            &from,
            &spender,
            allowance.amount - amount,
            allowance.live_until,
        );
        Burn { from, amount }.publish(&env);
    }

    fn decimals(env: Env) -> u32 {
        meta(&env).decimals
    }

    fn name(env: Env) -> String {
        meta(&env).name
    }

    fn symbol(env: Env) -> String {
        meta(&env).symbol
    }
}
