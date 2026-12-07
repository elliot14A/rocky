# Rocky Agent Instructions

`rocky` is an opinionated NixOS fleet deployment CLI and TUI written in Rust. It generates and manages standard Nix flakes backed by Disko, `nixos-anywhere`, `agenix`, Tailscale, `nftables`, and `deploy-rs`.

## Repository Layout

- `src/`: `rocky` CLI, TUI, Nix AST/eval helpers, crypto, SSH, and process runners
- `tools/box/`: `rocky-box` local QEMU test-box runner
- `templates/`: NixOS fleet, host, partition, and provider templates (embedded at build time via `build.rs`)
- `examples/supabase/`: 3-node Supabase reference fleet
- `tests/`: Rust and Nix evaluation integration tests

## Engineering Rules

- **Error handling:** Never use `panic!`, `unwrap()`, or `expect()` in application or CLI code. Reserve `unwrap()` strictly for tests. Use typed `snafu` errors.
- **Safe Nix file updates:** Never edit live `.nix` files (`fleet.nix`, `keys.nix`, `secrets.nix`, `service.nix`) in place. Stage edits via a temporary file, validate syntax with `nix-instantiate --parse`, and atomically replace only if validation passes.
- **Identifier validation:** Reject path traversal (`..`, `/`, `\`) and validate entity names against `^[a-zA-Z0-9_-]+$` before constructing filesystem paths.
- **Subprocess cleanup:** Ensure spawned child processes (`ssh`, `nixos-anywhere`, `deploy`, editors) are cleaned up cleanly on cancellation or exit.
- **Networking boundary:** Caddy terminates TLS on edge hosts and forwards over Tailscale; `nftables` handles Layer 4 replica load balancing on the destination host. Do not configure Caddy to load-balance across replicas.
- **Template embedding:** `build.rs` embeds everything under `templates/` at compile time. Run `cargo test` after template changes to verify embedded template evaluation.

## Verification Commands

Run before concluding any task or opening a PR:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
nix flake check --no-build
```

For `tests/nix.rs`, ensure `NIX_PATH=nixpkgs=flake:nixpkgs` is set if `<nixpkgs>` is not in your default search path.
