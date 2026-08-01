mod common;

use common::*;

fn setup_workspace_with_package(base: &std::path::Path, fake: &FakeGh) -> std::path::PathBuf {
  assert_success(&run_wsu(base, fake, &["init", "ws", "--user", "testuser"]));
  let ws = base.join("ws");
  let tpl = write_node_template(base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  ));
  ws
}

#[test]
fn remove_removes_submodule_locally_without_gh() {
  let base = unique_dir("remove-ws");
  let fake = FakeGh::new();
  let ws = setup_workspace_with_package(&base, &fake);

  let log_before = fake.log();
  let out = run_wsu(&ws, &fake, &["remove", "pkg"]);
  assert_success(&out);

  assert!(
    !manifest_packages(&ws).contains(&"pkg".to_string()),
    "manifest: {}",
    read_manifest(&ws)
  );
  assert!(!ws.join("pkg").exists());
  assert_eq!(fake.log(), log_before, "remove must not call gh");
  assert!(
    fake.state().contains(&"testuser/pkg".to_string()),
    "remote must be untouched"
  );
}

#[test]
fn remove_requires_workspace() {
  let base = unique_dir("remove-require-ws");
  let fake = FakeGh::new();
  let out = run_wsu(&base, &fake, &["remove", "pkg"]);
  assert!(!out.status.success());
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(
    stderr.contains("inside a git repository"),
    "stderr: {}",
    stderr
  );
}
