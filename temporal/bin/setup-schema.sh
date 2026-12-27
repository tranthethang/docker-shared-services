#!/bin/sh
# Create the Temporal databases when they are missing and update both schemas.
# Runs in the temporal-schema-setup container. Safe to run again.
# temporal-sql-tool reads SQL_PLUGIN, SQL_HOST, SQL_PORT, SQL_USER, and SQL_PASSWORD.
set -eu

: "${SQL_PLUGIN:?SQL_PLUGIN is required}"
: "${SQL_HOST:?SQL_HOST is required}"
: "${SQL_PORT:?SQL_PORT is required}"
: "${SQL_USER:?SQL_USER is required}"
: "${SQL_PASSWORD:?SQL_PASSWORD is required}"

SCHEMA_ROOT=/etc/temporal/schema/postgresql/v12
MAX_ATTEMPTS=30

attempt=1
until nc -z -w 2 "$SQL_HOST" "$SQL_PORT" 2>/dev/null; do
  if [ "$attempt" -ge "$MAX_ATTEMPTS" ]; then
    echo "error: PostgreSQL is not reachable at ${SQL_HOST}:${SQL_PORT}" >&2
    exit 1
  fi
  attempt=$((attempt + 1))
  sleep 1
done

setup_database() {
  database=$1
  schema=$2
  echo "==> ${database}: create the database when it is missing"
  temporal-sql-tool --database "$database" create-database
  echo "==> ${database}: update the schema"
  temporal-sql-tool --database "$database" setup-schema --version 0.0
  temporal-sql-tool --database "$database" update-schema --schema-dir "${SCHEMA_ROOT}/${schema}/versioned"
}

setup_database temporal temporal
setup_database temporal_visibility visibility
echo "Temporal schemas are up to date."
