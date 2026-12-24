#!/usr/bin/env bash
set -euo pipefail

# End-to-end check: send one OTLP log to the Collector, then read it back from VictoriaLogs.
cd "$(dirname "$0")"

# Base domain of DSS hostnames; matches DOMAIN in the root .env.
DOMAIN="${DOMAIN:-sandbox.localhost}"
PROBE="${SANDBOX_NAME:+${SANDBOX_NAME}-}otel-collector-probe"

GREEN='\033[0;32m'
RED='\033[0;31m'
NC='\033[0m'

fail() {
  echo -e "${RED}$1${NC}" >&2
  exit 1
}

env_value() {
  sed -n "s/^$1=//p" .env | tail -n 1
}

get_unix_nano() {
  local ns
  ns="$(date +%s%N 2>/dev/null || true)"
  # BSD date without %N support prints a literal N.
  if [[ "$ns" =~ ^[0-9]+$ ]]; then
    echo "$ns"
  else
    python3 -c "import time; print(int(time.time() * 1e9))"
  fi
}

# The probe shares the Collector's network, so this works without Traefik.
# Credentials go through stdin to stay out of the process list.
query_logs() {
  printf 'user = "%s:%s"\n' "$USER_NAME" "$PASSWORD" |
    docker exec -i "$PROBE" curl -sS --fail-with-body -K - \
      http://victorialogs:9428/select/logsql/query --data-urlencode "query=$1"
}

[[ -f .env ]] || fail "otel/.env not found. Run make setup."
USER_NAME="$(env_value VICTORIALOGS_USER)"
USER_NAME="${USER_NAME:-admin}"
PASSWORD="$(env_value VICTORIALOGS_PASSWORD)"

echo -n "Collector and VictoriaLogs health... "
# Right after "up" the Collector needs a few seconds to open its ports.
docker exec "$PROBE" curl -fsS --fail-early --retry 15 --retry-delay 1 --retry-connrefused \
  -o /dev/null -o /dev/null \
  http://127.0.0.1:13133/ http://victorialogs:9428/health 2>/dev/null ||
  fail "DOWN. Try: cli/target/release/dss restart --service otel"
echo -e "${GREEN}UP${NC}"

TS="$(get_unix_nano)"
MESSAGE="otel-smoke-${TS}"
echo -n "Sending a test log to localhost:4318... "
curl -sS --fail-with-body -o /dev/null -X POST "http://localhost:4318/v1/logs" \
  -H "Content-Type: application/json" \
  -d "{
  \"resourceLogs\": [{
    \"resource\": {
      \"attributes\": [{
        \"key\": \"service.name\",
        \"value\": { \"stringValue\": \"test-script\" }
      }]
    },
    \"scopeLogs\": [{
      \"logRecords\": [{
        \"timeUnixNano\": \"${TS}\",
        \"severityNumber\": 9,
        \"severityText\": \"INFO\",
        \"body\": { \"stringValue\": \"${MESSAGE}\" }
      }]
    }]
  }]
}" || fail "Log not accepted by the Collector."
echo -e "${GREEN}ACCEPTED${NC}"

echo -n "Reading it back from VictoriaLogs... "
# The Collector batches for up to 5s before it exports.
for _ in $(seq 1 15); do
  if query_logs "_time:5m \"${MESSAGE}\"" | grep -F "$MESSAGE" >/dev/null; then
    echo -e "${GREEN}FOUND${NC}"
    echo "UI: https://victorialogs.${DOMAIN}/select/vmui/  query: service.name:=\"test-script\""
    exit 0
  fi
  sleep 1
done
fail "NOT FOUND after 15s. Check: docker logs otel-collector"
