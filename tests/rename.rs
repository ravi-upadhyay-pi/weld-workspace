mod common;

use common::*;
use std::fs;

#[test]
fn rename_added_submodule_updates_workspace_and_remote() {
  let base = unique_dir("rename-ws");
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
    &["rename", "pkg", "pkg2", "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  assert!(
    manifest_packages(&ws).contains(&"pkg2".to_string()),
    "manifest: {}",
    read_manifest(&ws)
  );
  assert!(!manifest_packages(&ws).contains(&"pkg".to_string()));
  assert!(ws.join("pkg2").exists());
  assert!(!ws.join("pkg").exists());
  assert!(git(&ws, &["submodule", "status"]).contains("pkg2"));
  let gitmodules = fs::read_to_string(ws.join(".gitmodules")).unwrap();
  assert!(
    gitmodules.contains("[submodule \"pkg2\"]"),
    "gitmodules: {}",
    gitmodules
  );
  assert!(
    !gitmodules.contains("[submodule \"pkg\"]"),
    "old submodule section must be gone: {}",
    gitmodules
  );
  assert_eq!(
    git(&ws, &["config", "-f", ".gitmodules", "submodule.pkg2.url"]).trim(),
    "https://github.com/testuser/pkg2"
  );
  assert_eq!(
    git(&ws.join("pkg2"), &["remote", "get-url", "origin"]).trim(),
    "https://github.com/testuser/pkg2"
  );
  let log = fake.log();
  assert!(log.contains("repo rename pkg2 --yes"), "log: {}", log);
}

#[test]
fn rename_remote_only_outside_workspace() {
  let base = unique_dir("rename-remote-only");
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
    &["rename", "pkg", "pkg2", "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  assert!(base.join("pkg").exists(), "local dir must be untouched");
  assert!(!base.join("pnpm-workspace.yaml").exists());
  let log = fake.log();
  assert!(
    log.contains("repo rename -R testuser/pkg pkg2 --yes"),
    "log: {}",
    log
  );
  assert!(fake.state().contains(&"testuser/pkg2".to_string()));
  assert!(!fake.state().contains(&"testuser/pkg".to_string()));
}
