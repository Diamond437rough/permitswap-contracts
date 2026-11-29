use soroban_sdk::{contractclient, Address, Env};

// just the calls the pool makes, so the pool wasm doesn't pull in the token contract
#[allow(dead_code)]
#[contractclient(name = "LpClient")]
pub trait LpInterface {
    fn total_supply(env: Env) -> i128;
    fn pool_mint(env: Env, to: Address, amount: i128);
    fn pool_burn(env: Env, from: Address, amount: i128);
}
