# rocky

[![CI](https://github.com/elliot14A/rocky/actions/workflows/ci.yml/badge.svg)](https://github.com/elliot14A/rocky/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Declarative NixOS fleet deployment tool written in Rust.

`rocky` bootstraps blank VPS or bare-metal servers with Disko and `nixos-anywhere`, connects them over a private Tailscale mesh, scopes `agenix` secrets per host, and deploys updates atomically with `deploy-rs` — with no cluster daemons or control-plane servers.

## Highlights

- **Zero control plane:** Compile-time service discovery resolves co-located services to `127.0.0.1` and cross-host traffic to Tailscale IPs.
- **Kernel L4 load balancing:** Service replicas are balanced directly in `nftables` DNAT on the destination host.
- **One-command bootstrap:** Generates host Ed25519 keys, wipes disks via Disko, installs NixOS via `nixos-anywhere`, and rekeys `agenix` secrets.
- **Scoped secrets:** Each host only decrypts secrets required by the services assigned to it.
- **Atomic deploys & TUI:** Interactive TUI (`rocky`) or CLI (`rocky up <env>`) with `deploy-rs` automatic rollback on activation failure.

## Install

### Nix Flakes

```bash
# Run directly
nix run github:elliot14A/rocky

# Or install into your profile
nix profile install github:elliot14A/rocky
```

### Prebuilt Binaries

Download the latest release tarball for Linux (`x86_64`, `aarch64`) or macOS (`x86_64`, `aarch64`) from [GitHub Releases](https://github.com/elliot14A/rocky/releases). Note that prebuilt tarballs and `cargo install` builds require the runtime dependencies below to be installed on your `PATH`.

### From Source

```bash
git clone https://github.com/elliot14A/rocky.git
cd rocky
cargo install --path .
```

> **Runtime dependencies:** `nix`, `nixos-anywhere`, `deploy-rs`, `agenix`, `age`, `openssh`, and `tailscale` (all included automatically in the Nix flake package and `nix develop` shell).

## Quickstart

```bash
rocky init my-fleet && cd my-fleet
rocky env new prod
rocky host new edge --env prod --provider hetzner
rocky service new api --host edge --env prod
rocky secret new prod api-key
rocky up prod
```

Run `rocky` with no arguments to open the interactive TUI, or `rocky --help` for all commands.

## Examples

- [examples/supabase](examples/supabase/README.md) — 3-node Supabase-style stack (`db`, `app`, `edge`) with replicated services, `nftables` load balancing, `caddy`, and `agenix` secrets.

## Contributing & Security

- See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and running tests.
- See [SECURITY.md](SECURITY.md) for reporting security vulnerabilities privately.
- Licensed under [MIT](LICENSE).
