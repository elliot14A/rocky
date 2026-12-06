# Rocky Agent Instructions

@[Rocky Project Instructions](/home/kiwi/Desktop/Obsidian/rocky/agents.md)

---

## Repository Operational Instructions

### Verification Commands
Before concluding any task or requesting review:
```bash
cargo check && cargo test
```
For Nix fleet evaluation:
```bash
nix flake check
```
All commands must exit with code 0. Never claim a command passed without running it and inspecting the output.

### Codebase Searches with Graphify
- Use `graphify query "<question>"` for architecture lookups and cross-module relationships.
- Use `graphify path "<source>" "<target>"` to trace paths between components.
- Use `graphify explain "<node>"` for component summaries.
- After modifying Rust or Nix code, update the graph with `graphify update .`.
