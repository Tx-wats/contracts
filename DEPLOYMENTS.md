# Deployments

This file tracks deployed contract addresses for each network.  
After running `scripts/deploy.sh`, replace the placeholder values with the printed addresses and commit the update.

> **Address format:** Stellar contract addresses are 56-character strings beginning with `C`  
> (e.g. `CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4`).  
> Testnet addresses are only valid until the next testnet reset.

---

## Stellar Testnet

| Contract | Address | WASM Hash |
|---|---|---|
| Alert Registry | `CDSO4GGZH7KBUQYKOIQDCMCFSRYEPOVDUX7Z4IB5TWNTLT2GDRKDQOYR` | `TODO` | `TODO` |
| Watcher Registry | `CCSHRYACRNVSLC5NP3V2DL6LGID57TQT2TJXVUVXBBZX6SED6N3F7X6J` | `TODO` | `TODO` |

Deployed and initialized on 2026-08-17. Verified end to end on-chain:
`register_alert` → `get_alert`, then a full `propose_webhook` → `confirm_webhook`
rotation emitting `alert.wh_prop` and `alert.wh_conf`.

- [Alert Registry on Stellar Expert](https://stellar.expert/explorer/testnet/contract/CDSO4GGZH7KBUQYKOIQDCMCFSRYEPOVDUX7Z4IB5TWNTLT2GDRKDQOYR)
- [Watcher Registry on Stellar Expert](https://stellar.expert/explorer/testnet/contract/CCSHRYACRNVSLC5NP3V2DL6LGID57TQT2TJXVUVXBBZX6SED6N3F7X6J)

### Testnet Network Details

| Parameter | Value |
|---|---|
| Network | Testnet |
| RPC URL | `https://soroban-testnet.stellar.org` |
| Network Passphrase | `Test SDF Network ; September 2015` |
| Horizon URL | `https://horizon-testnet.stellar.org` |

> **Periodic Liveness Check:** Testnet resets wipe contract state. Run `./scripts/check-testnet-deployments.sh` to check liveness.
> A daily CI job automatically validates that the addresses above are still live.
> For reset recovery instructions, see the [Deployment & Testnet Liveness Guide](docs/deployment-guide.md).

### Testnet Admin Key & Key Holding

The testnet contracts are deployed and administered by the identity configured via `STELLAR_IDENTITY` (defaults to `deployer`).
- **Identity & Address:** Initial deployments use the `deployer` address created in the local keystore, or imported from the `TESTNET_DEPLOYER_SECRET` repository secret. When that secret is unset, the deploy workflow generates an ephemeral `deployer` identity for the run and logs that it did so.
- **Key Holding & Persistence:** On CI and development workstations, the private key corresponding to the deployer address must be saved in repository secrets (`TESTNET_DEPLOYER_SECRET`) or secure key vaults. `scripts/deploy.sh` will preserve an existing `deployer` key rather than overwriting it, ensuring that administrative rights (such as invoking `scripts/upgrade.sh`) remain accessible across consecutive workflow runs.
- **Watcher roles are separate:** watcher addresses are the off-chain polling/delivery nodes registered in `WatcherRegistry`; they hold no administrative rights. They come from the `TESTNET_WATCHER_ADDRESSES` repository variable (see [docs/deployment-guide.md](docs/deployment-guide.md)), never from the deployer identity, so the admin is not the sole authorized watcher.

---

## Stellar Mainnet

| Contract | Address | WASM Hash |
|---|---|---|
| Alert Registry | `CXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX` | `TODO` |
| Watcher Registry | `CXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX` | `TODO` |

### Mainnet Network Details

| Parameter | Value |
|---|---|
| Network | Mainnet (Public) |
| RPC URL | `https://mainnet.stellar.validationcloud.io/v1/<API_KEY>` |
| Network Passphrase | `Public Global Stellar Network ; September 2015` |
| Horizon URL | `https://horizon.stellar.org` |

> Mainnet has not been deployed yet. Replace placeholders and remove this note once a production deployment is made.

---

## How to Update This File

1. Run the deploy script with at least one watcher address (`--watcher` is repeatable, and gating requires at least one entry unless `--no-gating` is passed):
   ```bash
   bash scripts/deploy.sh --watcher <WATCHER_ADDRESS>
   ```
2. Copy the contract addresses and WASM hashes printed at the end of the script output.
3. Replace the corresponding `CXXX...` placeholders and `TODO` hashes in the table above.
4. Commit the update:
   ```bash
   git add DEPLOYMENTS.md
   git commit -m "deploy: update contract addresses for <network> (<date>)"
   ```

---

## Deployment History

> **Tooling Note:** Deployments and build optimizations use Stellar CLI pinned to `v28.0.0` (Issue #285).

| Date | Network | Contract | Address | WASM Hash | CLI Version | Notes |
|---|---|---|---|---|---|---|
| 2026-10-20 | Testnet | Alert Registry | `CDSO4GGZH7KBUQYKOIQDCMCFSRYEPOVDUX7Z4IB5TWNTLT2GDRKDQOYR` | `TODO` | verified locally against quickstart |
| 2026-10-20 | Testnet | Watcher Registry | `CCSHRYACRNVSLC5NP3V2DL6LGID57TQT2TJXVUVXBBZX6SED6N3F7X6J` | `TODO` | verified locally against quickstart |
| — | — | — | — | — | — | Initial placeholder |
