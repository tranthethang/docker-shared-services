# Troubleshooting & Support

> Solutions for common issues, debugging guides, support channels, and security instructions.

______________________________________________________________________

## 🔐 Security Notes

> [!WARNING]
> Default passwords configured in this repository are for development only!

### Before Production

1. Change all default passwords (minimum 32 characters).
1. Use strong, unique passwords for each service.
1. Secure sensitive data with proper secrets management.
1. Review and customize resource limits.
1. Set appropriate firewall rules.

### Generate Strong Passwords

```bash
openssl rand -base64 32
```

### Rotate the shared password

`make setup` generates a `DSS_SHARED_PASSWORD` of at least 15 characters with lowercase, uppercase, digit, and special characters. A new password passed via `password=…` or the `DSS_SHARED_PASSWORD` environment variable must meet the same rules.

Older installs may hold a letters-and-digits password. Setup keeps it and prints a warning, because MySQL, Redis, and other data services store the password in their volumes on first start. Zitadel is the exception: `dss up --service zitadel` refuses a weak `ZITADEL_ADMIN_PASSWORD`, because Zitadel's default policy requires a symbol.

Postgres 18 reapplies `POSTGRES_PASSWORD` each time its container starts, including when the data directory already exists. PgVector does not. Clients such as Zitadel authenticate over the network with scram. `pg_isready` does not check that password, so the healthcheck connects to the container's own IP.

To rotate:

1. For PgVector, MySQL, and the other data services that store a password, change it inside each running service first, or wipe the volume if the data is disposable. Postgres picks up `SHARED_PG_PASSWORD` on the next container start. For PgVector, type the new password twice at the prompt:
   ```bash
   docker exec -it pgvector psql -U postgres -c '\password postgres'
   ```
1. Write the new value to the root `.env` and to the service passwords:
   ```bash
   cli/target/release/dss env passwords --password 'New-Strong.Password1' --force
   ```
1. Recreate the affected services: `cli/target/release/dss up --service <name>`. `dss restart` does not read a changed `.env`.

To rotate only the PostgreSQL password, see [Rotate the PostgreSQL password](../README.md#rotate-the-postgresql-password).

A warning such as `gitea/.env overrides root .env keys: SHARED_PG_PASSWORD` means that an old service file still has a copy. Compose uses the copy. Delete the line to use the root value.

______________________________________________________________________

## 🐛 Troubleshooting

### Services won't start

```bash
cli/target/release/dss logs --service <name>  # Check logs
make validate                                 # Validate configuration
cli/target/release/dss restart --service <name> # Restart a service
cli/target/release/dss logs --service pgvector  # Logs for a specific service
cli/target/release/dss health                 # Check health status of all (or one) services
```

### Port already in use

```bash
lsof -i :5432          # Find process using port
# Set a different port in the root .env, then recreate the port bridge
cli/target/release/dss up --service host-bridge
```

> [!NOTE]
> Postgres 18 (`SHARED_PG_PORT`, default `5432`) is the default shared DB
> backend other services connect to. PgVector (`PGVECTOR_PORT`, default
> `5433`) is a separate, standalone Postgres 18 + vector-extension instance
> used by Hindsight. The two are intentionally kept on different host ports
> so they can run at the same time.

### PostgreSQL 18 upgrade

The shared `postgres` and `pgvector` services run PostgreSQL 18.

- A data volume from PostgreSQL 16 or 17 does not start on PostgreSQL 18. The server prints an error and exits, and Docker restarts the container in a loop. The data files do not change.
- An existing root `.env` needs `POSTGRES16_USER`, `POSTGRES16_PASSWORD`, and `POSTGRES16_PORT` renamed to `SHARED_PG_*`. In each service directory, rename `POSTGRES16_DB` and delete the other `POSTGRES16_*` keys. In `postgres/.env`, also rename the limit keys. `make setup` does not rename keys or copy the old values.

### A service database does not exist

`postgres/bin/init.sh` creates the service databases only when the Postgres volume is empty. On an older volume, a new database such as `bugsink` can be missing. The service then restarts in a loop, and its log shows `database "bugsink" does not exist`. Create the database once:

```bash
docker exec postgres psql -U postgres -c 'CREATE DATABASE bugsink;'
```

The service connects on its next restart.

### Temporal server images

The `temporal` service runs `temporalio/server`, `temporalio/admin-tools`, and `temporalio/ui`. An existing `.env` keeps `latest`, because `make setup` does not change old values. Update these keys by hand:

- In `temporal/.env`, set `TEMPORAL_VERSION=1.33.0` and `TEMPORAL_UI_VERSION=2.61.0`.
- In the root `.env`, remove `TEMPORAL_DB`.
- In `temporal/.env`, remove `DB`, every `TEMPORAL_ARCHIVAL_*` key, and every `TEMPORAL_S3_*` key.
- In `temporal/.env`, add `TEMPORAL_NAMESPACE_RETENTION=24h`. The value needs a unit.

`temporal-schema-setup` creates the `temporal` and `temporal_visibility` databases when they are missing, and updates the schema of existing ones. `temporal-create-namespace` then creates the `default` namespace when it is missing. Both containers exit with code 0 and run again on each `dss up`.

When Temporal does not start, read the schema log first:

```bash
docker logs temporal-schema-setup
docker logs temporal-create-namespace   # when the default namespace is missing
```

### Data store major upgrades

The stack runs `redis:8.12.2-alpine`, `mongo:9.0.9`, `mariadb:11.8.10`, `apache/kafka:4.4.0`, and `adminer:6.3.4`. Back up existing volumes before starting the new images. A volume written by the new version must not go back to the previous image.

- **Redis (`8.12.2-alpine`):** Run `BGSAVE`, stop the container, and copy the `/data` volume contents (`appendonlydir/`, `dump.rdb`, and `redis.runtime.conf`) outside the repo before upgrading. `redis.runtime.conf` holds the password, so keep mode `600`.
- **MongoDB (`9.0.9`):** Upgrade only from MongoDB 8.0 or 8.3 (direct upgrade from 7.0 is unsupported). After starting 9.0 on an existing volume with no active index builds, run `db.adminCommand({ setFeatureCompatibilityVersion: "9.0", confirm: true })` against `admin`.
- **MariaDB (`11.8.10`):** MariaDB 11.8 changes default charset to `utf8mb4` and default Unicode collation to `uca1400_ai_ci`, which can cause `ERROR 1267` when comparing legacy `utf8` tables with new ones. This stack keeps `--character-set-server=utf8mb4 --collation-server=utf8mb4_unicode_ci`. Existing volumes with system-versioned tables take longer to upgrade because timestamps extend to `2106-02-07`.
- **Kafka (`4.4.0`):** `KAFKA_LOG_DIRS` is set to `/var/lib/kafka/data` so data persists in the `kafka_data` volume (without it, Kafka 4.4 defaults to `/tmp/kafka-logs`). The healthcheck calls `/opt/kafka/bin/kafka-topics.sh` because the image sets no `PATH` for it. `kafka-ui` stays on `v0.7.2` and reports version `1.0-UNKNOWN` for Kafka 4.4, while broker, topic, and message views work.
- **Adminer (`6.3.4`):** Version 6 refuses servers that accept any password (such as Postgres `trust` or MariaDB `unix_socket`). The shared databases require password authentication over `data_net`.

### Verdaccio 7 authentication (`_auth` fails)

Verdaccio 7.2.0 accepts only Bearer tokens (`_authToken`) for package requests. An `.npmrc` that uses legacy Basic `_auth` fails:

- Direct package requests return HTTP `401` with `bad username/password, access denied`.
- `npm` prints `E401` and `Unable to authenticate, your authentication token seems to be invalid.`

Remove the `_auth` line and log in again against the registry URL to store an `_authToken`:

```bash
npm login --auth-type=legacy --registry=http://127.0.0.1:4873/
```

See the [Verdaccio 6 to 7 migration guide](https://verdaccio.org/blog/2026/09/27/verdaccio-6-to-7-migration).

### Centrifugo v6 configuration

Centrifugo runs `centrifugo/centrifugo:v6.10.6`. The host-side `.env` keys (`JWT_SIGNING_KEY`, `CENTRIFUGO_API_KEY`, `CENTRIFUGO_ALLOWED_ORIGINS`) stay the same, and `centrifugo/docker-compose.yml` maps them to the v6 container-side environment variables:

- `CENTRIFUGO_CLIENT_TOKEN_HMAC_SECRET_KEY` (from `JWT_SIGNING_KEY`)
- `CENTRIFUGO_CLIENT_TOKEN_USER_ID_CLAIM` (`user_id`)
- `CENTRIFUGO_HTTP_API_KEY` (from `CENTRIFUGO_API_KEY`)
- `CENTRIFUGO_ADMIN_ENABLED` (`false`)
- `CENTRIFUGO_CLIENT_ALLOWED_ORIGINS` (from `CENTRIFUGO_ALLOWED_ORIGINS`)
- `CENTRIFUGO_HEALTH_ENABLED` (`true`)

If you use a custom `centrifugo/config.json`, rewrite it to the v6 nested layout (`client.allowed_origins`, `client.token.user_id_claim`, `admin.enabled`, `health.enabled`) and keep secrets out of the file. See the [Centrifugo v6 migration guide](https://centrifugal.dev/docs/getting-started/migration_v6).

### Zitadel session cookie secret

`zitadel-login` needs `ZITADEL_SESSION_COOKIE_SECRET`. An existing `zitadel/.env` does not have the key, and `dss up --service zitadel` stops until it is set.

```bash
make setup    # adds the key and generates a value
```

Users sign in to the Login UI again after the upgrade.

### Image versions in an existing .env

`make setup` does not change old values, so an existing `.env` keeps the old image version. Update these keys by hand, or delete them to use the default in the Compose file:

| Key                      | File                                |
| ------------------------ | ----------------------------------- |
| `HASURA_VERSION`         | `hasura/.env`                       |
| `LITELLM_IMAGE`          | `litellm/.env`                      |
| `OAUTH2_PROXY_VERSION`   | `oauth2-proxy/.env`                 |
| `VICTORIALOGS_VERSION`   | `otel/.env`                         |
| `ZITADEL_VERSION`        | `zitadel/.env`                      |

Compare each value with `.env.example` in the same directory. Back up the `zitadel` database before you start a newer Zitadel.

### Upgrade an existing Qdrant volume

Qdrant supports an upgrade of one minor version at a time. A volume from v1.18 must start on the latest v1.19 patch, then on the latest v1.20 patch, then on v1.21.0. Change the tag in `qdrant/docker-compose.yml` for each step and run `cli/target/release/dss up --service qdrant`. See the [Qdrant upgrade guide](https://qdrant.tech/documentation/upgrades/).

### Concourse restarts and builds do not run

The log shows `can't initialize iptables table`. The Concourse worker needs privileged mode to change iptables. This repo does not set `privileged: true`, because a privileged container has root access to the Docker host. The worker therefore does not start. `concourse quickstart` runs the web UI and the worker in one container, so the web UI stops with it. The container restarts in a loop, and builds do not run.

### Out of memory

```bash
# Reduce resource limits in .env
PGVECTOR_MEMORY_LIMIT=512M
PGVECTOR_MEMORY_RESERVED=256M
cli/target/release/dss up --service pgvector
```

### Network issues

```bash
docker network inspect traefik_proxy
docker network inspect backend_net
docker network inspect data_net
docker logs [container_id]
docker exec [container1] ping [container2]
```

### Volume permission issues

```bash
docker volume ls | grep dev_      # List volumes
docker volume rm [volume_name]    # Remove volume (data will be lost)
docker volume prune               # Remove unused volumes
```

### oauth2-proxy / OIDC UI login

| Problem                                                    | Solution                                                                                                                                                                           |
| :--------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Redirect loop or callback error                            | Confirm the OIDC client redirect URI is exactly `https://auth.sandbox.localhost/oauth2/callback` and `OAUTH2_PROXY_CLIENT_*` match the client                                      |
| Browser displays a “Found” link instead of opening sign-in | Ensure shared ForwardAuth points to oauth2-proxy `/`, which returns the login redirect as an actual 302; recreate `oauth2-proxy` after changing its labels                         |
| `oauth2-proxy` cannot discover issuer                      | Check `OAUTH2_PROXY_OIDC_ISSUER_URL` is the issuer base URL, not the well-known URL. For a local issuer through host Traefik, set `OAUTH2_PROXY_OIDC_ISSUER_HOST` to its hostname. |
| UI still public after enabling auth                        | Set both `AUTH_ENABLED=true` and `AUTH_MIDDLEWARE=auth-default`, then `cli/target/release/dss up --service <folder>`                                                         |
| API clients fail on chromadb/qdrant Traefik hosts          | Auth is opt-in; use `AUTH_MIDDLEWARE=auth-none` for API-first access through the domain and provide native keys such as `QDRANT_API_KEY`                                           |
| Cookie not shared across UIs                               | Cookie domain must be `.sandbox.localhost` (default); browse via HTTPS Traefik hosts, not raw localhost ports                                                                      |
| Do not put gateway in front of the OIDC issuer             | Keep issuer routers without `AUTH_MIDDLEWARE`                                                                                                                                      |

### Common Issues

| Problem                   | Solution                                                                     |
| :------------------------ | :--------------------------------------------------------------------------- |
| Services stuck "starting" | Wait 30-60 seconds, check logs, restart: `dss restart --service <name>`      |
| Can't connect to database | Verify port mapping, check .env passwords, test: `docker-compose ps`         |
| Out of disk space         | Run `cli/target/release/dss prune`, remove images: `docker image prune -a`   |
| Need to reset everything  | Run `cli/target/release/dss teardown` then `make console`                    |

### Getting Help

```bash
cli/target/release/dss health               # Check service health
docker-compose ps                           # View status
cli/target/release/dss logs --service <name> # View logs

# Test connectivity
docker compose exec pgvector psql -U postgres -c "SELECT version();"
docker compose exec redis redis-cli ping
docker compose exec mysql8 mysqladmin ping -u root -p
```

______________________________________________________________________

## 📞 Support

For issues or questions:

1. Check this troubleshooting guide for common solutions.
1. Review service-specific `.env.example` files.
1. Check Docker logs: `cli/target/release/dss logs --service <name>`
1. Validate configuration: `make validate`
1. Inspect networks: `docker network inspect traefik_proxy`, `docker network inspect backend_net`, and `docker network inspect data_net`

______________________________________________________________________

## 🔗 Quick Links

- [« Back to Main README](../README.md)
- [Services & Access Reference](services.md)
- [Configuration & Networking Guide](configuration.md)
- [Commands & Operations Guide](usage.md)
