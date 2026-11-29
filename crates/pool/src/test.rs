use permitswap_hook_interface::{HookError, SwapInfo};
use permitswap_lp_token::{LpToken, LpTokenClient};
use soroban_sdk::{
    contract, contractimpl, symbol_short,
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env, String,
};

use crate::{Amounts, Pool, PoolClient, PoolError};

#[contract]
pub struct MockHook;

#[contractimpl]
impl MockHook {
    pub fn block(env: Env, who: Address) {
        env.storage()
            .instance()
            .set(&symbol_short!("blocked"), &who);
    }

    fn denied(env: &Env, who: &Address) -> bool {
        let blocked: Option<Address> = env.storage().instance().get(&symbol_short!("blocked"));
        blocked.as_ref() == Some(who)
    }

    pub fn before_swap(
        env: Env,
        _pool: Address,
        swap: SwapInfo,
        base_fee_bps: u32,
    ) -> Result<u32, HookError> {
        if Self::denied(&env, &swap.sender) {
            return Err(HookError::NotAuthorized);
        }
        if Self::denied(&env, &swap.recipient) {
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
        _pool: Address,
        provider: Address,
        lp_recipient: Address,
    ) -> Result<(), HookError> {
        if Self::denied(&env, &provider) {
            return Err(HookError::NotAuthorized);
        }
        if Self::denied(&env, &lp_recipient) {
            return Err(HookError::RecipientNotAuthorized);
        }
        Ok(())
    }

    pub fn before_remove_liquidity(
        env: Env,
        _pool: Address,
        owner: Address,
        recipient: Address,
    ) -> Result<(), HookError> {
        if Self::denied(&env, &owner) {
            return Err(HookError::NotAuthorized);
        }
        if Self::denied(&env, &recipient) {
            return Err(HookError::RecipientNotAuthorized);
        }
        Ok(())
    }

    pub fn before_lp_transfer(
        env: Env,
        _pool: Address,
        from: Address,
        to: Address,
    ) -> Result<(), HookError> {
        if Self::denied(&env, &from) || Self::denied(&env, &to) {
            return Err(HookError::NotAuthorized);
        }
        Ok(())
    }
}

pub struct Ctx {
    pub env: Env,
    pub pool: PoolClient<'static>,
    pub lp: LpTokenClient<'static>,
    pub hook: MockHookClient<'static>,
    pub a: TokenClient<'static>,
    pub b: TokenClient<'static>,
    pub a_admin: StellarAssetClient<'static>,
    pub b_admin: StellarAssetClient<'static>,
}

pub fn setup() -> Ctx {
    let env = Env::default();
    env.mock_all_auths();
    let issuer = Address::generate(&env);
    let sac_a = env.register_stellar_asset_contract_v2(issuer.clone());
    let sac_b = env.register_stellar_asset_contract_v2(issuer);
    let hook_id = env.register(MockHook, ());
    let pool_id = env.register(Pool, ());
    let lp_id = env.register(LpToken, ());

    let lp = LpTokenClient::new(&env, &lp_id);
    lp.initialize(
        &pool_id,
        &hook_id,
        &7,
        &String::from_str(&env, "Permitswap LP"),
        &String::from_str(&env, "PSLP"),
    );
    let pool = PoolClient::new(&env, &pool_id);
    pool.initialize(&sac_a.address(), &sac_b.address(), &lp_id, &hook_id, &30);

    Ctx {
        pool,
        lp,
        hook: MockHookClient::new(&env, &hook_id),
        a: TokenClient::new(&env, &sac_a.address()),
        b: TokenClient::new(&env, &sac_b.address()),
        a_admin: StellarAssetClient::new(&env, &sac_a.address()),
        b_admin: StellarAssetClient::new(&env, &sac_b.address()),
        env,
    }
}

impl Ctx {
    pub fn funded(&self, a: i128, b: i128) -> Address {
        let who = Address::generate(&self.env);
        self.a_admin.mint(&who, &a);
        self.b_admin.mint(&who, &b);
        who
    }

    pub fn seed(&self, a: i128, b: i128) -> Address {
        let lp_provider = self.funded(a, b);
        self.pool.add_liquidity(
            &lp_provider,
            &lp_provider,
            &Amounts { a, b },
            &Amounts { a: 0, b: 0 },
        );
        lp_provider
    }
}

const ZERO: Amounts = Amounts { a: 0, b: 0 };

#[test]
fn initialize_stores_config() {
    let c = setup();
    let cfg = c.pool.config();
    assert_eq!(cfg.token_a, c.a.address);
    assert_eq!(cfg.token_b, c.b.address);
    assert_eq!(cfg.lp_token, c.lp.address);
    assert_eq!(cfg.hook, c.hook.address);
    assert_eq!(cfg.fee_bps, 30);
    assert_eq!(c.pool.reserves(), (0, 0));
}

#[test]
fn cannot_initialize_twice() {
    let c = setup();
    let cfg = c.pool.config();
    let again = c
        .pool
        .try_initialize(&cfg.token_a, &cfg.token_b, &cfg.lp_token, &cfg.hook, &30);
    assert_eq!(again, Err(Ok(PoolError::AlreadyInitialized)));
}

#[test]
fn rejects_same_token_pair_and_high_fee() {
    let env = Env::default();
    let id = env.register(Pool, ());
    let pool = PoolClient::new(&env, &id);
    let (a, b, lp, hook) = (
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    );
    assert_eq!(
        pool.try_initialize(&a, &a, &lp, &hook, &30),
        Err(Ok(PoolError::SameToken))
    );
    assert_eq!(
        pool.try_initialize(&a, &b, &lp, &hook, &1_001),
        Err(Ok(PoolError::InvalidFee))
    );
}

#[test]
fn reads_fail_before_initialize() {
    let env = Env::default();
    let id = env.register(Pool, ());
    let pool = PoolClient::new(&env, &id);
    assert_eq!(pool.try_config(), Err(Ok(PoolError::NotInitialized)));
    assert_eq!(pool.try_reserves(), Err(Ok(PoolError::NotInitialized)));
}

#[test]
fn first_deposit_mints_shares_and_locks_minimum() {
    let c = setup();
    let alice = c.funded(10_000, 10_000);
    let shares = c.pool.add_liquidity(
        &alice,
        &alice,
        &Amounts {
            a: 10_000,
            b: 10_000,
        },
        &ZERO,
    );
    assert_eq!(shares, 9_000);
    assert_eq!(c.lp.balance(&alice), 9_000);
    assert_eq!(c.lp.balance(&c.pool.address), 1_000);
    assert_eq!(c.lp.total_supply(), 10_000);
    assert_eq!(c.pool.reserves(), (10_000, 10_000));
    assert_eq!(c.a.balance(&alice), 0);
}

#[test]
fn tiny_first_deposit_is_rejected() {
    let c = setup();
    let alice = c.funded(1_000, 1_000);
    let res = c
        .pool
        .try_add_liquidity(&alice, &alice, &Amounts { a: 1_000, b: 1_000 }, &ZERO);
    assert_eq!(res, Err(Ok(PoolError::InsufficientLiquidity)));
}

#[test]
fn second_deposit_is_proportional() {
    let c = setup();
    c.seed(10_000, 10_000);
    let bob = c.funded(1_000, 1_000);
    let shares = c
        .pool
        .add_liquidity(&bob, &bob, &Amounts { a: 1_000, b: 1_000 }, &ZERO);
    assert_eq!(shares, 1_000);
    assert_eq!(c.pool.reserves(), (11_000, 11_000));
}

#[test]
fn lopsided_deposit_only_takes_the_matching_part() {
    let c = setup();
    c.seed(10_000, 10_000);
    let bob = c.funded(2_000, 500);
    c.pool
        .add_liquidity(&bob, &bob, &Amounts { a: 2_000, b: 500 }, &ZERO);
    assert_eq!(c.a.balance(&bob), 1_500);
    assert_eq!(c.b.balance(&bob), 0);
    assert_eq!(c.pool.reserves(), (10_500, 10_500));
}

#[test]
fn min_amounts_protect_the_provider() {
    let c = setup();
    c.seed(10_000, 10_000);
    let bob = c.funded(2_000, 500);
    let res = c.pool.try_add_liquidity(
        &bob,
        &bob,
        &Amounts { a: 2_000, b: 500 },
        &Amounts { a: 1_000, b: 0 },
    );
    assert_eq!(res, Err(Ok(PoolError::SlippageExceeded)));
    assert_eq!(c.a.balance(&bob), 2_000);
}

#[test]
fn hook_can_refuse_the_share_recipient() {
    let c = setup();
    let alice = c.funded(10_000, 10_000);
    let outsider = Address::generate(&c.env);
    c.hook.block(&outsider);
    let res = c.pool.try_add_liquidity(
        &alice,
        &outsider,
        &Amounts {
            a: 10_000,
            b: 10_000,
        },
        &ZERO,
    );
    assert!(res.is_err());
    assert_eq!(c.a.balance(&alice), 10_000);
    assert_eq!(c.lp.total_supply(), 0);
}

#[test]
fn remove_half_returns_proportional_amounts() {
    let c = setup();
    // sqrt(40_000 * 90_000) = 60_000 shares, 1_000 of them locked
    let alice = c.seed(40_000, 90_000);
    let out = c.pool.remove_liquidity(&alice, &alice, &30_000, &ZERO);
    assert_eq!(
        out,
        Amounts {
            a: 20_000,
            b: 45_000
        }
    );
    assert_eq!(c.a.balance(&alice), 20_000);
    assert_eq!(c.b.balance(&alice), 45_000);
    assert_eq!(c.pool.reserves(), (20_000, 45_000));
}

#[test]
fn full_exit_leaves_the_locked_minimum_behind() {
    let c = setup();
    let alice = c.seed(10_000, 10_000);
    let shares = c.lp.balance(&alice);
    c.pool.remove_liquidity(&alice, &alice, &shares, &ZERO);
    assert_eq!(c.lp.balance(&alice), 0);
    assert_eq!(c.lp.total_supply(), 1_000);
    assert_eq!(c.pool.reserves(), (1_000, 1_000));
}

#[test]
fn removal_can_go_to_another_address() {
    let c = setup();
    let alice = c.seed(10_000, 10_000);
    let carol = Address::generate(&c.env);
    c.pool.remove_liquidity(&alice, &carol, &900, &ZERO);
    assert_eq!(c.a.balance(&carol), 900);
    assert_eq!(c.b.balance(&carol), 900);
}

#[test]
fn removal_slippage_and_bad_amounts() {
    let c = setup();
    let alice = c.seed(10_000, 10_000);
    let high = Amounts { a: 901, b: 0 };
    assert_eq!(
        c.pool.try_remove_liquidity(&alice, &alice, &900, &high),
        Err(Ok(PoolError::SlippageExceeded))
    );
    assert_eq!(
        c.pool.try_remove_liquidity(&alice, &alice, &0, &ZERO),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        c.pool.try_remove_liquidity(&alice, &alice, &10_001, &ZERO),
        Err(Ok(PoolError::InsufficientLiquidity))
    );
}

#[test]
fn cannot_redeem_more_than_you_hold() {
    let c = setup();
    c.seed(10_000, 10_000);
    let bob = Address::generate(&c.env);
    assert!(c
        .pool
        .try_remove_liquidity(&bob, &bob, &100, &ZERO)
        .is_err());
    // the locked minimum belongs to the pool address and has no way out
    let pool_addr = c.pool.address.clone();
    assert_eq!(
        c.pool.try_remove_liquidity(&pool_addr, &bob, &100, &ZERO),
        Err(Ok(PoolError::LockedLiquidity))
    );
}

#[test]
fn hook_can_refuse_the_payout_address() {
    let c = setup();
    let alice = c.seed(10_000, 10_000);
    let outsider = Address::generate(&c.env);
    c.hook.block(&outsider);
    assert!(c
        .pool
        .try_remove_liquidity(&alice, &outsider, &900, &ZERO)
        .is_err());
    assert_eq!(c.lp.balance(&alice), 9_000);
}
