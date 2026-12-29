//! Keys that the root `.env` owns, and lookups that follow the Compose override order.

use super::tables::{lookup, AUTO_SECRETS, VALIDATION_RULES};
use super::{env_path, get_services, read_value, warning};
use std::path::Path;

/// Keys defined once, in the root `.env`. A copy in `<service>/.env` overrides the root value.
pub const ROOT_OWNED_KEYS: &[&str] = &[
    "DOMAIN",
    "SANDBOX_NAME",
    "SANDBOX_SUBNET_BASE",
    "RESTART_POLICY",
    "TZ",
    "DSS_SHARED_PASSWORD",
    "SHARED_PG_HOST",
    "SHARED_PG_USER",
    "SHARED_PG_PASSWORD",
    "SHARED_PG_PORT",
    "PGVECTOR_HOST",
    "PGVECTOR_USER",
    "PGVECTOR_PASSWORD",
    "PGVECTOR_PORT",
    "REDIS_HOST",
    "REDIS_PASSWORD",
    "REDIS_PORT",
    "GARAGE_ADMIN_TOKEN",
    "SUPABASE_DB_PORT",
    "MYSQL_PORT",
    "MARIADB_PORT",
    "MONGO_PORT",
    "MEMCACHED_PORT",
    "RABBITMQ_PORT",
    "KAFKA_PORT",
    "MAILPIT_SMTP_PORT",
];

/// Services with a self-contained `.env`: supabase runs Compose from its own directory, and
/// woodpecker passes the whole file to its containers.
pub const SELF_CONTAINED_ENV: &[&str] = &["supabase", "woodpecker"];

/// The value Compose uses: the service file wins, even with an empty value, then the root file.
pub fn effective_value(root: &Path, service: &str, key: &str) -> Option<String> {
    read_value(&env_path(root, service), key).or_else(|| read_value(&env_path(root, "."), key))
}

/// The file to edit for `key`: the service file when it defines the key or the root does not own it.
pub fn owner_file(root: &Path, service: &str, key: &str) -> String {
    let in_service = read_value(&env_path(root, service), key).is_some();
    if ROOT_OWNED_KEYS.contains(&key) && !in_service {
        ".env".into()
    } else {
        format!("{service}/.env")
    }
}

/// Root-owned keys that `<service>/.env` also defines.
pub fn shadowed_keys(root: &Path, service: &str) -> Vec<&'static str> {
    if service == "." || SELF_CONTAINED_ENV.contains(&service) {
        return Vec::new();
    }
    let env = env_path(root, service);
    ROOT_OWNED_KEYS
        .iter()
        .copied()
        .filter(|key| read_value(&env, key).is_some())
        .collect()
}

/// The services to fill secrets for. Adds the root when a named service needs a secret it owns.
pub fn secret_services(arg: Option<&str>) -> Vec<String> {
    let mut services = get_services(arg);
    let root_secrets = lookup(AUTO_SECRETS, ".").unwrap_or(&[]);
    let needs_root = services.iter().any(|s| {
        let required = lookup(VALIDATION_RULES, s).unwrap_or(&[]);
        root_secrets
            .iter()
            .any(|(key, _, _)| required.contains(key))
    });
    if needs_root && !services.iter().any(|s| s == ".") {
        services.insert(0, ".".into());
    }
    services
}

/// The value for a service copy of a root-owned key: the root value, so that both stay equal.
/// Other keys, and an empty root value, keep `value`.
pub fn copy_value(root: &Path, service: &str, key: &str, value: String) -> String {
    if service == "." || !ROOT_OWNED_KEYS.contains(&key) {
        return value;
    }
    read_value(&env_path(root, "."), key)
        .filter(|v| !v.is_empty())
        .unwrap_or(value)
}

/// Warn about each service file that overrides root-owned keys. Prints key names only.
pub fn warn_shadowed(root: &Path, arg: Option<&str>) {
    for s in get_services(arg) {
        let keys = shadowed_keys(root, &s);
        if !keys.is_empty() {
            warning(&format!(
                "{s}/.env overrides root .env keys: {}. Remove them to use the root values.",
                keys.join(", ")
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tree(name: &str, service_env: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("dss-own-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for s in ["gitea", "supabase"] {
            fs::create_dir_all(root.join(s)).unwrap();
            fs::write(root.join(s).join(".env"), service_env).unwrap();
        }
        fs::write(root.join(".env"), "SHARED_PG_PASSWORD=root-value\n").unwrap();
        root
    }

    #[test]
    fn a_missing_service_key_falls_back_to_the_root() {
        let root = tree("fallback", "GITEA_SSH_PORT=2222\n");
        let get = |k| effective_value(&root, "gitea", k);
        assert_eq!(get("SHARED_PG_PASSWORD").as_deref(), Some("root-value"));
        assert_eq!(get("GITEA_SSH_PORT").as_deref(), Some("2222"));
        assert_eq!(get("NOPE"), None);
        assert_eq!(owner_file(&root, "gitea", "SHARED_PG_PASSWORD"), ".env");
        assert_eq!(owner_file(&root, "gitea", "GITEA_SSH_PORT"), "gitea/.env");
    }

    #[test]
    fn an_empty_service_value_still_overrides_the_root() {
        let root = tree("empty", "SHARED_PG_PASSWORD=\n");
        let key = "SHARED_PG_PASSWORD";
        assert_eq!(effective_value(&root, "gitea", key).as_deref(), Some(""));
        assert_eq!(owner_file(&root, "gitea", key), "gitea/.env");
    }

    #[test]
    fn shadowed_keys_lists_names_and_skips_self_contained_services() {
        let root = tree("shadow", "TZ=UTC\nSHARED_PG_DB=x\nSHARED_PG_PASSWORD=s\n");
        assert_eq!(shadowed_keys(&root, "gitea"), ["TZ", "SHARED_PG_PASSWORD"]);
        assert!(shadowed_keys(&root, "supabase").is_empty());
        assert!(shadowed_keys(&root, ".").is_empty());
    }
}
