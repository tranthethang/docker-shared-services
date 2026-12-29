use super::*;

fn tree(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("dss-shared-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn legacy_password_is_rejected() {
    let root = tree("legacy");
    let result = fill_shared_password(&root, Some("Password102!"), false, true);
    assert!(result.is_err(), "the legacy password must never be applied");
}

#[test]
fn root_env_legacy_password_is_replaced_by_a_generated_one() {
    let root = tree("rootlegacy");
    write(&root, ".env", "DSS_SHARED_PASSWORD=Password102!\n");
    let p = resolve_password(&root, None, None).unwrap();
    assert_ne!(p, "Password102!");
    assert_eq!(p.len(), PASSWORD_MIN_LENGTH);
}

#[test]
fn weak_explicit_password_is_refused() {
    let root = tree("weak");
    assert!(resolve_password(&root, Some("weak"), None).is_err());
    assert!(resolve_password(&root, None, Some("alsoweak")).is_err());
}

#[test]
fn resolve_order_is_explicit_env_root() {
    let root = tree("order");
    write(&root, ".env", "DSS_SHARED_PASSWORD=Root-Env-Password-1\n");
    assert_eq!(
        resolve_password(&root, Some("Strong-Password-123"), Some("x")).unwrap(),
        "Strong-Password-123"
    );
    assert_eq!(
        resolve_password(&root, None, Some("From-Env-Password-1")).unwrap(),
        "From-Env-Password-1"
    );
    assert_eq!(
        resolve_password(&root, None, None).unwrap(),
        "Root-Env-Password-1"
    );
}

#[test]
fn shared_password_overwrites_placeholders_only() {
    let root = tree("apply");
    write(
        &root,
        ".env",
        "DSS_SHARED_PASSWORD=\nREDIS_PASSWORD=custom\nSHARED_PG_PASSWORD=Password102!\n",
    );
    write(
        &root,
        "zitadel/.env",
        "ZITADEL_ADMIN_PASSWORD=\nZITADEL_CACHES_CONNECTORS_REDIS_URL=x\n",
    );
    let pw = fill_shared_password(&root, Some("Strong-Password-123"), false, false).unwrap();
    let root_env = root.join(".env");
    assert_eq!(read_value(&root_env, "DSS_SHARED_PASSWORD").unwrap(), pw);
    assert_eq!(read_value(&root_env, "SHARED_PG_PASSWORD").unwrap(), pw);
    assert_eq!(read_value(&root_env, "REDIS_PASSWORD").unwrap(), "custom");
    let z = root.join("zitadel/.env");
    assert_eq!(read_value(&z, "ZITADEL_ADMIN_PASSWORD").unwrap(), pw);
    assert_eq!(
        read_value(&z, "ZITADEL_CACHES_CONNECTORS_REDIS_URL").unwrap(),
        "x"
    );
}

#[test]
fn force_rewrites_custom_values_and_dry_run_writes_nothing() {
    let root = tree("force");
    write(&root, ".env", "REDIS_PASSWORD=custom\n");
    fill_shared_password(&root, Some("Strong-Password-123"), false, true).unwrap();
    assert_eq!(
        read_value(&root.join(".env"), "REDIS_PASSWORD").unwrap(),
        "custom"
    );
    fill_shared_password(&root, Some("Strong-Password-123"), true, false).unwrap();
    assert_eq!(
        read_value(&root.join(".env"), "REDIS_PASSWORD").unwrap(),
        "Strong-Password-123"
    );
}

#[test]
fn fill_secrets_generates_each_kind_and_keeps_set_values() {
    let root = tree("fill");
    write(
        &root,
        "garage/.env",
        "GARAGE_RPC_SECRET=\nGARAGE_ADMIN_TOKEN=keep\n",
    );
    write(
        &root,
        "zitadel/.env",
        "ZITADEL_MASTERKEY=\nZITADEL_SESSION_COOKIE_SECRET=\n",
    );
    write(
        &root,
        "supabase/.env",
        "JWT_SECRET=\nANON_KEY=\nSERVICE_ROLE_KEY=\n",
    );
    write(&root, "bugsink/.env", "BUGSINK_SECRET_KEY=\n");
    write(
        &root,
        "litellm/.env",
        "LITELLM_SALT_KEY=\nLITELLM_MASTER_KEY=already-set\n",
    );
    let filled = fill_secrets(&root, Some("all")).unwrap();
    assert!(filled >= 2);
    let get = |s: &str, k: &str| read_value(&root.join(s).join(".env"), k).unwrap();
    assert_eq!(get("garage", "GARAGE_RPC_SECRET").len(), 64);
    assert_eq!(get("garage", "GARAGE_ADMIN_TOKEN"), "keep");
    assert_eq!(get("zitadel", "ZITADEL_MASTERKEY").len(), 32);
    assert_eq!(get("zitadel", "ZITADEL_SESSION_COOKIE_SECRET").len(), 64);
    assert_eq!(get("supabase", "ANON_KEY").split('.').count(), 3);
    assert!(!get("bugsink", "BUGSINK_SECRET_KEY").is_empty());
    assert_eq!(get("litellm", "LITELLM_SALT_KEY").len(), 64);
    assert!(get("litellm", "LITELLM_SALT_KEY")
        .chars()
        .all(|c| c.is_ascii_hexdigit()));
    assert_eq!(get("litellm", "LITELLM_MASTER_KEY"), "already-set");
}

#[test]
fn dashboard_auth_needs_shared_password_and_escapes_lone_dollars() {
    let root = tree("dash");
    write(&root, ".env", "DSS_SHARED_PASSWORD=Password102!\n");
    write(&root, "traefik/.env", "TRAEFIK_DASHBOARD_AUTH=\n");
    assert!(fill_secrets(&root, Some("traefik")).is_err());
    write(&root, ".env", "DSS_SHARED_PASSWORD=Strong-Password-123\n");
    fill_secrets(&root, Some("traefik")).unwrap();
    assert!(
        read_value(&root.join("traefik/.env"), "TRAEFIK_DASHBOARD_AUTH")
            .unwrap()
            .starts_with("admin:$$2y$$")
    );
    assert_eq!(escape_dollars("a$b$$c"), "a$$b$$c");
}

#[test]
fn garage_token_of_an_old_install_becomes_the_root_value() {
    let root = tree("adopt");
    write(&root, ".env", "GARAGE_ADMIN_TOKEN=\n");
    write(&root, "garage/.env", "GARAGE_ADMIN_TOKEN=tok\n");
    write(&root, "garage_ui/.env", "GARAGE_ADMIN_TOKEN=\n");
    fill_secrets(&root, Some(".")).unwrap();
    for file in [".env", "garage/.env", "garage_ui/.env"] {
        assert_eq!(
            read_value(&root.join(file), "GARAGE_ADMIN_TOKEN").unwrap(),
            "tok",
            "{file}"
        );
    }
}

#[test]
fn root_owned_password_updates_old_copies_and_adds_none() {
    let root = tree("copies");
    write(&root, ".env", "SHARED_PG_PASSWORD=old\n");
    write(&root, "gitea/.env", "SHARED_PG_PASSWORD=old\n");
    write(&root, "jenkins/.env", "JENKINS_DB_NAME=jenkins\n");
    write(
        &root,
        "zitadel/.env",
        "ZITADEL_CACHES_CONNECTORS_REDIS_URL=\n",
    );
    let pw = "Strong-Password-123";
    fill_shared_password(&root, Some(pw), true, false).unwrap();
    let get = |f: &str, k: &str| read_value(&root.join(f), k);
    assert_eq!(get(".env", "SHARED_PG_PASSWORD").as_deref(), Some(pw));
    assert_eq!(get("gitea/.env", "SHARED_PG_PASSWORD").as_deref(), Some(pw));
    assert_eq!(get("jenkins/.env", "SHARED_PG_PASSWORD"), None);
    let url = "ZITADEL_CACHES_CONNECTORS_REDIS_URL";
    assert_eq!(get("zitadel/.env", url).as_deref(), Some(""));
}

#[test]
fn an_empty_copy_gets_the_custom_root_password() {
    let root = tree("custom");
    write(&root, ".env", "SHARED_PG_PASSWORD=custom-root\n");
    write(&root, "gitea/.env", "SHARED_PG_PASSWORD=\n");
    fill_shared_password(&root, Some("Strong-Password-123"), false, false).unwrap();
    for file in [".env", "gitea/.env"] {
        let value = read_value(&root.join(file), "SHARED_PG_PASSWORD");
        assert_eq!(value.as_deref(), Some("custom-root"), "{file}");
    }
}

#[test]
fn filling_only_garage_also_generates_the_root_token() {
    let root = tree("garage-only");
    write(&root, ".env", "GARAGE_ADMIN_TOKEN=\n");
    write(&root, "garage/.env", "GARAGE_RPC_SECRET=\n");
    assert_eq!(fill_secrets(&root, Some("garage")).unwrap(), 2);
    let token = read_value(&root.join(".env"), "GARAGE_ADMIN_TOKEN");
    assert!(token.is_some_and(|v| !v.is_empty()));
}
