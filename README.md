# rocky

[![CI](https://github.com/elliot14A/rocky/actions/workflows/ci.yml/badge.svg)](https://github.com/elliot14A/rocky/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Opinionated NixOS fleet deployment tool written in Rust.

`rocky` doesn't invent a new orchestrator or runtime control plane. It ties together proven NixOS primitives — **Disko**, **`nixos-anywhere`**, **`agenix`**, **Tailscale**, **`nftables`**, and **`deploy-rs`** — behind one declarative `fleet.nix` and a Rust CLI/TUI.

## How it works

```text
  environments/<env>/fleet.nix  +  services/*.nix
                        │
          Nix build-time evaluation
   ┌────────────────────┼────────────────────┐
   ▼                    ▼                    ▼
Placement & DNS    nftables DNAT       agenix scoping
co-located: 127.0.0.1  L4 load balancing   each host only gets
remote: Tailscale IP   across replicas     keys for its services
   └────────────────────┼────────────────────┘
                        ▼
                 rocky up <env>
   1. Generate host Ed25519 keys locally & wipe/install via nixos-anywhere + Disko
   2. Record host public keys in keys.nix & rekey agenix secrets
   3. Join private Tailscale mesh (public firewall drops everything except 80/443 on edge)
   4. Push NixOS closures via deploy-rs (auto-rolls back if activation fails)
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
- **`edge` never receives `db` secrets** — `agenix` recipients are derived from which hosts actually run each service.
- **Workloads** can be native NixOS `systemd` units or rootless/sandboxed Podman containers.

## Why this stack

- **Compared to `deploy-rs` or `colmena` alone:** Those deploy NixOS configs you wire manually. `rocky` owns the opinionated glue around them — bare-metal/VPS bootstrap, host key pinning, Tailscale mesh setup, scoped `agenix` rekeying, build-time service discovery, and kernel replica balancing.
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

- [examples/supabase](examples/supabase/README.md) — 3-node Supabase-style stack (`db`, `app`, `edge`) with replicated services, `nftables` load balancing, `caddy`, and `agenix` secrets.

## Contributing & Security

- See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and running tests.
- See [SECURITY.md](SECURITY.md) for reporting security vulnerabilities privately.
- Licensed under [MIT](LICENSE).
