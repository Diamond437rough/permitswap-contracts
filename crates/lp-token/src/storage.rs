use soroban_sdk::{contracterror, contracttype, Address, Env, String};

const DAY: u32 = 17_280;
const INSTANCE_BUMP_THRESHOLD: u32 = 30 * DAY;
const INSTANCE_BUMP_TO: u32 = 60 * DAY;
const BALANCE_BUMP_THRESHOLD: u32 = 60 * DAY;
const BALANCE_BUMP_TO: u32 = 120 * DAY;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum TokenError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    InvalidAmount = 3,
    InsufficientBalance = 4,
    InsufficientAllowance = 5,
    BadExpiration = 6,
}

#[contracttype]
#[derive(Clone)]
pub struct Meta {
    pub pool: Address,
    pub hook: Address,
    pub decimals: u32,
    pub name: String,
    pub symbol: String,
}

#[contracttype]
#[derive(Clone)]
pub struct AllowanceKey {
    pub from: Address,
    pub spender: Address,
}

#[contracttype]
#[derive(Clone)]
pub struct AllowanceValue {
    pub amount: i128,
    pub live_until: u32,
}

#[contracttype]
pub enum DataKey {
    Meta,
    TotalSupply,
    Balance(Address),
    Allowance(AllowanceKey),
}

pub fn bump(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_BUMP_THRESHOLD, INSTANCE_BUMP_TO);
}

pub fn has_meta(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Meta)
}

pub fn read_meta(env: &Env) -> Result<Meta, TokenError> {
    bump(env);
    env.storage()
        .instance()
        .get(&DataKey::Meta)
        .ok_or(TokenError::NotInitialized)
}

pub fn write_meta(env: &Env, meta: &Meta) {
    env.storage().instance().set(&DataKey::Meta, meta);
}

pub fn read_supply(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&DataKey::TotalSupply)
        .unwrap_or(0)
}

pub fn write_supply(env: &Env, supply: i128) {
    env.storage().instance().set(&DataKey::TotalSupply, &supply);
}

pub fn read_balance(env: &Env, id: &Address) -> i128 {
    let key = DataKey::Balance(id.clone());
    let bal: Option<i128> = env.storage().persistent().get(&key);
    if bal.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, BALANCE_BUMP_THRESHOLD, BALANCE_BUMP_TO);
    }
    bal.unwrap_or(0)
}

pub fn write_balance(env: &Env, id: &Address, amount: i128) {
    let key = DataKey::Balance(id.clone());
    env.storage().persistent().set(&key, &amount);
    env.storage()
        .persistent()
        .extend_ttl(&key, BALANCE_BUMP_THRESHOLD, BALANCE_BUMP_TO);
}

pub fn read_allowance(env: &Env, from: &Address, spender: &Address) -> AllowanceValue {
    let key = DataKey::Allowance(AllowanceKey {
        from: from.clone(),
        spender: spender.clone(),
    });
    let val: Option<AllowanceValue> = env.storage().temporary().get(&key);
    match val {
        Some(v) if v.live_until >= env.ledger().sequence() => v,
        _ => AllowanceValue {
            amount: 0,
            live_until: 0,
        },
    }
}

pub fn write_allowance(
    env: &Env,
    from: &Address,
    spender: &Address,
    amount: i128,
    live_until: u32,
) {
    let key = DataKey::Allowance(AllowanceKey {
        from: from.clone(),
        spender: spender.clone(),
    });
    env.storage()
        .temporary()
        .set(&key, &AllowanceValue { amount, live_until });
    if amount > 0 {
        let ttl = live_until.saturating_sub(env.ledger().sequence());
        env.storage().temporary().extend_ttl(&key, ttl, ttl);
    }
}
