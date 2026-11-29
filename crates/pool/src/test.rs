use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::{Pool, PoolClient, PoolError};

fn setup() -> (Env, PoolClient<'static>, [Address; 4]) {
    let env = Env::default();
    let id = env.register(Pool, ());
    let client = PoolClient::new(&env, &id);
    let addrs = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    (env, client, addrs)
}

#[test]
fn initialize_stores_config() {
    let (_env, pool, [a, b, lp, hook]) = setup();
    pool.initialize(&a, &b, &lp, &hook, &30);
    let cfg = pool.config();
    assert_eq!(cfg.token_a, a);
    assert_eq!(cfg.token_b, b);
    assert_eq!(cfg.lp_token, lp);
    assert_eq!(cfg.hook, hook);
    assert_eq!(cfg.fee_bps, 30);
    assert_eq!(pool.reserves(), (0, 0));
}

#[test]
fn cannot_initialize_twice() {
    let (_env, pool, [a, b, lp, hook]) = setup();
    pool.initialize(&a, &b, &lp, &hook, &30);
    let again = pool.try_initialize(&a, &b, &lp, &hook, &30);
    assert_eq!(again, Err(Ok(PoolError::AlreadyInitialized)));
}

#[test]
fn rejects_same_token_pair() {
    let (_env, pool, [a, _b, lp, hook]) = setup();
    let res = pool.try_initialize(&a, &a, &lp, &hook, &30);
    assert_eq!(res, Err(Ok(PoolError::SameToken)));
}

#[test]
fn rejects_fee_above_cap() {
    let (_env, pool, [a, b, lp, hook]) = setup();
    let res = pool.try_initialize(&a, &b, &lp, &hook, &1_001);
    assert_eq!(res, Err(Ok(PoolError::InvalidFee)));
}

#[test]
fn reads_fail_before_initialize() {
    let (_env, pool, _) = setup();
    assert_eq!(pool.try_config(), Err(Ok(PoolError::NotInitialized)));
    assert_eq!(pool.try_reserves(), Err(Ok(PoolError::NotInitialized)));
}
