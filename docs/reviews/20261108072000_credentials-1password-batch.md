# Credentials: 1Password, unlock, batch

## Participants

Andrei Makarov (@amkisko)

## Current storage

API key from secret backends only (no long-lived key file by design). Order: 1Password → Bitwarden → KeePassXC via `~/.scout/config.env` / `SCOUT_OP_*`.

## 1Password

Native: `op read` with `SCOUT_OP_ENTRY_PATH=op://Vault/Item` or vault/item/field settings. Documented in README.

## Fingerprint / unlock

1Password desktop biometric + CLI session. Bitwarden needs `bw unlock`. KeePassXC prompts per its CLI. No separate Touch ID API in-process.

## Batching

`scout batch` resolves the API key once when any operation needs the API, then reuses one `Client` for the plan. Local archive ops skip the vault. That is the intended single-unlock path.

Ruby alternative: `op run -- scout batch --file plan.json` or export `SCOUT_OP_*` once and call batch.
