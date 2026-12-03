# solana_deploy_cli

Build an [Anchor](https://www.anchor-lang.com/) workspace and deploy its program with the Solana CLI.

## Prerequisites

- Rust **1.89.0** (pinned in `rust-toolchain.toml`; `rustup` selects it automatically)
- [Anchor CLI](https://www.anchor-lang.com/docs/installation) on `PATH`
- [Solana CLI](https://solana.com/docs/intro/installation) on `PATH`
- A Solana keypair funded on the cluster you deploy to (the Solana CLI default keypair)

```bash
rustc --version
anchor --version
solana --version
```

## Usage

```bash
cargo run -- --path /path/to/anchor-workspace --network devnet
```

Release binary:

```bash
cargo build --release
./target/release/solana_deploy_cli --path /path/to/anchor-workspace --network devnet
```

`--path` must be an Anchor workspace (a directory that contains `Anchor.toml`). The default cluster is devnet.

### Flags

| Flag | Required | Default | Meaning |
|---|---|---|---|
| `-p, --path <DIR>` | yes | | Anchor workspace directory |
| `-n, --network <NETWORK>` | no | `devnet` | Cluster name |
| `-h, --help` | no | | Print help |
| `-V, --version` | no | | Print version |

### Networks

| Name | RPC URL passed to `solana program deploy` |
|---|---|
| `devnet` | `https://api.devnet.solana.com` |
| `testnet` | `https://api.testnet.solana.com` |
| `mainnet`, `mainnet-beta` | `https://api.mainnet-beta.solana.com` |
| `localhost`, `localnet` | `http://127.0.0.1:8899` |

Any other name exits with an error and does not run `anchor` or `solana`. Names are case-insensitive.

## What it runs

1. `anchor build` in the workspace.
2. Finds the program `.so` in `target/deploy` using the program names in `Anchor.toml` (hyphens in the name match underscore filenames).
3. `solana program deploy <file.so> --url <rpc>`.

The global Solana config is left unchanged. `--url` is passed only to that deploy command.

`anchor build` or `solana program deploy` failing, a missing `.so`, or an unknown network exits with status **1**. A missing `--path` exits with status **2**.

## Development

```bash
cargo fmt --check
cargo clippy --locked
cargo test --locked
```

Tests cover RPC mapping, `.so` selection, and failure handling. They do not contact a cluster.

## Limitations

- Deploys one program. If `Anchor.toml` matches more than one `.so`, the command stops and lists them.
- Does not airdrop SOL, create a keypair, write the program id back into `Anchor.toml`, or deploy an IDL.
- Uses the Solana CLI’s default keypair and signer settings.
- `mainnet` / `mainnet-beta` spends real SOL.
- This crate does not vendor the Solana CLI. `solana` and `anchor` must be on `PATH`.
