mod common;

use std::fs;

use common::*;

#[test]
fn buck2_create_creates_root_buckconfig_buckroot_and_sets_cell_name() {
  let base = unique_dir("buck2-create");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_buck2_template(&base, Some("template"));
  let tpl = tpl.to_str().unwrap();

  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "shared-lib", tpl, "--user", "testuser", "--yes"],
  ));

  assert!(ws.join(".buckroot").exists(), ".buckroot must be created");
  let pkg_cfg = fs::read_to_string(ws.join("shared-lib").join(".buckconfig")).unwrap();
  assert!(
    pkg_cfg.contains("shared-lib = ."),
    "pkg .buckconfig: {}",
    pkg_cfg
  );
  let root_cfg = fs::read_to_string(ws.join(".buckconfig")).unwrap();
  assert!(
    root_cfg.contains("[repositories]\nroot = ."),
    "root .buckconfig: {}",
    root_cfg
  );
  assert!(
    root_cfg.contains("shared-lib = shared-lib"),
    "root .buckconfig: {}",
    root_cfg
  );
}

#[test]
fn buck2_add_existing_repo_overrides_cell_and_falls_back_on_remove() {
  let base = unique_dir("buck2-add-remove-fallback");
  let fake = FakeGh::new();
  let seed = base.join("seed");
  let tpl = write_buck2_template(&seed, Some("shared_lib"));
  let tpl_str = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &base,
    &fake,
    &[
      "create",
      "shared-lib",
      tpl_str,
      "--user",
      "testuser",
      "--yes",
    ],
  ));
  // Restore custom cell name `shared_lib = .` in remote stash to simulate an existing remote repo.
  let stash_repo = fake
    .state_file
    .parent()
    .unwrap()
    .join("stash")
    .join("testuser/shared-lib");
  fs::write(
    stash_repo.join(".buckconfig"),
    "[repositories]\nroot = .\nshared_lib = .\n",
  )
  .unwrap();
  git(&stash_repo, &["add", ".buckconfig"]);
  git(&stash_repo, &["commit", "-m", "Set custom cell name"]);

  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let initial_root = concat!(
    "[repositories]\n",
    "root = .\n",
    "prelude = prelude\n",
    "shared_lib = external/shared_lib\n\n",
    "[external_cells]\n",
    "shared_lib = git\n\n",
    "[external_cell_shared_lib]\n",
    "git_origin = https://github.com/testuser/shared-lib.git\n",
    "commit_hash = deadbeef\n"
  );
  fs::write(ws.join(".buckconfig"), initial_root).unwrap();

  assert_success(&run_wsu(
    &ws,
    &fake,
    &["add", "shared-lib", "--user", "testuser"],
  ));

  let after_add = fs::read_to_string(ws.join(".buckconfig")).unwrap();
  assert!(
    after_add.contains("shared_lib = shared-lib\n"),
    "must map cell to local checkout: {}",
    after_add
  );
  assert!(
    after_add.contains("# wsu:remote-cell:shared_lib = git\n"),
    "must disable remote external_cells entry while local: {}",
    after_add
  );
  assert!(
    git(&ws.join("shared-lib"), &["status", "--porcelain"])
      .trim()
      .is_empty(),
    "wsu add must not dirty the cloned submodule"
  );

  assert_success(&run_wsu(&ws, &fake, &["remove", "shared-lib"]));

  let after_remove = fs::read_to_string(ws.join(".buckconfig")).unwrap();
  assert_eq!(
    after_remove, initial_root,
    "removing local checkout must restore original remote cell configuration verbatim"
  );
  assert!(!ws.join("shared-lib").exists());
}

#[test]
fn buck2_delete_and_rename_update_repositories_section() {
  let base = unique_dir("buck2-delete-rename");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_buck2_template(&base, Some("template"));
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "cell-a", tpl, "--user", "testuser", "--yes"],
  ));
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "cell-b", tpl, "--user", "testuser", "--yes"],
  ));

  assert_success(&run_wsu(
    &ws,
    &fake,
    &["rename", "cell-a", "cell-a2", "--user", "testuser", "--yes"],
  ));
  let after_rename = fs::read_to_string(ws.join(".buckconfig")).unwrap();
  assert!(!after_rename.contains("cell-a ="), "cfg: {}", after_rename);
  assert!(
    after_rename.contains("cell-a2 = cell-a2"),
    "cfg: {}",
    after_rename
  );
  assert!(
    after_rename.contains("cell-b = cell-b"),
    "cfg: {}",
    after_rename
  );

  assert_success(&run_wsu(
    &ws,
    &fake,
    &["delete", "cell-b", "--user", "testuser", "--yes"],
  ));
  let after_delete = fs::read_to_string(ws.join(".buckconfig")).unwrap();
  assert!(!after_delete.contains("cell-b"), "cfg: {}", after_delete);
  assert!(
    after_delete.contains("cell-a2 = cell-a2"),
    "cfg: {}",
    after_delete
  );
}

#[test]
fn buck2_remove_cleans_up_override_when_local_dir_already_deleted() {
  let base = unique_dir("buck2-remove-missing-dir");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_buck2_template(&base, None);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "ephemeral", tpl, "--user", "testuser", "--yes"],
  ));
  fs::remove_dir_all(ws.join("ephemeral")).unwrap();

  assert_success(&run_wsu(&ws, &fake, &["remove", "ephemeral"]));

  let root_cfg = fs::read_to_string(ws.join(".buckconfig")).unwrap();
  assert!(
    !root_cfg.contains("ephemeral"),
    "cell override must be removed even when local dir was deleted: {}",
    root_cfg
  );
}

#[test]
fn polyglot_bazel_and_buck2_repo_wires_both_and_reports_in_status() {
  let base = unique_dir("polyglot-bazel-buck2");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = base.join("polyglot-tpl");
  fs::create_dir_all(&tpl).unwrap();
  fs::write(
    tpl.join("MODULE.bazel"),
    "module(name = \"template\", version = \"0.1.0\")\n",
  )
  .unwrap();
  fs::write(tpl.join("BUILD.bazel"), "").unwrap();
  fs::write(
    tpl.join(".buckconfig"),
    "[repositories]\nroot = .\ntemplate = .\n",
  )
  .unwrap();
  fs::write(tpl.join("BUCK"), "").unwrap();
  let tpl_str = tpl.to_str().unwrap();

  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "dual-lib", tpl_str, "--user", "testuser", "--yes"],
  ));

  let root_module = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert!(root_module.contains("module_name = \"dual-lib\""));
  let root_buck = fs::read_to_string(ws.join(".buckconfig")).unwrap();
  assert!(root_buck.contains("dual-lib = dual-lib"));

  let status_out = run_wsu(&ws, &fake, &["status"]);
  assert_success(&status_out);
  let stdout = String::from_utf8_lossy(&status_out.stdout);
  assert!(
    stdout.contains("dual-lib") && stdout.contains("[bazel:dual-lib, buck2:dual-lib]"),
    "status must report active bazel & buck2 overrides: {}",
    stdout
  );

  // Deleting the directory without `wsu remove` should surface a missing override in status.
  fs::remove_dir_all(ws.join("dual-lib")).unwrap();
  let missing_out = run_wsu(&ws, &fake, &["status"]);
  assert_success(&missing_out);
  let missing_stdout = String::from_utf8_lossy(&missing_out.stdout);
  assert!(
    missing_stdout.contains("dual-lib") && missing_stdout.contains("missing"),
    "status must flag missing local override: {}",
    missing_stdout
  );

  // `wsu remove` cleanly removes both Bazel and Buck2 overrides.
  assert_success(&run_wsu(&ws, &fake, &["remove", "dual-lib"]));
  let after_out = run_wsu(&ws, &fake, &["status"]);
  assert_success(&after_out);
  let after_stdout = String::from_utf8_lossy(&after_out.stdout);
  assert!(
    !after_stdout.contains("dual-lib"),
    "removed repo must no longer appear in status: {}",
    after_stdout
  );
}
