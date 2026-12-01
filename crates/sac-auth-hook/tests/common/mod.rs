#![allow(dead_code)]

use permitswap_lp_token::{LpToken, LpTokenClient};
use permitswap_pool::{Amounts, Pool, PoolClient};
use permitswap_sac_auth_hook::{SacAuthHook, SacAuthHookClient};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::{StellarAssetClient, TokenClient},
    Address, Env, String,
};

pub const NONE: Amounts = Amounts { a: 0, b: 0 };

pub struct World {
    pub env: Env,
    pub pool: PoolClient<'static>,
    pub lp: LpTokenClient<'static>,
    pub hook: SacAuthHookClient<'static>,
    pub rwa: TokenClient<'static>,
    pub usd: TokenClient<'static>,
    pub rwa_admin: StellarAssetClient<'static>,
    pub usd_admin: StellarAssetClient<'static>,
}

pub fn world() -> World {
    build(false, false)
}

pub fn world_with_clawback() -> World {
    build(true, false)
}

// the setup a real regulated issuer runs: nobody holds the asset until the issuer says so
pub fn world_regulated() -> World {
    build(true, true)
}

fn build(clawback: bool, required: bool) -> World {
    let env = Env::default();
    env.mock_all_auths();
    let rwa_issuer = Address::generate(&env);
    let usd_issuer = Address::generate(&env);
    let rwa = env.register_stellar_asset_contract_v2(rwa_issuer);
    let usd = env.register_stellar_asset_contract_v2(usd_issuer);
    // the issuer must be able to revoke, otherwise there is no list to read
    rwa.issuer().set_flag(IssuerFlags::RevocableFlag);
    usd.issuer().set_flag(IssuerFlags::RevocableFlag);
    if required {
        rwa.issuer().set_flag(IssuerFlags::RequiredFlag);
    }
    if clawback {
        rwa.issuer().set_flag(IssuerFlags::ClawbackEnabledFlag);
    }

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
    pub fn wallet(&self, rwa: i128, usd: i128) -> Address {
        let who = Address::generate(&self.env);
        self.rwa_admin.mint(&who, &rwa);
        self.usd_admin.mint(&who, &usd);
        who
    }

    // onboarding as the issuer would do it, authorize first and only then fund
    pub fn onboard(&self, rwa: i128, usd: i128) -> Address {
        let who = Address::generate(&self.env);
        self.rwa_admin.set_authorized(&who, &true);
        self.rwa_admin.mint(&who, &rwa);
        self.usd_admin.mint(&who, &usd);
        who
    }

    // issuer pulls the wallet off its list
    pub fn deauthorize(&self, who: &Address) {
        self.rwa_admin.set_authorized(who, &false);
    }

    pub fn provide(&self, who: &Address, a: i128, b: i128) -> i128 {
        self.pool.add_liquidity(who, who, &Amounts { a, b }, &NONE)
    }

    pub fn reauthorize(&self, who: &Address) {
        self.rwa_admin.set_authorized(who, &true);
    }

    pub fn claw(&self, from: &Address, amount: i128) {
        self.rwa_admin.clawback(from, &amount);
    }
}
