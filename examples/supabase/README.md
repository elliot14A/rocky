# Supabase Fleet Example

A 3-node self-hosted Supabase NixOS fleet configured with `rocky`. See the [Supabase Fleet walkthrough](https://elliot14a.github.io/rocky/examples/supabase) in the docs for full details.

## Topology

Declared in [`environments/prod/fleet.nix`](environments/prod/fleet.nix):

| Host | Services |
| ---- | -------- |
| `db` | `postgres`, `pgdog`, `rustic` |
| `app` | `postgrest` (3 replicas), `gotrue` (2 replicas), `storage` (2 replicas) |
| `edge` | `caddy`, `studio`, `meta` |

- `caddy` terminates TLS on `edge` for `prod.rocky.internal` and routes to `app` and `edge` upstreams over Tailscale.
- Replicated services on `app` are load-balanced in the kernel via `nftables`.
- Secrets live in `environments/prod/secrets/` and are scoped per host via `agenix`.

## Usage

1. Copy this directory to your own workspace:

   ```bash
   cp -r examples/supabase my-supabase-fleet
   cd my-supabase-fleet
   ```

2. Update [`environments/prod/fleet.nix`](environments/prod/fleet.nix) (`domain`, `acmeEmail`, `tailscaleLoginServer`, and host `system` if deploying to `aarch64-linux`), [`keys.nix`](keys.nix) (your SSH public key), and `environments/prod/hosts/*/disko.nix` for your target disk device.

3. Set your Tailscale auth key secret and deploy:

   ```bash
   rocky secret edit prod tailscale-authkey
   rocky up prod
   ```

4. Inspect or connect to the running fleet:

   ```bash
   rocky status prod
   rocky ssh prod edge
   rocky log prod app postgrest
   ```
