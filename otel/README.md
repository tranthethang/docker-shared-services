# OTel — Central app logs

One place for application logs on a development machine. Apps (Spring Boot, Next.js, FastAPI, …) send logs over OTLP to the **OpenTelemetry Collector**, which stores them in **VictoriaLogs**. VictoriaLogs has its own search UI.

```
Apps (OTLP) ──► otel-collector ──► logs ───────────► VictoriaLogs (store + UI)
                             └──► traces/metrics ──► nop (dropped)
```

| Component              | Role                                    | Memory limit |
| ---------------------- | --------------------------------------- | ------------ |
| `otel-collector`       | OTLP ingest (`4317` gRPC / `4318` HTTP) | 128M         |
| `victorialogs`         | Log store and web UI                    | 256M         |
| `otel-collector-probe` | Health check for both containers above  | 32M          |

The limits add up to 416M. They are ceilings, not reservations.

Container stdout is **not** collected. Use [Dozzle](../dozzle/) or `docker logs` for infrastructure containers (Postgres, Traefik, …) and for apps that crash before OpenTelemetry starts. Keep writing app logs to stdout as well.

## Quick start

From the repository root, after `make setup` and with Traefik and the Caddy proxy running:

```bash
cli/target/release/dss up --service otel
cli/target/release/dss health --service otel
./otel/test-otel.sh      # sends a log and reads it back
```

| What       | Address                                              | Login                           |
| ---------- | ---------------------------------------------------- | ------------------------------- |
| Web UI     | https://victorialogs.sandbox.localhost/select/vmui/  | `admin` / `DSS_SHARED_PASSWORD` |
| OTLP, host | `http://localhost:4318` (HTTP), `localhost:4317` (gRPC) | -                            |
| OTLP, containers on `backend_net` | `http://otel-collector:4318`, `otel-collector:4317` | -        |

VictoriaLogs publishes no host port. The login also protects its API.

## Configure an application

Set these variables for every app. Use `http://localhost:4318` when the app runs outside Docker.

```bash
OTEL_SERVICE_NAME=my-app
OTEL_EXPORTER_OTLP_ENDPOINT=http://otel-collector:4318
OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf
OTEL_LOGS_EXPORTER=otlp
OTEL_TRACES_EXPORTER=none    # not stored by this stack
OTEL_METRICS_EXPORTER=none   # not stored by this stack
```

### Spring Boot

Run the app with the [OpenTelemetry Java agent](https://opentelemetry.io/docs/zero-code/java/agent/). It exports Logback and Log4j2 logs without code changes.

```bash
java -javaagent:opentelemetry-javaagent.jar -jar app.jar
```

### FastAPI

```bash
pip install opentelemetry-distro opentelemetry-exporter-otlp opentelemetry-instrumentation-logging
opentelemetry-instrument uvicorn main:app
```

- Only the `logging` module is exported, not `print()`. Set the level, for example `logging.basicConfig(level=logging.INFO)`, or INFO logs are discarded.
- OpenTelemetry Python before 1.40 also needs `OTEL_PYTHON_LOGGING_AUTO_INSTRUMENTATION_ENABLED=true`.
- The SDK drops logs when its queue is full, for example thousands of lines in one request.

### Next.js

`console.log` is not exported. Use a logger such as Pino. Browser logs are not covered.

```bash
npm install pino @opentelemetry/sdk-node @opentelemetry/instrumentation-pino
```

```js
// instrumentation.js
export async function register() {
  if (process.env.NEXT_RUNTIME === "nodejs") {
    const { NodeSDK } = await import("@opentelemetry/sdk-node");
    const { PinoInstrumentation } = await import("@opentelemetry/instrumentation-pino");
    new NodeSDK({ instrumentations: [new PinoInstrumentation()] }).start();
  }
}
```

```js
// next.config.mjs
export default {
  serverExternalPackages: ["pino", "@opentelemetry/sdk-node", "@opentelemetry/instrumentation-pino"],
};
```

## Search logs

The UI uses [LogsQL](https://docs.victoriametrics.com/victorialogs/logsql/):

```
service.name:="my-app"
service.name:="my-app" severity_text:i(error)
_time:1h "connection refused"
_time:1d | stats by (service.name) count()
```

Each `service.name` is one log stream (`VL-Stream-Fields` in `otel-config.yaml`). Other attributes are regular searchable fields.

## Configuration

| File / variable                   | Purpose                                                        |
| --------------------------------- | -------------------------------------------------------------- |
| `otel-config.yaml`                | Collector receivers, processors, exporters                     |
| `VICTORIALOGS_RETENTION`          | Maximum log age (default `7d`)                                 |
| `VICTORIALOGS_MAX_DISK`           | Maximum disk use (default `2GiB`); oldest days are dropped first |
| `VICTORIALOGS_USER` / `_PASSWORD` | Login for the UI and API, also used by the Collector           |
| `VICTORIALOGS_HOSTNAME`           | UI host (default `victorialogs.${DOMAIN}`)                     |
| `*_LIMIT`                         | CPU and memory limits; the Collector's `memory_limiter` follows its limit |

Run `cli/target/release/dss restart --service otel` after you edit `otel-config.yaml`, and `cli/target/release/dss up --service otel` after you edit `.env`. Do not run `docker restart otel-collector` alone: the probe shares its network and turns unhealthy until it restarts too.

## Troubleshooting

| Symptom                    | What to check                                                                                     |
| -------------------------- | ------------------------------------------------------------------------------------------------- |
| No logs from an app        | Run `./otel/test-otel.sh`. If it passes, check the app's `OTEL_*` variables and its network.        |
| App cannot reach Collector | Containers need `backend_net` and `otel-collector`; host processes use `localhost`.                 |
| `401` in Collector logs    | `VICTORIALOGS_PASSWORD` changed. Run `cli/target/release/dss up --service otel` to recreate both containers.            |
| UI does not open           | Check that Traefik and Caddy are running.                                                          |
| Port already allocated     | Change `OTEL_COLLECTOR_PORT_*` in `otel/.env` or the root `.env`.                                   |

## Upgrading from the Loki stack

Grafana, Loki, and Alloy were removed. Old logs and dashboards are not migrated. An existing `.env` keeps its old values, so set `OTEL_COLLECTOR_MEM_LIMIT=128M` by hand, then run `make setup` to add the new variables. If containers from the old stack still exist, remove them with `docker rm -f grafana loki alloy alloy-socket-proxy`. The old volumes `otel_grafana_data`, `otel_loki_data`, and `otel_alloy_data` can be deleted when you no longer need them.
