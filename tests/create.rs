mod common;

use std::fs;

use common::*;

#[test]
fn create_standalone_does_not_touch_workspace() {
  let base = unique_dir("create-standalone");
  let fake = FakeGh::new();
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  let out = run_wsu(
    &base,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  assert!(base.join("pkg").join("package.json").exists());
  assert!(!base.join("pnpm-workspace.yaml").exists());
  assert!(!base.join(".git").exists());
  let log = fake.log();
  assert!(log.contains("repo create testuser/pkg"), "log: {}", log);
  assert!(fake.state().contains(&"testuser/pkg".to_string()));
}

#[test]
fn create_in_workspace_adds_submodule_and_manifest() {
  let base = unique_dir("create-ws");
  let fake = FakeGh::new();
  let out = run_wsu(&base, &fake, &["init", "ws", "--user", "testuser"]);
  assert_success(&out);
  let ws = base.join("ws");
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  let out = run_wsu(
    &ws,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  assert!(
    manifest_packages(&ws).contains(&"pkg".to_string()),
    "manifest: {}",
    read_manifest(&ws)
  );
  assert!(
    git(&ws, &["submodule", "status"]).contains("pkg"),
    "submodule not registered"
  );
  let pkg_json = fs::read_to_string(ws.join("pkg").join("package.json")).unwrap();
  assert!(
    pkg_json.contains("\"name\": \"pkg\""),
    "pkg json: {}",
    pkg_json
  );
  assert!(
    ws.join(".git").join("modules").join("pkg").is_dir(),
    "gitdir must be absorbed into .git/modules"
  );
  assert!(
    !ws.join("pkg").join(".git").is_dir(),
    "no standalone .git dir inside submodule"
  );
}
