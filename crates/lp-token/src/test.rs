use permitswap_hook_interface::HookError;
use soroban_sdk::{
    contract, contractimpl, symbol_short,
    testutils::{Address as _, Ledger, MuxedAddress as _},
    token::TokenClient,
    Address, Env, MuxedAddress, String,
};

use crate::{LpToken, LpTokenClient};

#[contract]
struct MockHook;

#[contractimpl]
impl MockHook {
    pub fn block(env: Env, who: Address) {
        env.storage()
            .instance()
            .set(&symbol_short!("blocked"), &who);
    }

    pub fn before_lp_transfer(
        env: Env,
        _pool: Address,
        _from: Address,
        to: Address,
    ) -> Result<(), HookError> {
        let blocked: Option<Address> = env.storage().instance().get(&symbol_short!("blocked"));
        if blocked == Some(to) {
            return Err(HookError::RecipientNotAuthorized);
        }
        Ok(())
    }
}

struct Ctx {
    env: Env,
    lp: LpTokenClient<'static>,
    hook: MockHookClient<'static>,
    pool: Address,
}

fn setup() -> Ctx {
    let env = Env::default();
    env.mock_all_auths();
    let pool = Address::generate(&env);
    let hook_id = env.register(MockHook, ());
    let lp_id = env.register(LpToken, ());
    let lp = LpTokenClient::new(&env, &lp_id);
    lp.initialize(
        &pool,
        &hook_id,
        &7,
        &String::from_str(&env, "Permitswap LP"),
        &String::from_str(&env, "PSLP"),
    );
    let hook = MockHookClient::new(&env, &hook_id);
    Ctx {
        env,
        lp,
        hook,
        pool,
    }
}

#[test]
fn metadata_is_set() {
    let c = setup();
    assert_eq!(c.lp.decimals(), 7);
    assert_eq!(c.lp.symbol(), String::from_str(&c.env, "PSLP"));
    assert_eq!(c.lp.total_supply(), 0);
}

#[test]
fn cannot_initialize_twice() {
    let c = setup();
    let other = Address::generate(&c.env);
    let res = c.lp.try_initialize(
        &other,
        &other,
        &7,
        &String::from_str(&c.env, "x"),
        &String::from_str(&c.env, "x"),
    );
    assert!(res.is_err());
}

#[test]
fn mint_needs_the_pool_to_authorize() {
    let c = setup();
    let alice = Address::generate(&c.env);
    c.lp.pool_mint(&alice, &500);
    let auths = c.env.auths();
    assert_eq!(auths[0].0, c.pool);
    assert_eq!(c.lp.balance(&alice), 500);
    assert_eq!(c.lp.total_supply(), 500);
}

#[test]
fn pool_burn_lowers_supply() {
    let c = setup();
    let alice = Address::generate(&c.env);
    c.lp.pool_mint(&alice, &500);
    c.lp.pool_burn(&alice, &200);
    assert_eq!(c.lp.balance(&alice), 300);
    assert_eq!(c.lp.total_supply(), 300);
    assert!(c.lp.try_pool_burn(&alice, &301).is_err());
}

#[test]
fn transfer_moves_shares() {
    let c = setup();
    let (alice, bob) = (Address::generate(&c.env), Address::generate(&c.env));
    c.lp.pool_mint(&alice, &500);
    c.lp.transfer(&alice, &bob, &120);
    assert_eq!(c.lp.balance(&alice), 380);
    assert_eq!(c.lp.balance(&bob), 120);
    assert_eq!(c.lp.total_supply(), 500);
}

#[test]
fn transfer_to_unauthorized_recipient_is_blocked() {
    let c = setup();
    let (alice, bob) = (Address::generate(&c.env), Address::generate(&c.env));
    c.lp.pool_mint(&alice, &500);
    c.hook.block(&bob);
    assert!(c.lp.try_transfer(&alice, &bob, &120).is_err());
    assert_eq!(c.lp.balance(&alice), 500);
    assert_eq!(c.lp.balance(&bob), 0);
}

#[test]
fn transfer_from_is_gated_and_spends_allowance() {
    let c = setup();
    let (alice, bob, carol) = (
        Address::generate(&c.env),
        Address::generate(&c.env),
        Address::generate(&c.env),
    );
    c.lp.pool_mint(&alice, &500);
    c.lp.approve(&alice, &bob, &300, &1_000);
    c.lp.transfer_from(&bob, &alice, &carol, &100);
    assert_eq!(c.lp.allowance(&alice, &bob), 200);
    assert_eq!(c.lp.balance(&carol), 100);

    c.hook.block(&carol);
    assert!(c.lp.try_transfer_from(&bob, &alice, &carol, &50).is_err());
    assert_eq!(c.lp.allowance(&alice, &bob), 200);
}

#[test]
fn allowance_expires() {
    let c = setup();
    let (alice, bob) = (Address::generate(&c.env), Address::generate(&c.env));
    c.lp.pool_mint(&alice, &500);
    c.lp.approve(&alice, &bob, &300, &100);
    c.env.ledger().with_mut(|l| l.sequence_number = 101);
    assert_eq!(c.lp.allowance(&alice, &bob), 0);
    assert!(c.lp.try_transfer_from(&bob, &alice, &bob, &1).is_err());
}

#[test]
fn rejects_overdraft_and_negative_amounts() {
    let c = setup();
    let (alice, bob) = (Address::generate(&c.env), Address::generate(&c.env));
    c.lp.pool_mint(&alice, &10);
    assert!(c.lp.try_transfer(&alice, &bob, &11).is_err());
    assert!(c.lp.try_transfer(&alice, &bob, &-1).is_err());
}

#[test]
fn holder_burn_shrinks_supply() {
    let c = setup();
    let alice = Address::generate(&c.env);
    c.lp.pool_mint(&alice, &500);
    c.lp.burn(&alice, &100);
    assert_eq!(c.lp.total_supply(), 400);
}

#[test]
fn works_through_the_standard_token_client() {
    let c = setup();
    let (alice, bob) = (Address::generate(&c.env), Address::generate(&c.env));
    c.lp.pool_mint(&alice, &500);
    let std = TokenClient::new(&c.env, &c.lp.address);
    std.transfer(&alice, &bob, &50);
    assert_eq!(std.balance(&bob), 50);
}

#[test]
fn transfer_to_muxed_address_lands_on_base_address() {
    // SEP-41 specifies that the `to` parameter of `transfer` accepts a
    // MuxedAddress, but balance lookup uses the base Address only. The muxed
    // id is intentionally dropped: balances are keyed by canonical address,
    // not by muxed sub-account.
    let c = setup();
    let alice = Address::generate(&c.env);
    c.lp.pool_mint(&alice, &300);

    // Generate a muxed address. The muxed id is embedded in the address itself;
    // balance() only accepts a base Address, so we resolve via .address().
    let bob_muxed = MuxedAddress::generate(&c.env);
    c.lp.transfer(&alice, &bob_muxed, &100);

    // The balance appears on the canonical base address, not a separate sub-account.
    assert_eq!(c.lp.balance(&bob_muxed.address()), 100);
    assert_eq!(c.lp.balance(&alice), 200);
}
