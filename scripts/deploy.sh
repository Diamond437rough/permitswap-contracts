#!/usr/bin/env bash
# usage: scripts/deploy.sh <stellar-identity> [network]
# deploys the hook and the factory, uploads the pool and lp wasm, writes deployments/<network>.json
# needs stellar-cli 30 or newer, set STELLAR to point at it if it isn't the one on PATH
set -euo pipefail

SOURCE=${1:?usage: scripts/deploy.sh <stellar-identity> [network]}
NETWORK=${2:-testnet}
STELLAR=${STELLAR:-stellar}
WASM=target/wasm32v1-none/release

cd "$(dirname "$0")/.."
"$STELLAR" contract build

common=(--source-account "$SOURCE" --network "$NETWORK")

pool_hash=$("$STELLAR" contract upload --wasm "$WASM/permitswap_pool.wasm" "${common[@]}")
lp_hash=$("$STELLAR" contract upload --wasm "$WASM/permitswap_lp_token.wasm" "${common[@]}")
hook_id=$("$STELLAR" contract deploy --wasm "$WASM/permitswap_sac_auth_hook.wasm" "${common[@]}")
factory_id=$("$STELLAR" contract deploy --wasm "$WASM/permitswap_factory.wasm" "${common[@]}")

"$STELLAR" contract invoke --id "$factory_id" "${common[@]}" -- \
  initialize --pool_wasm "$pool_hash" --lp_token_wasm "$lp_hash" >/dev/null

mkdir -p deployments
cat > "deployments/$NETWORK.json" <<JSON
{
  "network": "$NETWORK",
  "factory": "$factory_id",
  "sac_auth_hook": "$hook_id",
  "pool_wasm_hash": "$pool_hash",
  "lp_token_wasm_hash": "$lp_hash"
}
JSON
echo "wrote deployments/$NETWORK.json"
