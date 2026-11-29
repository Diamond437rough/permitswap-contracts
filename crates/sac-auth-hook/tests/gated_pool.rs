use permitswap_hook_interface::{HookError, SwapInfo};
use permitswap_lp_token::{LpToken, LpTokenClient};
use permitswap_pool::{Amounts, Pool, PoolClient};
use permitswap_sac_auth_hook::{SacAuthHook, SacAuthHookClient};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::{StellarAssetClient, TokenClient},
    Address, Env, String,
};

const NONE: Amounts = Amounts { a: 0, b: 0 };

struct World {
    env: Env,
    pool: PoolClient<'static>,
    lp: LpTokenClient<'static>,
    hook: SacAuthHookClient<'static>,
    rwa: TokenClient<'static>,
    usd: TokenClient<'static>,
    rwa_admin: StellarAssetClient<'static>,
    usd_admin: StellarAssetClient<'static>,
}

fn world() -> World {
    let env = Env::default();
    env.mock_all_auths();
    let rwa_issuer = Address::generate(&env);
    let usd_issuer = Address::generate(&env);
    let rwa = env.register_stellar_asset_contract_v2(rwa_issuer);
    let usd = env.register_stellar_asset_contract_v2(usd_issuer);
    // the issuer must be able to revoke, otherwise there is no list to read
    rwa.issuer().set_flag(IssuerFlags::RevocableFlag);
    usd.issuer().set_flag(IssuerFlags::RevocableFlag);

    let hook_id = env.register(SacAuthHook, ());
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
    pool.initialize(&rwa.address(), &usd.address(), &lp_id, &hook_id, &30);

    World {
        pool,
        lp,
        hook: SacAuthHookClient::new(&env, &hook_id),
        rwa: TokenClient::new(&env, &rwa.address()),
        usd: TokenClient::new(&env, &usd.address()),
        rwa_admin: StellarAssetClient::new(&env, &rwa.address()),
        usd_admin: StellarAssetClient::new(&env, &usd.address()),
        env,
    }
}

impl World {
    fn wallet(&self, rwa: i128, usd: i128) -> Address {
        let who = Address::generate(&self.env);
        self.rwa_admin.mint(&who, &rwa);
        self.usd_admin.mint(&who, &usd);
        who
    }

    // issuer pulls the wallet off its list
    fn deauthorize(&self, who: &Address) {
        self.rwa_admin.set_authorized(who, &false);
    }

    fn provide(&self, who: &Address, a: i128, b: i128) -> i128 {
        self.pool.add_liquidity(who, who, &Amounts { a, b }, &NONE)
    }
}

#[test]
fn registers_the_pool_tokens_once() {
    let w = world();
    let again = w
        .hook
        .try_on_pool_init(&w.pool.address, &w.rwa.address, &w.usd.address);
    assert_eq!(again, Err(Ok(HookError::AlreadyRegistered)));
}

#[test]
fn unregistered_pools_are_refused() {
    let w = world();
    let stranger = Address::generate(&w.env);
    let who = w.wallet(10, 10);
    assert_eq!(
        w.hook.try_before_lp_transfer(&stranger, &who, &who),
        Err(Ok(HookError::PoolNotRegistered))
    );
}

#[test]
fn creation_fails_when_a_token_is_not_a_stellar_asset_contract() {
    let w = world();
    let fake_pool = Address::generate(&w.env);
    let not_a_sac = Address::generate(&w.env);
    let res = w
        .hook
        .try_on_pool_init(&fake_pool, &not_a_sac, &w.usd.address);
    assert!(res.is_err());
}

#[test]
fn cleared_wallet_can_provide_swap_and_exit() {
    let w = world();
    let alice = w.wallet(10_000, 10_000);
    let shares = w.provide(&alice, 10_000, 10_000);
    assert_eq!(shares, 9_000);

    let bob = w.wallet(1_000, 0);
    let out = w.pool.swap(&bob, &bob, &w.rwa.address, &1_000, &0);
    assert_eq!(out, 906);

    w.pool.remove_liquidity(&alice, &alice, &shares, &NONE);
    assert_eq!(w.rwa.balance(&alice), 9_900);
    assert_eq!(w.usd.balance(&alice), 8_184);
}

#[test]
fn lp_shares_cannot_be_sent_to_a_wallet_the_issuer_has_not_cleared() {
    let w = world();
    let alice = w.wallet(10_000, 10_000);
    let shares = w.provide(&alice, 10_000, 10_000);

    let mallory = w.wallet(1, 1);
    w.deauthorize(&mallory);

    assert_eq!(
        w.hook
            .try_before_lp_transfer(&w.pool.address, &alice, &mallory),
        Err(Ok(HookError::RecipientNotAuthorized))
    );
    assert!(w.lp.try_transfer(&alice, &mallory, &100).is_err());
    assert_eq!(w.lp.balance(&mallory), 0);

    let bob = w.wallet(1, 1);
    w.lp.transfer(&alice, &bob, &100);
    assert_eq!(w.lp.balance(&bob), 100);
    assert_eq!(w.lp.balance(&alice), shares - 100);
}

#[test]
fn lp_shares_cannot_be_minted_to_an_uncleared_recipient() {
    let w = world();
    let alice = w.wallet(10_000, 10_000);
    let mallory = w.wallet(1, 1);
    w.deauthorize(&mallory);

    let res = w.pool.try_add_liquidity(
        &alice,
        &mallory,
        &Amounts {
            a: 10_000,
            b: 10_000,
        },
        &NONE,
    );
    assert!(res.is_err());
    assert_eq!(w.lp.total_supply(), 0);
    assert_eq!(w.rwa.balance(&alice), 10_000);
}

#[test]
fn an_uncleared_wallet_cannot_provide_liquidity() {
    let w = world();
    let mallory = w.wallet(10_000, 10_000);
    w.deauthorize(&mallory);
    assert_eq!(
        w.hook
            .try_before_add_liquidity(&w.pool.address, &mallory, &mallory),
        Err(Ok(HookError::NotAuthorized))
    );
    assert!(w
        .pool
        .try_add_liquidity(
            &mallory,
            &mallory,
            &Amounts {
                a: 10_000,
                b: 10_000
            },
            &NONE
        )
        .is_err());
}

#[test]
fn swap_recipient_is_checked_as_well_as_the_sender() {
    let w = world();
    let alice = w.wallet(10_000, 10_000);
    w.provide(&alice, 10_000, 10_000);

    // bob pays in usd and asks for the rwa to be sent to a wallet that is off the list
    let bob = w.wallet(0, 1_000);
    let mallory = w.wallet(1, 1);
    w.deauthorize(&mallory);

    let info = SwapInfo {
        sender: bob.clone(),
        recipient: mallory.clone(),
        token_in: w.usd.address.clone(),
        token_out: w.rwa.address.clone(),
        amount_in: 1_000,
    };
    assert_eq!(
        w.hook.try_before_swap(&w.pool.address, &info, &30),
        Err(Ok(HookError::RecipientNotAuthorized))
    );
    assert!(w
        .pool
        .try_swap(&bob, &mallory, &w.usd.address, &1_000, &0)
        .is_err());
    assert_eq!(w.usd.balance(&bob), 1_000);
}

#[test]
fn a_wallet_dropped_after_depositing_cannot_move_or_redeem_shares() {
    let w = world();
    let alice = w.wallet(10_000, 10_000);
    let shares = w.provide(&alice, 10_000, 10_000);
    w.deauthorize(&alice);

    let bob = w.wallet(1, 1);
    assert!(w.lp.try_transfer(&alice, &bob, &100).is_err());
    assert!(w
        .pool
        .try_remove_liquidity(&alice, &alice, &shares, &NONE)
        .is_err());
    assert_eq!(w.lp.balance(&alice), shares);
}
