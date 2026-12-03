# Solana deploy CLI

Small command-line tool that builds an [Anchor](https://www.anchor-lang.com/) workspace and deploys its program with the Solana CLI.

The Rust project lives in [`solana_deploy_cli`](solana_deploy_cli). A downloaded Agave/Solana release may also sit in `solana-cli/` on this machine. That folder is local only: it is gitignored, and this tool does not call those binaries. It uses `anchor` and `solana` from `PATH`.

## Prerequisites

- Rust **1.89.0** (pinned in `rust-toolchain.toml`; `rustup` selects it automatically)
- [Anchor CLI](https://www.anchor-lang.com/docs/installation) on `PATH`
- [Solana CLI](https://solana.com/docs/intro/installation) on `PATH`
- A Solana keypair funded on the cluster you deploy to (the Solana CLI default keypair)

Check the toolchain from this directory:

```bash
rustc --version
anchor --version
solana --version
```

## Usage

From this directory:

```bash
cargo run --manifest-path solana_deploy_cli/Cargo.toml -- --path /path/to/anchor-workspace
```

Or from `solana_deploy_cli` after `cargo build --release`:

```bash
./target/release/solana_deploy_cli --path /path/to/anchor-workspace --network devnet
```

`--path` must be an Anchor workspace (a directory that contains `Anchor.toml`). The default cluster is devnet.

```bash
solana_deploy_cli --path ~/code/my-anchor-app --network mainnet
```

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
cd solana_deploy_cli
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
- `solana-cli/` in the parent folder, including `*.tar.bz2` and the extracted binaries, is not part of the source repo. After a browser download, macOS may quarantine those binaries (`xattr -dr com.apple.quarantine solana-cli/solana-release` clears it locally). Install the Solana CLI separately so `solana` is on `PATH`.
