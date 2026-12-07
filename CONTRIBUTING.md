# Contributing to rocky

Thanks for helping improve `rocky`.

## Development Setup

The easiest way to get Rust, Nix tooling, `deploy-rs`, `agenix`, `nixos-anywhere`, and `qemu` is via the Nix dev shell:

```bash
nix develop
```

If you use `direnv`, run `direnv allow`.

## Running Checks

Before opening a pull request, run the same checks that CI runs:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
nix flake check --no-build
nix build .#default --no-link
```

## Project Layout

- `src/`: `rocky` CLI and TUI implementation
- `tools/box/`: `rocky-box` local QEMU test-box runner
- `templates/`: NixOS fleet, host, partition, and provider templates (embedded at compile time via `build.rs`)
- `examples/`: Reference fleet configurations (e.g. `examples/supabase`)
- `tests/`: Integration tests

## Pull Requests

1. Fork the repository and create a branch from `main`.
2. Keep changes focused and add tests for new behavior or bug fixes.
3. Ensure all formatting, lint, and test checks pass.
4. Open a pull request describing what changed and why.
