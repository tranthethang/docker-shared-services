# Services & Access Reference

> Detailed catalog of available containerized services, their access points, default credentials, and statistical overview.

Browser URLs use **`https://`** through **Caddy** ([docker-shared-services-proxy](https://github.com/tranthethang/docker-shared-services-proxy)) into Traefik on `traefik_proxy`. Start Caddy and Traefik before opening a link below.

______________________________________________________________________

## 📦 Available Services

### Databases

- **Postgres** (PostgreSQL 18) - Default relational database; shared backend for Gitea, Jenkins, Concourse, SonarQube, Zitadel, Inngest, Temporal, Bugsink, Hasura, LiteLLM
- **PgVector** (PostgreSQL 18) - Standalone relational database with vector support; shared backend for Hindsight
- **MySQL 8** - Relational database with UTF-8 support
- **MongoDB** - NoSQL document database
- **Adminer** - Universal database administration interface

### Caching & Messaging

- **Redis** - In-memory data structure store with authentication
- **RabbitMQ** - Message broker with management UI
- **Memcached** - Distributed memory caching

### Storage & File Services

- **MinIO** - S3-compatible object storage
- **Mailpit** - Email testing service

### CI/CD & DevOps

- **Gitea** - Git service with version control
- **Jenkins** - Pipeline automation and CI/CD
- **Concourse** - Container-native CI system. It does not run in this repo: the worker needs privileged mode, and without it the container restarts in a loop, so builds do not run
- **Act Runner** - GitHub Actions runner for Gitea
- **SonarQube** - Code quality analysis

### Background Jobs & Workflows

- **Inngest** - Event-driven background jobs and workflow engine
- **Node-RED** - Flow-based programming tool for event-driven applications
- **Temporal** - Developer-first open-source orchestrator. The stack creates the `default` namespace, which keeps closed workflows for the time in `TEMPORAL_NAMESPACE_RETENTION` (`24h` by default). The value applies only when the namespace is created.

### GraphQL APIs

- **Hasura** - Instant GraphQL API on shared Postgres 18 (`hasura` database)

### Agent Memory

- **Hindsight** - MCP agent memory (API + control-plane UI); Traefik-only at `hindsight.sandbox.localhost` / `hindsight-ui.sandbox.localhost`; uses shared PgVector

### Web Crawling & Scraping

- **Crawl4AI** - LLM-friendly web crawler and scraping service

### Developer Tools

- **Verdaccio** - Private npm registry at `https://verdaccio.sandbox.localhost`; host package managers use `http://127.0.0.1:4873/`, and containers on `backend_net` use `http://verdaccio:4873/`. Package clients need a Bearer `_authToken` from `npm login --auth-type=legacy --registry=http://127.0.0.1:4873/` as `admin` with the shared password (legacy `_auth` fails on Verdaccio 7). Set comma-separated `VERDACCIO_GITHUB_SCOPES`, `VERDACCIO_GITLAB_SCOPES`, and `VERDACCIO_INTERNAL_SCOPES` to route package scopes to those uplinks.
- **LibreOffice Writer** - Headless UNO document runtime (no app code) for document automation: `127.0.0.1:2002` on the host, `libreoffice-writer:2002` on `backend_net`. Ships Vietnamese fonts, UI language, and spell-check. See [libreoffice-writer/README.md](../libreoffice-writer/README.md).

### LLM proxy

- **LiteLLM** - OpenAI-compatible proxy and admin UI at `https://litellm.sandbox.localhost` (`/ui`, `/v1`). Uses shared Postgres 18 database `litellm`. `config.yaml` registers no models. Add models and virtual keys in the Admin UI; they stay in Postgres. On an existing Postgres volume, create the database once (in a stack with `SANDBOX_NAME` set, use `docker exec <SANDBOX_NAME>-postgres`): `docker exec postgres psql -U postgres -c "CREATE DATABASE litellm;"`

### Observability & Management

- **OTel Collector** - Default OTLP endpoint for apps (`4317` gRPC / `4318` HTTP); logs → VictoriaLogs
- **VictoriaLogs** - Log store with a built-in search UI
- **Traefik** - Reverse proxy and load balancer
- **host-bridge** - HAProxy TCP bridge for default `localhost` dev aliases (`cli/target/release/dss up --service host-bridge`); see [host-bridge/USAGE.md](../host-bridge/USAGE.md)
- **Zitadel** - Central Identity Provider / OIDC & OAuth2 Server
- **oauth2-proxy** - Opt-in Traefik authentication gateway (`auth.sandbox.localhost`) for any OIDC issuer
- **Redis Insight** - Redis management UI
- **Dozzle** - Live container log tail (complement to VictoriaLogs history search)

______________________________________________________________________

## 🌐 Service Access

Mac **TCP** aliases for the default profile (Postgres, Redis, Mailpit SMTP, and the other eleven rules) require **`cli/target/release/dss up --service host-bridge`** (or starting `host-bridge` in `make console`) after those backends are running. Caddy owns **80/443**; host-bridge owns those TCP ports on `127.0.0.1`. Full alias table: [host-bridge/USAGE.md](../host-bridge/USAGE.md).

| Service            | Access Point                                                                                       | Credentials after `make setup`                                                                      |
| :----------------- | :------------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------- |
| Postgres 18        | `localhost:5432`                                                                                   | `postgres` / `DSS_SHARED_PASSWORD`                                                                  |
| PgVector           | `localhost:5433` (shared backend for Hindsight)                                                    | `postgres` / `DSS_SHARED_PASSWORD`                                                                  |
| MySQL 8            | `localhost:3306`                                                                                   | `uid` / `DSS_SHARED_PASSWORD`                                                                       |
| MongoDB            | `localhost:27017`                                                                                  | `root` / `DSS_SHARED_PASSWORD`                                                                      |
| Redis              | `localhost:6379`                                                                                   | - / `DSS_SHARED_PASSWORD`                                                                           |
| RabbitMQ           | `localhost:5672`                                                                                   | `admin` / `DSS_SHARED_PASSWORD`                                                                     |
| RabbitMQ UI        | `https://rabbitmq.sandbox.localhost`                                                               | `admin` / `DSS_SHARED_PASSWORD`                                                                     |
| Adminer            | `https://adminer.sandbox.localhost`                                                                | -                                                                                                   |
| ChromaDB Admin     | `https://chromadb-admin.sandbox.localhost`                                                         | -                                                                                                   |
| Garage Web UI      | `https://garage-ui.sandbox.localhost`                                                              | `admin` / `DSS_SHARED_PASSWORD`; copy `GARAGE_ADMIN_TOKEN` from `garage/.env` into `garage_ui/.env` |
| Gitea              | `https://gitea.sandbox.localhost`                                                                  | -                                                                                                   |
| Crawl4AI           | `https://crawl4ai.sandbox.localhost`                                                               | Bearer token from `crawl4ai/.env`                                                                   |
| Hindsight API      | `https://hindsight.sandbox.localhost` (Traefik only; MCP `/mcp/<bank>/`)                           | Set `HINDSIGHT_API_LLM_API_KEY` in `hindsight/.env`                                                 |
| Hindsight UI       | `https://hindsight-ui.sandbox.localhost` (Traefik only)                                            | -                                                                                                   |
| Hasura             | `https://hasura.sandbox.localhost`                                                                 | Admin secret: `DSS_SHARED_PASSWORD`                                                                 |
| LiteLLM            | `https://litellm.sandbox.localhost` (`/ui`, `/v1`)                                                 | UI user `admin` / `LITELLM_MASTER_KEY`. Add models and virtual keys in the UI. |
| Inngest            | `https://inngest.sandbox.localhost`                                                                | -                                                                                                   |
| Node-RED           | `https://node-red.sandbox.localhost`                                                               | -                                                                                                   |
| SonarQube          | `https://sonarqube.sandbox.localhost`                                                              | `admin` / `admin`                                                                                   |
| Jenkins            | `https://jenkins.sandbox.localhost`                                                                | -                                                                                                   |
| MinIO              | `https://minio.sandbox.localhost`                                                                  | `admin` / `DSS_SHARED_PASSWORD`                                                                     |
| MinIO Console      | `https://minio.sandbox.localhost`                                                                  | `admin` / `DSS_SHARED_PASSWORD`                                                                     |
| Mailpit            | `https://mailpit.sandbox.localhost`                                                                | -                                                                                                   |
| Concourse          | `https://concourse.sandbox.localhost`                                                              | `admin` / `DSS_SHARED_PASSWORD`                                                                     |
| Redis Insight      | `https://redisinsight.sandbox.localhost`                                                           | -                                                                                                   |
| VictoriaLogs       | `https://victorialogs.sandbox.localhost/select/vmui/`                                              | `admin` / `DSS_SHARED_PASSWORD`                                                                     |
| OTel Collector     | `localhost:4317` (gRPC), `localhost:4318` (HTTP)                                                   | Set `OTEL_EXPORTER_OTLP_ENDPOINT=http://otel-collector:4318`                                        |
| LibreOffice Writer | `127.0.0.1:2002` (UNO socket); containers: `libreoffice-writer:2002`                               | -                                                                                                   |
| Temporal UI        | `https://temporal.sandbox.localhost`                                                               | Opt-in OIDC authentication via `AUTH_*` (off by default)                                            |
| Traefik            | `https://traefik.sandbox.localhost/dashboard/`                                                     | `admin` / `DSS_SHARED_PASSWORD`                                                                     |
| oauth2-proxy       | `https://auth.sandbox.localhost` (Traefik only)                                                    | OIDC issuer URL and client id/secret in `oauth2-proxy/.env`                                         |
| Zitadel            | `https://zitadel.sandbox.localhost`                                                                | `zitadel-admin@zitadel.zitadel.sandbox.localhost` / `DSS_SHARED_PASSWORD`                           |
| Verdaccio          | `https://verdaccio.sandbox.localhost`; npm: `127.0.0.1:4873`; containers: `http://verdaccio:4873/` | `admin` / `DSS_SHARED_PASSWORD`                                                                     |

______________________________________________________________________

## 📊 Service Statistics

- **Total Services**: 49
- **AI & Search**: 3 (Crawl4AI, Hindsight, LiteLLM)
- **Admin UI**: 6 (Adminer, ChromaDB Admin, Dockge, Garage UI, Portainer, Redis Insight)
- **Auth & Gateway**: 4 (host-bridge, oauth2-proxy, Traefik, Zitadel)
- **CI/CD**: 6 (Act Runner, Concourse, Gitea, Jenkins, SonarQube, Woodpecker)
- **Cache & Queue**: 5 (Centrifugo, Kafka, Memcached, RabbitMQ, Redis)
- **Database**: 9 (ChromaDB, MariaDB, MongoDB, MySQL 8, PgVector, PocketBase, Postgres 18, Qdrant, Supabase)
- **Dev Tools**: 7 (Appsmith, Gotenberg, Hasura, LibreOffice Writer, Mailpit, Mermaid Live Editor, Verdaccio)
- **Observability**: 3 (Bugsink, Dozzle, OTel Collector with VictoriaLogs)
- **Storage**: 2 (Garage, MinIO)
- **Workflow & Automation**: 4 (Inngest, n8n, Node-RED, Temporal)

______________________________________________________________________

## 🔗 Quick Links

- [« Back to Main README](../README.md)
- [Configuration & Networking Guide](configuration.md)
- [Commands & Operations Guide](usage.md)
- [Troubleshooting & Support](troubleshooting.md)
