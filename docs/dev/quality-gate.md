# Quality gate

`make check` is the single quality gate. CI (`.github/workflows/ci.yml`) runs it on every push and pull request, after it builds the binary and creates a disposable Compose env. The git hooks call the same targets except `make validate`.

## `make check`

Runs these targets in order and stops at the first failure:

| Target              | What it runs                                                                           |
| ------------------- | -------------------------------------------------------------------------------------- |
| `make format-check` | `cargo fmt --check`                                                                    |
| `make lint`         | `cargo clippy --all-targets -- -D warnings`                                            |
| `make shell-lint`   | `shellcheck -S warning` on every tracked `*.sh` file (needs `shellcheck`)              |
| `make test`         | `cargo test`: unit tests, Compose repo rules, and the 300-line limit                   |
| `make validate`     | `docker compose config` per service, plus service catalog drift                        |

`make format` rewrites the Rust sources in place. Run it before `make check` when `format-check` fails.

Rules:

- Run `make check` after any change to Compose files, `cli/`, or the Makefile. **Enforced by** CI. Git hooks run `format-check`, `lint`, and `shell-lint` on commit and `test` on push. `make validate` is CI-only (see below).
- Do not lower a limit (line length, clippy level, file size) to make a check pass. **Review only.**

## Limits

- File size: each `*.rs` and `*.sh` file in the repo is at most 300 lines. **Enforced by** `cli/src/size_rules.rs` (`make test`).
- Lint limits are in [rust-layout.md](rust-layout.md).

## Compose rules

`cli/src/repo_rules.rs` reads every `docker-compose.yml` with a line reader and runs under `make test`:

- Every directory with a compose file is in `SERVICES` and the catalog, and catalog `containers` match the compose service names.
- Every service sets `restart`. A service with `restart: "no"` is awaited with `condition: service_completed_successfully`, or it follows a healthy service in the same Compose file. `dss up` waits until that container exits 0.
- `container_name`, and explicit volume and network `name:` values, carry the `SANDBOX_NAME` prefix. Every `traefik.enable=true` service carries the `sandbox.stack` label.
- Data stores sit on `data_net` and not `backend_net`. Only declared clients join `data_net`.

A failure names the compose file and the service. Fix the compose file, or the table at the top of `repo_rules.rs` when a new data store is added.

`cli/src/security_rules.rs` runs alongside `repo_rules.rs` under `make test` and enforces Compose hardening across every service:

- Every container declares `security_opt: ["no-new-privileges:true"]`.
- Scoped stateless, proxy, and probe containers (`socket-proxy`, `*-probe`, `garage-webui`, `oauth2-proxy`) declare `cap_drop: [ALL]`.
- Every container, including `restart: "no"` one-shots, declares `deploy.resources.limits` and `logging` rotation.
- No container sets `privileged: true`, `pid: host`, `ipc: host`, or a `:latest` image tag.
- Every published host port binds `127.0.0.1:` only.

`cli/src/env_rules.rs` checks the env templates under `make test`:

- The root `.env.example` defines each key in `ROOT_OWNED_KEYS` once, and no other key.
- No `<service>/.env.example` repeats a root-owned key. `supabase` and `woodpecker` are exempt, because their `.env` is self-contained.

## CI security scans

`.github/workflows/ci.yml` runs a `security` job in parallel with `validate`:

- `trivy config` scans the repository and fails on `HIGH,CRITICAL` findings. Explicit exceptions live in `.trivyignore.yaml`.
- `hadolint` lints `libreoffice-writer/Dockerfile` using `.hadolint.yaml` (`failure-threshold: error`).
- `cargo audit` checks `cli/Cargo.lock` against the RustSec advisory database.

## Git hooks

`make hooks` installs [prek](https://github.com/j178/prek) hooks from `.pre-commit-config.yaml`:

- pre-commit: `make format-check`, `make lint`, `make shell-lint`
- pre-push: `make test`

Hooks only call make targets and define no rule config of their own. **Enforced by** review of `.pre-commit-config.yaml`. To run every hook without committing, use `prek run --all-files --hook-stage pre-commit` (or `--hook-stage pre-push`).

## Dependencies

- `cli/Cargo.lock` is committed and matches `cli/Cargo.toml`. **Enforced by** `cargo build` in CI.
- Ask before adding a crate. **Review only.**
