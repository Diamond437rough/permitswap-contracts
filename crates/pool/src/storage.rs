use soroban_sdk::Env;

use crate::types::{Config, DataKey, PoolError};

// instance storage lives and dies with the contract, extend it on every call
const DAY: u32 = 17_280;
const BUMP_THRESHOLD: u32 = 30 * DAY;
const BUMP_TO: u32 = 60 * DAY;

pub fn bump(env: &Env) {
    env.storage().instance().extend_ttl(BUMP_THRESHOLD, BUMP_TO);
}

pub fn has_config(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Config)
}

pub fn read_config(env: &Env) -> Result<Config, PoolError> {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(PoolError::NotInitialized)
}

pub fn write_config(env: &Env, config: &Config) {
    env.storage().instance().set(&DataKey::Config, config);
}

pub fn read_reserves(env: &Env) -> (i128, i128) {
    env.storage()
        .instance()
        .get(&DataKey::Reserves)
        .unwrap_or((0, 0))
}

pub fn write_reserves(env: &Env, reserve_a: i128, reserve_b: i128) {
    env.storage()
        .instance()
        .set(&DataKey::Reserves, &(reserve_a, reserve_b));
}
