<p align="left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/public/rocky-logo-white.png" />
    <source media="(prefers-color-scheme: light)" srcset="docs/public/rocky-logo.png" />
    <img src="docs/public/rocky-logo.png" alt="rocky logo" width="72" />
  </picture>
</p>

# rocky

[![Docs](https://img.shields.io/badge/docs-elliot14a.github.io%2Frocky-black)](https://elliot14a.github.io/rocky)
[![CI](https://github.com/elliot14A/rocky/actions/workflows/ci.yml/badge.svg)](https://github.com/elliot14A/rocky/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Opinionated NixOS fleet deployment tool written in Rust. **[Read the documentation →](https://elliot14a.github.io/rocky)**

`rocky` is not a new orchestrator or runtime control plane. It is an opinionated workflow built on proven NixOS tools (**Disko**, **`nixos-anywhere`**, **`agenix`**, **Tailscale**, **`nftables`**, and **`deploy-rs`**), wired together behind a single `fleet.nix` and a Rust CLI/TUI.

Because your generated repo is just standard Nix, there is zero lock-in: you can stop using the `rocky` CLI at any time, or swap out any step in the pipeline (`deploy`, `agenix`, Tailscale, providers) and everything still builds and deploys with plain `nix`.

## How it works

```text
environments/<env>/fleet.nix + services/*.nix
  │
  ▼  Nix build-time evaluation
┌──────────────────────────────────────────────────────────┐
│ • Placement & DNS : co-located -> 127.0.0.1              │
│                     remote     -> Tailscale IP           │
│ • nftables DNAT   : kernel L4 balancing across replicas  │
│ • agenix scoping  : each host gets only its service keys │
└──────────────────────────────────────────────────────────┘
  │
  ▼  rocky up <env>  (or run nix / deploy-rs directly)
┌──────────────────────────────────────────────────────────┐
│ 1. Generate host Ed25519 keys & install (nixos-anywhere) │
│ 2. Record host keys in keys.nix & rekey agenix secrets   │
│ 3. Join Tailscale mesh (firewall blocks non-80/443)      │
│ 4. Push closures via deploy-rs (auto-rollback on fail)   │
└──────────────────────────────────────────────────────────┘
```

You declare what runs where in `environments/<env>/fleet.nix`:

```nix
{
  hosts = {
    "db" = {
      services = [ "postgres" "pgdog" ];
    };
    "app" = {
      services = {
        "postgrest" = { replicas = 3; basePort = 3000; };
        "gotrue"    = { replicas = 2; basePort = 9999; };
      };
    };
    "edge" = {
      services = [ "caddy" ];
    };
  };
}
```

From that single file:
- **`caddy` on `edge`** routes to `app` over Tailscale without hardcoded IPs.
- **`postgrest` (`replicas = 3`)** is load-balanced directly in the Linux kernel via `nftables` DNAT on `app`, with zero Layer 7 proxy hop.
- **`edge` never receives `db` secrets:** `agenix` recipients are derived from which hosts actually run each service.
- **Workloads** can be native NixOS `systemd` units or rootless/sandboxed Podman containers.

## Why this stack

- **Compared to `deploy-rs` or `colmena` alone:** Those deploy NixOS configs you wire manually. `rocky` owns the opinionated glue around them: bare-metal/VPS bootstrap, host key pinning, Tailscale mesh setup, scoped `agenix` rekeying, build-time service discovery, and kernel replica balancing.
- **Compared to Kubernetes or Nomad:** No cluster daemons, no `etcd`/Raft quorum, no CNI overlay. Everything resolves at Nix build time into plain `systemd`, `podman`, WireGuard, and `nftables`.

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

- [examples/supabase](examples/supabase/README.md): 3-node Supabase stack (`db`, `app`, `edge`) with replicated services, `nftables` load balancing, `caddy`, and `agenix` secrets.

## Contributing & Security

- See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and running tests.
- See [SECURITY.md](SECURITY.md) for reporting security vulnerabilities privately.
- Licensed under [MIT](LICENSE).
