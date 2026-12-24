# Deployment & Testnet Liveness Guide

This guide describes how TxWatch contracts are deployed, monitored for liveness on Stellar Testnet, and recovered when periodic network resets occur.

---

## 1. Overview of Deployed Contracts

TxWatch maintains two core Soroban smart contracts:

1. **`AlertRegistry`**: Manages on-chain alert configurations, two-phase webhook rotations, and rule subscriptions.
2. **`WatcherRegistry`**: Manages authorized watcher node identities and multi-admin controls.

Tracked deployment addresses and network parameters are recorded in [`DEPLOYMENTS.md`](../DEPLOYMENTS.md).

---

## 2. Testnet Resets & Address Expiration

### Why Testnet Resets Happen
The Stellar Development Foundation (SDF) periodically resets the Stellar Testnet (typically once per quarter or as announced) to clean up ledger state and maintain testnet performance.

When a reset occurs:
- All contract bytecode, storage entries, accounts, and balances on the testnet ledger are **permanently wiped**.
- Existing contract IDs (e.g. `CDSO4...`, `CCSHR...`) become non-existent and will return `404 Not Found` upon query.
- Addresses documented in `DEPLOYMENTS.md` become stale until redeployed.

---

## 3. Automated Liveness Monitoring

To prevent developers and integration pipelines from encountering silent failures from expired testnet contracts:

### A. Scheduled CI Check
A GitHub Actions workflow ([`.github/workflows/check-testnet-deployments.yml`](../.github/workflows/check-testnet-deployments.yml)) runs daily at `00:00 UTC` (and on manual `workflow_dispatch`):
1. Queries the Soroban RPC `getHealth` endpoint.
2. Extracts active testnet contract addresses from `DEPLOYMENTS.md`.
3. Queries `getLedgerEntries` for each contract's persistent instance entry, then for its WASM code entry (hash read from the instance), and verifies both remain live and unarchived.
4. Warns when either entry has less than ~7 days (120 960 ledgers) of TTL left, without failing the check.
5. Fails loudly if an RPC request fails or any instance or code entry is missing or archived. A failed check opens one deduplicated GitHub issue; a later successful check closes it.

### B. Local CLI Check
You can run the liveness check locally at any time:

```bash
./scripts/check-testnet-deployments.sh
```

Sample output when contracts are live:
```
=======================================================
TxWatch Testnet Deployment Liveness Check
=======================================================
RPC URL:          https://soroban-testnet.stellar.org
Deployments File: DEPLOYMENTS.md

--> Checking Soroban Testnet RPC health...
    RPC is healthy. Latest ledger: 4362672

--> Verifying 2 contract instance(s)...
    [LIVE] Alert Registry (CDSO4GGZH7KBUQYKOIQDCMCFSRYEPOVDUX7Z4IB5TWNTLT2GDRKDQOYR)
    [LIVE] Watcher Registry (CCSHRYACRNVSLC5NP3V2DL6LGID57TQT2TJXVUVXBBZX6SED6N3F7X6J)

=======================================================
ALL TESTNET CONTRACT INSTANCES ARE LIVE
=======================================================
```

---

## 4. Remediation: Recovery from a Testnet Reset

When the liveness check fails or an SDF testnet reset occurs, follow these steps to redeploy and update all systems.

### Step 0: Confirm the Failure Is a Reset
Open the failed workflow run and check the cause before redeploying. An RPC outage (a failed `getHealth` or a request error) is transient: re-run the workflow with `workflow_dispatch`, or run `./scripts/check-testnet-deployments.sh`, once the RPC recovers. Continue only if the check reports a contract instance as missing. If an instance is only archived, restore its TTL instead of redeploying.

### Deployer/admin vs. watcher roles

Deploys involve two independent roles:

- The **deployer/admin identity** (`deployer`, provisioned from `TESTNET_DEPLOYER_SECRET` on testnet and `MAINNET_DEPLOYER_SECRET` on mainnet) signs deployments and upgrades. Its address becomes the admin of both contracts, so it owns the administrative rights: running `scripts/upgrade.sh` and managing the watcher list.
- **Watcher addresses** are the off-chain polling/delivery nodes registered in `WatcherRegistry`. They hold no administrative rights; the registry only records which accounts may deliver alerts for the contracts in their scope.

Watchers are configured independently of the deployer so the admin identity is never the sole authorized watcher. The deploy workflows read the `TESTNET_WATCHER_ADDRESSES` and `MAINNET_WATCHER_ADDRESSES` repository variables, and manual deploys pass watcher addresses via `--watcher`. See [`docs/watcher-registry.md`](watcher-registry.md) for the watcher-side duties.

### Step 1: Fund Deployer Account
Ensure your Stellar deployer key is funded on testnet via Friendbot:

```bash
# If using Stellar CLI
stellar keys fund deployer --network testnet

# Or via Friendbot curl
curl "https://friendbot.stellar.org?addr=$(stellar keys address deployer)"
```

### Step 2: Build and Deploy Contracts
Run the deployment script:

```bash
bash scripts/deploy.sh --watcher <WATCHER_ADDRESS>
```

`--watcher` is repeatable and takes a Stellar account address (`G...`, 56 characters), never a contract ID. Gating (the default) requires at least one: `set_watcher_registry` rejects a registry with no watchers, so the script fails early if none are given. Pass `--no-gating` to deploy without gating. On mainnet the script asks for confirmation unless `--yes` is passed.

This will:
- Compile `alert-registry` and `watcher-registry` to optimized `wasm32-unknown-unknown` binaries using single-crate `--locked` builds.
- Install the WASM bytecode onto Testnet.
- Instantiate `AlertRegistry` and `WatcherRegistry` with the deployer/admin address. Each contract's `__constructor` initializes it atomically during deployment, closing the deploy-then-initialize front-running window. Do not call `initialize` afterwards; it is deprecated and returns `AlreadyInitialized` on constructor-deployed contracts.
- Register each `--watcher` address on `WatcherRegistry`, then wire up watcher-gating on `AlertRegistry` by invoking `set_watcher_registry` pointing to `WatcherRegistry` (unless `--no-gating` is passed).
- Verify that `AlertRegistry` reports the expected admin (`get_admin`) and gated `WatcherRegistry` (`get_watcher_registry`). The script exits non-zero on any mismatch.
- Print the newly assigned contract addresses and WASM hashes.

### Step 3: Verify Deployed WASM Hashes
Confirm that deployed bytecode matches the local build:

```bash
./scripts/verify.sh --contract alert-registry --contract-id <NEW_ALERT_ID> --network testnet
./scripts/verify.sh --contract watcher-registry --contract-id <NEW_WATCHER_ID> --network testnet
```

### Step 4: Update `DEPLOYMENTS.md`
Update the table in [`DEPLOYMENTS.md`](../DEPLOYMENTS.md) with the new contract IDs and WASM hashes:

```markdown
## Stellar Testnet

| Contract | Address | WASM Hash |
|---|---|---|
| Alert Registry | `<NEW_ALERT_ID>` | `<NEW_WASM_HASH>` |
| Watcher Registry | `<NEW_WATCHER_ID>` | `<NEW_WASM_HASH>` |
```

Commit and push the update:
```bash
git add DEPLOYMENTS.md
git commit -m "deploy: update testnet addresses after network reset"
git push
```

### Step 5: Update TypeScript Bindings & Sister Repositories
1. Re-generate TypeScript bindings:
   ```bash
   stellar contract bindings typescript \
     --wasm target/wasm32-unknown-unknown/release/alert_registry.wasm \
     --output-dir bindings/alert-registry \
     --overwrite

   stellar contract bindings typescript \
     --wasm target/wasm32-unknown-unknown/release/watcher_registry.wasm \
     --output-dir bindings/watcher-registry \
     --overwrite
   ```
2. Update the contract addresses in `stellar-txwatch-core` and `stellar-txwatch-web` environment configs (`.env` / configuration constants).

### Automated Testnet Deploys

Tag pushes trigger [`.github/workflows/deploy-testnet.yml`](../.github/workflows/deploy-testnet.yml), which:

- Provisions the deployer identity from the `TESTNET_DEPLOYER_SECRET` repository secret. When that secret is unset, the workflow generates an ephemeral `deployer` identity for the run and logs that it is doing so; administrative rights over that deployment are then lost with the runner.
- Reads the `TESTNET_WATCHER_ADDRESSES` repository variable and registers each entry as a watcher. Entries are Stellar account addresses separated by newlines, commas and/or whitespace, and each must match `^G[A-Z2-7]{55}$`; the workflow fails with the offending entry named when one does not. An empty variable fails the workflow, because `scripts/deploy.sh` gating requires at least one watcher.

---

## 5. Mainnet Deployments

Mainnet contracts are permanent and do not reset. Follow the release procedure outlined in [`docs/compatibility.md`](compatibility.md) and [`CONTRIBUTING.md`](../CONTRIBUTING.md) when deploying to mainnet.

### Required Secrets & Identity Provisioning

Production mainnet deployments via the automated workflow ([`.github/workflows/deploy-mainnet.yml`](../.github/workflows/deploy-mainnet.yml)) run under the protected GitHub environment **`mainnet-production`**.

The following secrets must be configured in repository settings:

| Secret Name | Scope / Environment | Description |
|---|---|---|
| `MAINNET_DEPLOYER_SECRET` | `mainnet-production` | Secret Stellar private key (starts with `S...`) for the production deployer account. |
| `MAINNET_RPC_URL` | `mainnet-production` | Soroban RPC endpoint for the public network (there is no public default RPC on mainnet). The deploy step fails with a message naming this secret when it is unset. |

The workflow provisions this key securely into the runner's Stellar keystore before execution:
```bash
stellar keys add deployer --secret-key <<< "$MAINNET_DEPLOYER_SECRET"
```

### Mainnet Watcher Configuration

The workflow registers watchers from the `MAINNET_WATCHER_ADDRESSES` repository variable, using the same separators (newlines, commas and/or whitespace) and the same `^G[A-Z2-7]{55}$` validation as `TESTNET_WATCHER_ADDRESSES`. Every malformed entry fails the workflow with the offending entry named, and an empty configuration fails before any XLM is spent.

When `MAINNET_WATCHER_ADDRESSES` is empty the workflow falls back to the legacy single-address `MAINNET_WATCHER_ADDRESS` variable, validated the same way, so existing repository configuration keeps working. Each validated entry is forwarded to `scripts/deploy.sh` as a repeated `--watcher` argument, keeping the admin identity out of the watcher list.

### Upgrades on Mainnet

Contract upgrades on mainnet are performed using `scripts/upgrade.sh`:
- Bytecode is uploaded using `stellar contract upload` (replacing the deprecated `contract install`).
- The script checks and displays both current on-chain WASM hash and new WASM hash.
- After a direct upgrade it re-reads the deployed WASM hash and fails on mismatch. For `alert-registry` it compares `get_schema_version` with the new code's `CURRENT_SCHEMA_VERSION` and calls `migrate` until the migration completes.
- To prevent accidental production upgrades, interactive confirmation is required, or `--yes` must be provided explicitly:
```bash
./scripts/upgrade.sh \
  --contract alert-registry \
  --contract-id <MAINNET_ALERT_CONTRACT_ID> \
  --network mainnet \
  --yes
```
