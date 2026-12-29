//! Repo-wide Compose security hardening checks. They run under `cargo test`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Stateless, proxy, and probe containers that must drop all Linux capabilities.
const CAP_DROP_REQUIRED: &[(&str, &str)] = &[
    ("dozzle", "socket-proxy"),
    ("garage_ui", "garage-webui"),
    ("garage_ui", "garage-webui-probe"),
    ("oauth2-proxy", "oauth2-proxy"),
    ("oauth2-proxy", "oauth2-proxy-probe"),
    ("otel", "otel-collector-probe"),
    ("portainer", "portainer-probe"),
    ("traefik", "socket-proxy"),
    ("woodpecker", "socket-proxy"),
];

#[derive(Default)]
struct ServiceSecurity {
    has_no_new_privileges: bool,
    has_cap_drop_all: bool,
    has_limits: bool,
    has_logging: bool,
    has_log_max_size: bool,
    has_log_max_file: bool,
    forbidden: Vec<String>,
    images: Vec<String>,
    ports: Vec<String>,
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn compose_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = fs::read_dir(repo())
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let text = fs::read_to_string(e.path().join("docker-compose.yml")).ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), text))
        })
        .collect();
    files.sort();
    files
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn service_name(line: &str) -> Option<&str> {
    let name = line.strip_prefix("  ")?.strip_suffix(':')?;
    (!name.starts_with(' ')
        && !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_.-".contains(c)))
    .then_some(name)
}

fn strip_quotes(s: &str) -> &str {
    s.trim().trim_matches(|c| c == '"' || c == '\'')
}

fn parse_services(text: &str) -> BTreeMap<String, ServiceSecurity> {
    let mut out: BTreeMap<String, ServiceSecurity> = BTreeMap::new();
    let (mut in_services, mut current, mut key) = (false, String::new(), String::new());
    let (mut in_deploy, mut in_resources, mut in_log_options) = (false, false, false);

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let ind = indent(line);
        if ind == 0 {
            in_services = line.starts_with("services:");
            current.clear();
            key.clear();
            continue;
        }
        if !in_services {
            continue;
        }
        if let Some(name) = service_name(line) {
            current = name.to_string();
            out.entry(current.clone()).or_default();
            key.clear();
            in_deploy = false;
            in_resources = false;
            in_log_options = false;
            continue;
        }
        let Some(svc) = out.get_mut(&current) else {
            continue;
        };
        if ind == 4 {
            key = trimmed.split(':').next().unwrap_or("").to_string();
            in_deploy = key == "deploy";
            in_resources = false;
            in_log_options = false;
            if key == "logging" {
                svc.has_logging = true;
            }
            if let Some(v) = line.strip_prefix("    security_opt:") {
                if v.contains("no-new-privileges:true") {
                    svc.has_no_new_privileges = true;
                }
            }
            if let Some(v) = line.strip_prefix("    cap_drop:") {
                if v.contains("ALL") {
                    svc.has_cap_drop_all = true;
                }
            }
            if let Some(v) = line.strip_prefix("    image:") {
                svc.images.push(strip_quotes(v).to_string());
            }
            if let Some(v) = line.strip_prefix("    privileged:") {
                if strip_quotes(v).eq_ignore_ascii_case("true") {
                    svc.forbidden.push(trimmed.to_string());
                }
            }
            if let Some(v) = line.strip_prefix("    pid:") {
                if strip_quotes(v) == "host" {
                    svc.forbidden.push(trimmed.to_string());
                }
            }
            if let Some(v) = line.strip_prefix("    ipc:") {
                if strip_quotes(v) == "host" {
                    svc.forbidden.push(trimmed.to_string());
                }
            }
        } else if ind == 6 {
            if key == "security_opt" && trimmed.contains("no-new-privileges:true") {
                svc.has_no_new_privileges = true;
            } else if key == "cap_drop" && strip_quotes(trimmed.trim_start_matches('-')) == "ALL" {
                svc.has_cap_drop_all = true;
            } else if key == "ports" && trimmed.starts_with('-') {
                svc.ports
                    .push(strip_quotes(trimmed.trim_start_matches('-')).to_string());
            } else if in_deploy {
                in_resources = trimmed == "resources:";
            } else if key == "logging" {
                in_log_options = trimmed == "options:";
            }
        } else if ind == 8 {
            if in_deploy && in_resources && trimmed == "limits:" {
                svc.has_limits = true;
            } else if key == "logging" && in_log_options {
                if trimmed.starts_with("max-size:") {
                    svc.has_log_max_size = true;
                } else if trimmed.starts_with("max-file:") {
                    svc.has_log_max_file = true;
                }
            }
        }
    }
    out
}

#[test]
fn every_service_sets_no_new_privileges() {
    for (dir, text) in compose_files() {
        for (name, svc) in parse_services(&text) {
            assert!(
                svc.has_no_new_privileges,
                "{dir}/{name}: missing security_opt no-new-privileges:true"
            );
        }
    }
}

#[test]
fn stateless_proxies_and_probes_drop_all_capabilities() {
    let files: BTreeMap<String, String> = compose_files().into_iter().collect();
    for (dir, name) in CAP_DROP_REQUIRED {
        let services = parse_services(&files[*dir]);
        let svc = services
            .get(*name)
            .unwrap_or_else(|| panic!("{dir}/{name}: service not found"));
        assert!(svc.has_cap_drop_all, "{dir}/{name}: missing cap_drop ALL");
    }
    for (dir, text) in &files {
        for (name, svc) in parse_services(text) {
            if name == "socket-proxy" || name.ends_with("-probe") {
                assert!(svc.has_cap_drop_all, "{dir}/{name}: missing cap_drop ALL");
            }
        }
    }
}

#[test]
fn every_service_declares_resource_limits_and_logging() {
    for (dir, text) in compose_files() {
        for (name, svc) in parse_services(&text) {
            assert!(
                svc.has_limits,
                "{dir}/{name}: missing deploy.resources.limits"
            );
            assert!(svc.has_logging, "{dir}/{name}: missing logging config");
            assert!(
                svc.has_log_max_size && svc.has_log_max_file,
                "{dir}/{name}: missing logging rotation (max-size/max-file)"
            );
        }
    }
}

#[test]
fn no_service_uses_forbidden_privileges_or_latest_tags() {
    for (dir, text) in compose_files() {
        for (name, svc) in parse_services(&text) {
            assert!(
                svc.forbidden.is_empty(),
                "{dir}/{name}: forbidden setting {:?}",
                svc.forbidden
            );
            for img in &svc.images {
                assert!(
                    !img.ends_with(":latest"),
                    "{dir}/{name}: floating :latest image {img}"
                );
            }
        }
    }
}

#[test]
fn published_host_ports_bind_loopback_only() {
    for (dir, text) in compose_files() {
        for (name, svc) in parse_services(&text) {
            for port in &svc.ports {
                assert!(
                    port.starts_with("127.0.0.1:"),
                    "{dir}/{name}: port must bind 127.0.0.1 only ({port})"
                );
            }
        }
    }
}
