#!/usr/bin/env bash
set -euo pipefail

# Base domain of DSS hostnames; matches DOMAIN in the root .env.
DOMAIN="${DOMAIN:-sandbox.localhost}"

GREEN='\033[0;32m'
RED='\033[0;31m'
NC='\033[0m'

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

echo "Testing OTel logs-first stack..."

echo -n "Checking OTel Collector OTLP HTTP (4318)... "
# Endpoint may return 404/405 on GET; connection success is enough.
if curl -s -o /dev/null --connect-timeout 2 http://localhost:4318; then
  echo -e "${GREEN}UP${NC}"
else
  echo -e "${RED}DOWN${NC}"
fi

echo -n "Checking Loki ready (3100)... "
if curl -sf http://localhost:3100/ready >/dev/null; then
  echo -e "${GREEN}UP${NC}"
else
  echo -e "${RED}DOWN${NC}"
fi

echo -n "Checking Grafana health (grafana.${DOMAIN})... "
if curl -skf "https://grafana.${DOMAIN}/api/health" >/dev/null; then
  echo -e "${GREEN}UP${NC}"
else
  echo -e "${RED}DOWN${NC}"
fi

echo "------------------------------------"

TS="$(get_unix_nano)"
echo "Sending test OTLP log to Collector (4318)..."
if ! curl -sS --fail-with-body -X POST "http://localhost:4318/v1/logs" \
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
        \"body\": { \"stringValue\": \"hello from otel test-script\" },
        \"attributes\": [{
          \"key\": \"test.key\",
          \"value\": { \"stringValue\": \"test-value\" }
        }]
      }]
    }]
  }]
}"; then
  echo ""
  echo -e "${RED}Log not accepted by the Collector.${NC}" >&2
  exit 1
fi

echo ""
echo -e "${GREEN}Log sent.${NC} Explore in Grafana: https://grafana.${DOMAIN}"
echo "  LogQL hint: {service_name=\"test-script\"} or {container=~\".+\"}"
echo ""
echo "Trace/metric OTLP is accepted by the collector but dropped (nop) until Tempo/Prometheus are added."
