# Docker Shared Services

> Run the databases, queues, auth, CI, and logging your local projects need from one Docker Compose stack.

[![CI](https://github.com/tranthethang/docker-shared-services/actions/workflows/ci.yml/badge.svg)](https://github.com/tranthethang/docker-shared-services/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

![Docker Shared Services: five crew members working on one shared container barge](assets/cover.jpg)

## Overview

Your projects can share one Postgres, one Redis, and one mail catcher instead of each defining its own. This repo holds 49 services, and you start only the ones you need. The `dss` command starts a service's backends first and waits until they are ready.

- **One password.** `make setup` generates a shared password and writes it to every service that takes one.
- **One console.** `make console` shows status, health, and live logs, and starts or stops services.
- **Local HTTPS names.** Web UIs open at `https://<service>.sandbox.localhost` through a companion proxy repo.
- **Separate networks.** Databases sit on their own network, away from the reverse proxy.
- **Exports.** `make package` copies the services you pick into a standalone stack under `dist/`.

This stack is for local development on macOS and Linux. Published ports bind to `127.0.0.1`, so do not expose it to the internet or use it in production. Windows is unsupported, and WSL2 is untested.

## Quick start

### Prerequisites

- Docker Engine 20.10+ with Compose v2+
- Make
- A [Rust toolchain](https://rustup.rs/), because `cargo` builds `dss`

### Installation

```bash
git clone https://github.com/tranthethang/docker-shared-services.git
cd docker-shared-services
make build     # compile cli/target/release/dss
make setup     # create networks, .env files, and passwords
```

Answer `y` when setup asks to create the missing `.env` files. In a script, run `cli/target/release/dss setup --yes` instead.

### Run your first service

Start Postgres and send it a query:

```bash
cli/target/release/dss up --service postgres
docker exec postgres psql -U postgres -tAc 'SELECT 1'
```

The query prints:

```text
1
```

Database containers publish no host ports themselves. To connect from an app on your machine, start `host-bridge` after the database:

```bash
cli/target/release/dss up --service host-bridge
```

Postgres now answers at `localhost:5432`. Log in as `postgres` with the `DSS_SHARED_PASSWORD` value from the root `.env`.

### Open web UIs over HTTPS

1. Clone [docker-shared-services-proxy](https://github.com/tranthethang/docker-shared-services-proxy) and install [mkcert](https://github.com/FiloSottile/mkcert).
1. In that repo, run `make setup && make cert && make up` to start Caddy.
1. Back in this repo, start Traefik and a service with a UI:

```bash
cli/target/release/dss up --service traefik
cli/target/release/dss up --service mailpit
```

Open `https://mailpit.sandbox.localhost`. The [HTTPS guide](docs/configuration.md#-https-edge-caddy) covers certificates and other proxies.

## Usage

### Management console

![Management console](assets/console.svg)

Run `make console` in an interactive terminal. Press `l` to follow a service's logs and `?` to list every key. To change several services at once, mark them with `Space`: `+` starts a stopped service, and `-` removes the containers of a running one. Then press `m` to review and confirm. Volumes are kept, and services without a mark do not change.

Set `DSS_THEME` to `ocean`, `amber`, or `nord` to change the default `gruvbox-light-soft` colors.

### Command line

| Command                                           | What it does                            |
| ------------------------------------------------- | --------------------------------------- |
| `cli/target/release/dss up --service <name>`      | Start a service and its backends        |
| `cli/target/release/dss down --service <name>`    | Remove its containers and keep its data |
| `cli/target/release/dss restart --service <name>` | Restart a service                       |
| `cli/target/release/dss logs --service <name>`    | Follow its logs                         |
| `cli/target/release/dss ps`                       | Show the status of every service        |
| `cli/target/release/dss info`                     | List URLs and ports                     |
| `cli/target/release/dss teardown`                 | **Delete all containers and volumes**   |

The [usage guide](docs/usage.md) has the remaining commands and console keys.

### Available services

`<name>` is the service's folder name.

| Area                | Services                                                                                               |
| ------------------- | ------------------------------------------------------------------------------------------------------ |
| Databases           | Postgres 18, PgVector (Postgres 18), MySQL 8, MariaDB, MongoDB, ChromaDB, Qdrant, PocketBase, Supabase |
| Cache and messaging | Redis, Memcached, RabbitMQ, Kafka, Centrifugo                                                          |
| Storage             | MinIO, Garage                                                                                          |
| Auth and gateway    | Traefik, Zitadel, oauth2-proxy, host-bridge                                                            |
| CI/CD               | Gitea, Act Runner, Jenkins, Concourse, Woodpecker, SonarQube                                           |
| Workflows           | n8n, Node-RED, Temporal, Inngest                                                                       |
| AI and search       | LiteLLM, Hindsight, Crawl4AI                                                                           |
| Developer tools     | Appsmith, Hasura, Mailpit, Verdaccio, Gotenberg, LibreOffice Writer, Mermaid Live Editor               |
| Admin UIs           | Adminer, Redis Insight, ChromaDB Admin, Garage UI, Portainer, Dockge                                   |
| Observability       | OpenTelemetry Collector with VictoriaLogs, Bugsink, Dozzle                                             |

The OpenTelemetry stack stores logs only. It accepts traces and metrics, then drops them.

### Configuration

The root `.env` is the single source for values that several services share: the domain, the Postgres, PgVector, and Redis connection, the Garage admin token, and the published ports. Each service folder has its own `.env` for that service's settings only.

Do not copy a root key into `<service>/.env`. The service value would override the root value. `make setup` warns about such copies.

- [Change passwords, ports, or the domain](docs/configuration.md)
- [Run several stacks on one host](docs/configuration.md#several-stacks-on-one-host)
- [Add a service to the stack](docs/dev/adding-a-service.md)

### Rotate the PostgreSQL password

1. Set the new `SHARED_PG_PASSWORD` in the root `.env`. Use a URL-safe value, for example from `openssl rand -hex 24`.
1. Recreate Postgres. On an existing volume, the container runs `ALTER USER` with the new password when it starts.

   ```bash
   cli/target/release/dss up --service postgres
   ```

1. Recreate each running service that uses Postgres: `bugsink`, `concourse`, `gitea`, `hasura`, `inngest`, `jenkins`, `litellm`, `sonarqube`, `temporal`, `zitadel`.

   ```bash
   cli/target/release/dss up --service <name>
   ```

`dss restart` does not read a changed `.env`. PgVector needs a manual step, see [Rotate the shared password](docs/troubleshooting.md#rotate-the-shared-password).
- [Require a login for selected UIs](docs/configuration.md#opt-in-oidc-ui-authentication), which is off by default
- [Look up URLs and credentials](docs/services.md)

## Project structure

```text
<service>/                  # docker-compose.yml and .env.example for one service
cli/                        # Rust source of dss, plus the service catalog
docs/                       # user guides; docs/dev/ holds contributor rules
docker-compose.shared.yml   # shared networks
Makefile                    # build, setup, console, and checks
```

Traefik reaches web UIs on `traefik_proxy`. Apps and workers use `backend_net`, and data stores use `data_net`. The [network guide](docs/network-segmentation.md) lists which containers join each one.

## Development

```bash
make check     # formatting, clippy, shellcheck, tests, and Compose validation
make hooks     # install the git hooks (needs prek)
```

`make check` needs [shellcheck](https://www.shellcheck.net/), a built `dss`, and the `.env` files from `make setup`. CI runs the same command on pull requests.

Contributor rules:

- [Quality gate](docs/dev/quality-gate.md)
- [Adding a service](docs/dev/adding-a-service.md)
- [Rust layout](docs/dev/rust-layout.md)
- [AGENTS.md](AGENTS.md), the entry point for coding agents

## Troubleshooting

| Problem                                    | Solution                                                                      |
| ------------------------------------------ | ----------------------------------------------------------------------------- |
| `dss not built`                            | Run `make build`                                                              |
| `required variable ... is missing a value` | Run `make setup` to fill the missing `.env` values                            |
| An app cannot reach `localhost:5432`       | Start `postgres`, then `host-bridge`                                          |
| A `sandbox.localhost` URL does not open    | Start Caddy in the proxy repo, then `traefik` and the service                 |
| A service does not start                   | Read `cli/target/release/dss logs --service <name>`, then run `make validate` |

More fixes, including password rotation, are in the [troubleshooting guide](docs/troubleshooting.md).

## Contributing and support

Report bugs and ask questions in [GitHub Issues](https://github.com/tranthethang/docker-shared-services/issues). Pull requests are welcome; run `make check` before you open one.

## License

[MIT](LICENSE), copyright Thế Thắng Trần.
