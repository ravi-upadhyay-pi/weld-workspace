mod common;

use common::*;

#[test]
fn delete_added_submodule_removes_from_workspace_and_remote() {
  let base = unique_dir("delete-ws");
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
    &ws,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  ));

  let out = run_wsu(
    &ws,
    &fake,
    &["delete", "pkg", "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  assert!(
    !manifest_packages(&ws).contains(&"pkg".to_string()),
    "manifest: {}",
    read_manifest(&ws)
  );
  assert!(!ws.join("pkg").exists());
  let log = fake.log();
  assert!(log.contains("repo create testuser/pkg"), "log: {}", log);
  assert!(
    log.contains("repo delete testuser/pkg --yes"),
    "log: {}",
    log
  );
  assert!(!fake.state().contains(&"testuser/pkg".to_string()));
}

#[test]
fn delete_remote_only_when_not_in_workspace() {
  let base = unique_dir("delete-remote-only");
  let fake = FakeGh::new();
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  ));
  assert!(base.join("pkg").exists());

  let out = run_wsu(
    &base,
    &fake,
    &["delete", "pkg", "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  assert!(base.join("pkg").exists(), "local dir should not be removed");
  assert!(!base.join("pnpm-workspace.yaml").exists());
  let log = fake.log();
  assert!(
    log.contains("repo delete testuser/pkg --yes"),
    "log: {}",
    log
  );
  assert!(!fake.state().contains(&"testuser/pkg".to_string()));
}
