mod common;

use std::fs;

use common::*;

#[test]
fn init_fails_when_dir_exists() {
  let base = unique_dir("init-dir-exists");
  let fake = FakeGh::new();
  fs::create_dir(base.join("ws")).unwrap();
  let out = run_wsu(&base, &fake, &["init", "ws", "--user", "testuser"]);
  assert!(!out.status.success());
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("already exists"), "stderr: {}", stderr);
}

#[test]
fn create_fails_when_local_dir_exists() {
  let base = unique_dir("create-local-exists");
  let fake = FakeGh::new();
  fs::create_dir(base.join("pkg")).unwrap();
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  let out = run_wsu(
    &base,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  );
  assert!(!out.status.success());
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("already exists"), "stderr: {}", stderr);
  assert!(!fake.state().contains(&"testuser/pkg".to_string()));
}

#[test]
fn create_fails_when_remote_already_exists() {
  let base = unique_dir("create-remote-exists");
  let fake = FakeGh::new();
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  ));
  fs::remove_dir_all(base.join("pkg")).unwrap();

  let out = run_wsu(
    &base,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  );
  assert!(!out.status.success(), "create must fail when remote exists");
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("already exists"), "stderr: {}", stderr);
}

#[test]
fn delete_fails_when_remote_does_not_exist() {
  let base = unique_dir("delete-no-remote");
  let fake = FakeGh::new();
  let out = run_wsu(
    &base,
    &fake,
    &["delete", "ghost", "--user", "testuser", "--yes"],
  );
  assert!(
    !out.status.success(),
    "delete must fail for non-existent remote"
  );
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("Could not resolve"), "stderr: {}", stderr);
}

#[test]
fn rename_fails_when_remote_does_not_exist() {
  let base = unique_dir("rename-no-remote");
  let fake = FakeGh::new();
  let out = run_wsu(
    &base,
    &fake,
    &["rename", "ghost", "ghost2", "--user", "testuser", "--yes"],
  );
  assert!(
    !out.status.success(),
    "rename must fail for non-existent remote"
  );
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("Could not resolve"), "stderr: {}", stderr);
}

#[test]
fn delete_in_workspace_when_not_added_is_remote_only() {
  let base = unique_dir("delete-ws-not-added");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["create", "solo", tpl, "--user", "testuser", "--yes"],
  ));

  let out = run_wsu(
    &ws,
    &fake,
    &["delete", "solo", "--user", "testuser", "--yes"],
  );
  assert_success(&out);
  assert!(
    !ws.join("pnpm-workspace.yaml").exists(),
    "workspace must be untouched"
  );
  assert!(
    fs::metadata(ws.join("solo")).is_err(),
    "no local submodule dir expected"
  );
  let log = fake.log();
  assert!(
    log.contains("repo delete testuser/solo --yes"),
    "log: {}",
    log
  );
  assert!(!fake.state().contains(&"testuser/solo".to_string()));
}

#[test]
fn rename_in_workspace_when_not_added_is_remote_only() {
  let base = unique_dir("rename-ws-not-added");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["create", "solo", tpl, "--user", "testuser", "--yes"],
  ));

  let out = run_wsu(
    &ws,
    &fake,
    &["rename", "solo", "solo2", "--user", "testuser", "--yes"],
  );
  assert_success(&out);
  assert!(
    !ws.join("pnpm-workspace.yaml").exists(),
    "workspace must be untouched"
  );
  let log = fake.log();
  assert!(
    log.contains("repo rename -R testuser/solo solo2 --yes"),
    "log: {}",
    log
  );
  assert!(fake.state().contains(&"testuser/solo2".to_string()));
}

#[test]
fn remove_fails_when_package_not_added() {
  let base = unique_dir("remove-not-added");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let out = run_wsu(&ws, &fake, &["remove", "ghost"]);
  assert!(
    !out.status.success(),
    "remove must fail when package not a submodule"
  );
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("Submodule not found"), "stderr: {}", stderr);
}

#[test]
fn add_fails_when_local_dir_exists() {
  let base = unique_dir("add-local-exists");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  fs::create_dir(ws.join("pkg")).unwrap();
  fs::write(ws.join("pkg").join("junk.txt"), "x").unwrap();

  let log_before = fake.log();
  let out = run_wsu(&ws, &fake, &["add", "pkg", "--user", "testuser"]);
  assert!(!out.status.success(), "add must fail when local dir exists");
  assert_eq!(fake.log(), log_before, "add must not call gh");
}

#[test]
fn add_fails_when_remote_does_not_exist() {
  let base = unique_dir("add-no-remote");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let name = format!("no-such-repo-{}", std::process::id());

  let out = run_wsu(&ws, &fake, &["add", &name, "--user", "testuser"]);
  assert!(
    !out.status.success(),
    "add must fail when remote does not exist"
  );
  assert!(!ws.join(&name).exists());
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("Could not resolve"), "stderr: {}", stderr);
}

#[test]
fn add_succeeds_when_remote_exists() {
  let base = unique_dir("add-ok");
  let fake = FakeGh::new();
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["create", "solo", tpl, "--user", "testuser", "--yes"],
  ));
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");

  let out = run_wsu(&ws, &fake, &["add", "solo", "--user", "testuser"]);
  assert_success(&out);

  assert!(manifest_packages(&ws).contains(&"solo".to_string()));
  assert!(git(&ws, &["submodule", "status"]).contains("solo"));
  assert_eq!(
    git(&ws, &["config", "-f", ".gitmodules", "submodule.solo.url"]).trim(),
    "https://github.com/testuser/solo"
  );
  assert!(
    ws.join(".git").join("modules").join("solo").is_dir(),
    "gitdir must be absorbed into .git/modules"
  );
  assert!(
    !ws.join("solo").join(".git").is_dir(),
    "no standalone .git dir inside submodule"
  );
  let log = fake.log();
  assert!(
    log.contains("repo clone testuser/solo solo"),
    "log: {}",
    log
  );
}

#[test]
fn rust_create_updates_cargo_toml() {
  let base = unique_dir("rust-create");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  fs::write(ws.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
  let tpl = write_rust_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "crate-a", tpl, "--user", "testuser", "--yes"],
  ));

  let root_toml = fs::read_to_string(ws.join("Cargo.toml")).unwrap();
  assert!(root_toml.contains("crate-a"), "cargo.toml: {}", root_toml);
  assert!(
    root_toml.contains("https://github.com/testuser/crate-a"),
    "cargo.toml: {}",
    root_toml
  );
  assert!(
    root_toml.contains("path = \"crate-a\""),
    "cargo.toml: {}",
    root_toml
  );
  let crate_toml = fs::read_to_string(ws.join("crate-a").join("Cargo.toml")).unwrap();
  assert!(
    crate_toml.contains("name = \"crate-a\""),
    "crate toml: {}",
    crate_toml
  );
}

#[test]
fn rust_create_creates_root_cargo_toml_when_missing() {
  let base = unique_dir("rust-create-root");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  assert!(
    !ws.join("Cargo.toml").exists(),
    "init must not create root Cargo.toml"
  );
  let tpl = write_rust_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "crate-b", tpl, "--user", "testuser", "--yes"],
  ));

  let root_toml = fs::read_to_string(ws.join("Cargo.toml")).unwrap();
  assert!(root_toml.contains("crate-b"), "cargo.toml: {}", root_toml);
  assert!(
    root_toml.contains("[workspace]"),
    "cargo.toml: {}",
    root_toml
  );
}

#[test]
fn pnpm_workspace_preserves_extra_fields() {
  let base = unique_dir("pnpm-extra-fields");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  fs::write(
    ws.join("pnpm-workspace.yaml"),
    "packages:\n- existing\ncatalog:\n  typescript: ^5.0.0\n",
  )
  .unwrap();
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  ));

  let manifest = read_manifest(&ws);
  assert!(manifest.contains("existing"), "manifest: {}", manifest);
  assert!(manifest.contains("pkg"), "manifest: {}", manifest);
  assert!(manifest.contains("catalog"), "manifest: {}", manifest);
  assert!(manifest.contains("typescript"), "manifest: {}", manifest);
}
