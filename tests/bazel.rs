mod common;

use std::fs;

use common::*;

#[test]
fn bazel_create_creates_root_module_bazel_and_sets_module_name() {
  let base = unique_dir("bazel-create");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_bazel_template(&base, "template");
  let tpl = tpl.to_str().unwrap();

  let out = run_wsu(
    &ws,
    &fake,
    &["create", "shared-lib", tpl, "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  let pkg_module = fs::read_to_string(ws.join("shared-lib").join("MODULE.bazel")).unwrap();
  assert!(
    pkg_module.contains("name = \"shared-lib\""),
    "pkg MODULE.bazel: {}",
    pkg_module
  );
  let root_module = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert!(
    root_module.contains("module(name = \"ws\")"),
    "root MODULE.bazel: {}",
    root_module
  );
  assert!(
    root_module.contains("bazel_dep(name = \"shared-lib\", version = \"0.1.0\")"),
    "root MODULE.bazel: {}",
    root_module
  );
  assert!(
    root_module.contains(
      "local_path_override(\n    module_name = \"shared-lib\",\n    path = \"shared-lib\",\n)"
    ),
    "root MODULE.bazel: {}",
    root_module
  );
}

#[test]
fn bazel_create_standalone_sets_module_name_without_root_manifest() {
  let base = unique_dir("bazel-standalone");
  let fake = FakeGh::new();
  let tpl = write_bazel_template(&base, "template");
  let tpl = tpl.to_str().unwrap();

  let out = run_wsu(
    &base,
    &fake,
    &["create", "my_lib", tpl, "--user", "testuser", "--yes"],
  );
  assert_success(&out);

  assert!(!base.join("MODULE.bazel").exists());
  let pkg_module = fs::read_to_string(base.join("my_lib").join("MODULE.bazel")).unwrap();
  assert!(
    pkg_module.contains("name = \"my_lib\""),
    "pkg MODULE.bazel: {}",
    pkg_module
  );
}

#[test]
fn bazel_add_existing_repo_uses_declared_module_name_and_falls_back_on_remove() {
  let base = unique_dir("bazel-add-remove-fallback");
  let fake = FakeGh::new();
  // Create a remote repo whose declared Bazel module name (`shared_lib`) differs from its repo name (`shared-lib`).
  let remote_src = base.join("seed");
  let tpl = write_bazel_template(&remote_src, "shared_lib");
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
  // Restore custom module name in remote stash to simulate an existing remote repo with `module(name = "shared_lib")`.
  let stash_repo = fake
    .state_file
    .parent()
    .unwrap()
    .join("stash")
    .join("testuser/shared-lib");
  fs::write(
    stash_repo.join("MODULE.bazel"),
    "module(\n    name = \"shared_lib\",\n    version = \"1.2.3\",\n)\n",
  )
  .unwrap();
  git(&stash_repo, &["add", "MODULE.bazel"]);
  git(&stash_repo, &["commit", "-m", "Set module name"]);

  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let initial_root = concat!(
    "module(name = \"ws\", version = \"0.1.0\")\n\n",
    "bazel_dep(name = \"shared_lib\", version = \"1.2.3\")\n",
    "git_override(\n",
    "    module_name = \"shared_lib\",\n",
    "    remote = \"https://github.com/testuser/shared-lib.git\",\n",
    "    commit = \"abc1234\",\n",
    ")\n"
  );
  fs::write(ws.join("MODULE.bazel"), initial_root).unwrap();

  assert_success(&run_wsu(
    &ws,
    &fake,
    &["add", "shared-lib", "--user", "testuser"],
  ));

  let after_add = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert_eq!(
    after_add.matches("bazel_dep").count(),
    1,
    "must not duplicate existing bazel_dep: {}",
    after_add
  );
  assert!(
    after_add.contains("module_name = \"shared_lib\""),
    "must use declared module name: {}",
    after_add
  );
  assert!(
    after_add.contains("path = \"shared-lib\""),
    "must point to local checkout path: {}",
    after_add
  );
  assert!(
    after_add.contains("# git_override("),
    "must disable conflicting remote git_override while checked out locally: {}",
    after_add
  );
  assert!(
    git(&ws.join("shared-lib"), &["status", "--porcelain"])
      .trim()
      .is_empty(),
    "wsu add must not dirty the cloned submodule"
  );

  assert_success(&run_wsu(&ws, &fake, &["remove", "shared-lib"]));

  let after_remove = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert_eq!(
    after_remove, initial_root,
    "removing local checkout must restore original remote dependency verbatim"
  );
  assert!(!ws.join("shared-lib").exists());
}

#[test]
fn bazel_delete_removes_override_and_remote_repo() {
  let base = unique_dir("bazel-delete");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_bazel_template(&base, "template");
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "pkg-a", tpl, "--user", "testuser", "--yes"],
  ));
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "pkg-b", tpl, "--user", "testuser", "--yes"],
  ));

  assert_success(&run_wsu(
    &ws,
    &fake,
    &["delete", "pkg-a", "--user", "testuser", "--yes"],
  ));

  let root_module = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert!(!root_module.contains("pkg-a"), "root: {}", root_module);
  assert!(
    root_module.contains("module_name = \"pkg-b\""),
    "sibling package must remain: {}",
    root_module
  );
  assert!(!ws.join("pkg-a").exists());
  assert!(!fake.state().contains(&"testuser/pkg-a".to_string()));
}

#[test]
fn bazel_rename_updates_module_name_and_local_path_override() {
  let base = unique_dir("bazel-rename");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_bazel_template(&base, "template");
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "old-lib", tpl, "--user", "testuser", "--yes"],
  ));

  assert_success(&run_wsu(
    &ws,
    &fake,
    &[
      "rename", "old-lib", "new-lib", "--user", "testuser", "--yes",
    ],
  ));

  let root_module = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert!(!root_module.contains("old-lib"), "root: {}", root_module);
  assert!(
    root_module.contains("module_name = \"new-lib\""),
    "root: {}",
    root_module
  );
  assert!(
    root_module.contains("path = \"new-lib\""),
    "root: {}",
    root_module
  );
  let pkg_module = fs::read_to_string(ws.join("new-lib").join("MODULE.bazel")).unwrap();
  assert!(
    pkg_module.contains("name = \"new-lib\""),
    "pkg MODULE.bazel: {}",
    pkg_module
  );
}

#[test]
fn bazel_rename_preserves_custom_module_name_and_updates_path() {
  let base = unique_dir("bazel-rename-custom");
  let fake = FakeGh::new();
  let tpl = write_bazel_template(&base, "acme_core");
  let tpl_str = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &base,
    &fake,
    &[
      "create",
      "core-repo",
      tpl_str,
      "--user",
      "testuser",
      "--yes",
    ],
  ));
  let stash_repo = fake
    .state_file
    .parent()
    .unwrap()
    .join("stash")
    .join("testuser/core-repo");
  fs::write(
    stash_repo.join("MODULE.bazel"),
    "module(name = \"acme_core\", version = \"0.2.0\")\n",
  )
  .unwrap();
  git(&stash_repo, &["add", "MODULE.bazel"]);
  git(&stash_repo, &["commit", "-m", "Use custom module name"]);
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["add", "core-repo", "--user", "testuser"],
  ));

  assert_success(&run_wsu(
    &ws,
    &fake,
    &[
      "rename",
      "core-repo",
      "acme-core-repo",
      "--user",
      "testuser",
      "--yes",
    ],
  ));

  let root_module = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert!(
    root_module.contains("module_name = \"acme_core\""),
    "custom module name must be preserved: {}",
    root_module
  );
  assert!(
    root_module.contains("path = \"acme-core-repo\""),
    "override path must point to renamed dir: {}",
    root_module
  );
  assert!(
    !root_module.contains("path = \"core-repo\""),
    "old path must be removed: {}",
    root_module
  );
}

#[test]
fn bazel_remove_cleans_up_override_when_local_dir_already_deleted() {
  let base = unique_dir("bazel-remove-missing-dir");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_bazel_template(&base, "template");
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "ephemeral", tpl, "--user", "testuser", "--yes"],
  ));
  fs::remove_dir_all(ws.join("ephemeral")).unwrap();

  assert_success(&run_wsu(&ws, &fake, &["remove", "ephemeral"]));

  let root_module = fs::read_to_string(ws.join("MODULE.bazel")).unwrap();
  assert!(
    !root_module.contains("ephemeral"),
    "override must be removed even when local dir was already deleted: {}",
    root_module
  );
}
