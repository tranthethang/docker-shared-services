#!/bin/sh
# Wait for a healthy Temporal cluster and create the namespace when it is missing.
# Runs in the temporal-create-namespace container. Safe to run again.
# The temporal CLI reads TEMPORAL_ADDRESS.
set -eu

: "${TEMPORAL_ADDRESS:?TEMPORAL_ADDRESS is required}"
: "${NAMESPACE:?NAMESPACE is required}"
: "${NAMESPACE_RETENTION:?NAMESPACE_RETENTION is required}"

MAX_ATTEMPTS=30

# Run a command until it succeeds. Print its output when the last attempt fails.
retry() {
  attempt=1
  until output=$("$@" 2>&1); do
    if [ "$attempt" -ge "$MAX_ATTEMPTS" ]; then
      echo "error: failed after ${MAX_ATTEMPTS} attempts: $*" >&2
      echo "$output" >&2
      return 1
    fi
    attempt=$((attempt + 1))
    sleep 2
  done
}

ensure_namespace() {
  temporal operator namespace describe --namespace "$NAMESPACE" >/dev/null 2>&1 ||
    temporal operator namespace create --namespace "$NAMESPACE" --retention "$NAMESPACE_RETENTION"
}

retry temporal operator cluster health
retry ensure_namespace
echo "Namespace ${NAMESPACE} is ready."
