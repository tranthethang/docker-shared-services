//! Env template ownership checks. They run under `cargo test`.

use crate::env::assignments;
use crate::env::ownership::{ROOT_OWNED_KEYS, SELF_CONTAINED_ENV};
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn keys(text: &str) -> Vec<String> {
    assignments(text).into_iter().map(|(key, _)| key).collect()
}

/// Root-owned keys that a service template repeats.
fn repeated_root_keys(service: &str, text: &str) -> Vec<String> {
    if SELF_CONTAINED_ENV.contains(&service) {
        return Vec::new();
    }
    keys(text)
        .into_iter()
        .filter(|key| ROOT_OWNED_KEYS.contains(&key.as_str()))
        .collect()
}

/// Keys that the root template misses, repeats, or does not own.
fn root_template_problems(text: &str) -> Vec<String> {
    let found = keys(text);
    let count = |key: &str| found.iter().filter(|k| *k == key).count();
    let mut problems: Vec<String> = ROOT_OWNED_KEYS
        .iter()
        .filter(|key| count(key) != 1)
        .map(|key| format!("{key}: defined {} times, expected 1", count(key)))
        .collect();
    problems.extend(
        found
            .iter()
            .filter(|key| !ROOT_OWNED_KEYS.contains(&key.as_str()))
            .map(|key| format!("{key}: belongs in a service .env.example")),
    );
    problems
}

#[test]
fn service_templates_do_not_repeat_root_owned_keys() {
    let mut checked = 0;
    for entry in fs::read_dir(repo()).unwrap().flatten() {
        let Ok(text) = fs::read_to_string(entry.path().join(".env.example")) else {
            continue;
        };
        let service = entry.file_name().to_string_lossy().into_owned();
        let repeated = repeated_root_keys(&service, &text);
        assert!(
            repeated.is_empty(),
            "{service}/.env.example repeats root .env keys: {}",
            repeated.join(", ")
        );
        checked += 1;
    }
    assert!(checked > 40, "only {checked} templates found");
}

#[test]
fn root_template_defines_each_owned_key_once_and_no_other() {
    let text = fs::read_to_string(repo().join(".env.example")).unwrap();
    assert_eq!(root_template_problems(&text), Vec::<String>::new());
}

#[test]
fn rules_reject_bad_templates() {
    let bad = "SHARED_PG_PASSWORD=\nGITEA_DB_NAME=gitea\n";
    assert_eq!(repeated_root_keys("gitea", bad), ["SHARED_PG_PASSWORD"]);
    assert!(repeated_root_keys("supabase", bad).is_empty());
    let good: String = ROOT_OWNED_KEYS.iter().map(|k| format!("{k}=\n")).collect();
    assert!(root_template_problems(&good).is_empty());
    assert_eq!(root_template_problems(&format!("{good}TZ=\n")).len(), 1);
    assert_eq!(root_template_problems(&format!("{good}NEW=\n")).len(), 1);
    assert_eq!(root_template_problems("").len(), ROOT_OWNED_KEYS.len());
}
