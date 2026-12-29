# Commands & Operations Guide

> Detailed command references for managing services, performing cleanups, and development pro-tips.

______________________________________________________________________

## 🔧 Usage & Commands

### Makefile (Recommended)

```bash
make help           # Show all commands
make build          # Build cli/target/release/dss (run first)
make setup          # Setup environment files and shared Docker networks
                    # (also merges new keys from .env.example into existing .env,
                    # and warns when a service .env repeats a root .env key)
make console        # management console (TTY)
make package        # Package a selected stack into dist/ (TTY wizard)
make check          # format-check, lint, shell-lint, test, validate
```

### Direct CLI (`cli/target/release/dss`)

For non-interactive or scripted operations after `make build`:

```bash
cli/target/release/dss up --service <name>       # Start one service (and its backends)
cli/target/release/dss down --service <name>     # Stop and remove services
cli/target/release/dss stop --service <name>     # Stop services (keep containers)
cli/target/release/dss restart --service <name>  # Restart services
cli/target/release/dss ps                        # Show service status
cli/target/release/dss health                    # Check service health
cli/target/release/dss logs --service <name>     # View logs
cli/target/release/dss info                      # URLs, ports, opt-in UI auth guidance
cli/target/release/dss teardown                  # Remove containers & volumes
```

### Quality gate

`make check` is the post-change gate. It runs `cargo fmt --check`, clippy, `shellcheck`, `cargo test` (which also checks the Compose files and the 300-line limit), and Compose validation. Compose validation needs env files; CI creates a disposable env before `make check`.

```bash
make check          # format-check, lint, shell-lint, test, validate
make build          # build cli/target/release/dss
```

### Dashboard (`make console` or `dss`)

Keyboard-driven status, health, and logs UI built with ratatui. It runs the same Compose commands as `dss up` / `down` / `stop` / `restart`.

```bash
make console    # interactive terminal required
```

| Key                | Action                                                                     |
| ------------------ | -------------------------------------------------------------------------- |
| `↑`/`↓` or `j`/`k` | Move the selection                                                         |
| `←` / `→`          | Fold / unfold the group                                                    |
| `Enter`            | Fold or unfold a group. On a service, show Details and stop following logs |
| `Esc`              | Leave the full-width view, stop its logs, and return to the list           |
| `l`                | Follow live logs (last 200 lines + new); press again to stop               |
| `u`                | Start the service                                                          |
| `s` / `r`          | Stop / restart the service, without a confirm                              |
| `d`                | Remove the containers of the service and keep its volumes (confirm)        |
| `o`                | Open the web UI in the browser                                             |
| `Space`            | Mark the service to start (`+`) or to remove (`-`); press again to unmark  |
| `a` / `c`          | Mark every visible stopped service to start / clear all marks              |
| `m`                | Review the marked changes, then run them (confirm)                         |
| `p`                | Presets: mark the changes that lead to a named stack                       |
| `/`                | Filter services by name (`Enter`/`Esc` returns to the list)                |
| `Backspace`        | Delete a character in the filter                                           |
| `f`                | Show active services only, or all services                                 |
| `z`                | Zoom Details or Logs to the full width                                     |
| `R`                | Force a status refresh (status also auto-updates)                          |
| `?`                | Help                                                                       |
| `q`                | Quit                                                                       |

The footer lists only the keys that work for the selected row. When the footer is too narrow for all of them, `?` still lists every key.

Marked changes:

- Nothing runs until you press `m` and confirm with `y`. The list shows `+` with "will start" and `-` with "will remove". The header shows the totals.
- `m` starts the services marked `+` and removes the containers of the services marked `-`. It keeps their volumes. Services without a mark stay as they are.
- `a` marks only the rows that you can see, so filter first to mark a few services.
- A preset replaces all marks. It marks its missing services with `+` and every other running service with `-`. It leaves a running backend alone when a service of the preset needs it, such as `postgres` for `litellm`.
- A mark disappears when the change is done. After a failure the mark stays, so you can press `m` again.

Notes:

- Below 100 columns, the console shows only the list. `Enter` opens Details and `l` opens the logs at full width. `Esc` returns to the list.
- When a filter, `f`, or a refresh hides the selected service, the selection moves to the nearest one. `s` and `r` then wait until you press an arrow key, `j`, or `k`.
- When the full-width logs show a service other than the selected one, `u`, `s`, and `r` wait until you press `Esc`.
- Status refreshes automatically on Docker container events (start, stop, health changes); `R` forces a refresh.
- Compose output appears in the Operations panel while an operation runs, and stays there after a failure. After a success, one line shows the result.
- `oauth2-proxy` is a label until `OAUTH2_PROXY_CLIENT_ID` and `OAUTH2_PROXY_CLIENT_SECRET` are set in `oauth2-proxy/.env`. `Space`, `a`, `u`, and `r` leave it unchanged. `s` and `d` still work.
- Logs are streamed **unredacted**, exactly like `dss logs` / `docker logs`, and only when you press `l`. Application logs can contain credentials; treat the screen accordingly.
- Compose output in the Operations panel has values from the root and service `.env` files masked as `***`. Run the matching `cli/target/release/dss` subcommand for the full output.

Without an interactive terminal, the dashboard prints a message and exits. Use `cli/target/release/dss up --service <name>`, `cli/target/release/dss ps`, or `cli/target/release/dss --help` instead. Every Makefile target builds the binary with `cargo` first. Without `cargo`, Make stops with an install hint.

### Opt-in UI auth (oauth2-proxy)

```bash
cli/target/release/dss up --service oauth2-proxy
cli/target/release/dss env summary         # AUTH gateway on/off per candidate UI
cli/target/release/dss env merge-missing   # add keys from .env.example missing in .env
# Enable for one UI: edit <service>/.env → AUTH_ENABLED=true, AUTH_MIDDLEWARE=auth-default
cli/target/release/dss up --service mermaid-live-editor
```

See [configuration.md](configuration.md#opt-in-oidc-ui-authentication) and [oauth2-proxy/README.md](../oauth2-proxy/README.md).

### Docker Compose Direct

```bash
docker compose ps                    # View status
docker compose logs -f               # View logs
docker compose logs -f [service]     # Specific service
docker compose down                  # Stop all
docker compose down -v               # Stop and remove volumes
```

______________________________________________________________________

## 🗑️ Cleanup

### Stop services (keep data)

```bash
cli/target/release/dss down --all
```

### Stop and remove volumes (delete data)

```bash
cli/target/release/dss teardown
```

### Deep cleanup

```bash
cli/target/release/dss teardown
cli/target/release/dss prune
docker system prune -a --volumes
```

______________________________________________________________________

## 🎯 Pro Tips

1. **Use `make console` / `dss`** - Easier than raw `docker compose` commands across 30+ stacks.
1. **Keep backups** of important databases before major changes.
1. **Monitor resources** - Watch with `docker stats`.
1. **Use .env files** - Don't hardcode sensitive values.
1. **Check logs first** - Most issues are revealed in logs.
1. **Use container names** for inter-service communication.
1. **Always use healthchecks** for critical services.

______________________________________________________________________

## 🔗 Quick Links

- [« Back to Main README](../README.md)
- [Services & Access Reference](services.md)
- [Configuration & Networking Guide](configuration.md)
- [Troubleshooting & Support](troubleshooting.md)
