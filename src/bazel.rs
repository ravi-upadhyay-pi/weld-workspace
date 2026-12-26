use anyhow::Result;
use log::info;
use std::collections::HashSet;
use std::fs;
use std::ops::Range;
use std::path::Path;

use crate::package::Package;

const MODULE_BAZEL: &str = "MODULE.bazel";
const WSU_START: &str = "# wsu:start";
const WSU_END: &str = "# wsu:end";
const WSU_REMOTE_PREFIX: &str = "# wsu:remote-override:";
const WSU_REMOTE_END: &str = "# wsu:end-remote-override";
const CONFLICTING_OVERRIDE_FNS: &[&str] = &[
  "local_path_override",
  "git_override",
  "archive_override",
  "single_version_override",
  "multiple_version_override",
];

pub struct Bazel;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BazelOverride {
  pub module_name: String,
  pub path: String,
}

impl Package for Bazel {
  fn add_to_workspace(&self, repo_name: &str, _github_user: &str) -> Result<()> {
    add_to_module_bazel(repo_name)
  }

  fn remove_from_workspace(&self, repo_name: &str) -> Result<()> {
    remove_from_module_bazel(repo_name)
  }

  fn set_package_name(&self, package_name: &str) -> Result<()> {
    set_module_name(package_name)
  }

  fn is(&self, repo_name: &str) -> bool {
    Path::new(repo_name).join(MODULE_BAZEL).exists()
  }

  fn has_workspace_entry(&self, repo_name: &str) -> bool {
    let target = normalize_rel_path(repo_name);
    workspace_overrides()
      .into_iter()
      .any(|entry| normalize_rel_path(&entry.path) == target)
  }

  fn rename_package(&self, old_name: &str, new_name: &str) -> Result<()> {
    let manifest_path = Path::new(new_name).join(MODULE_BAZEL);
    if !manifest_path.exists() {
      return Ok(());
    }
    let content = fs::read_to_string(&manifest_path)?;
    let Some(meta) = parse_module_metadata(&content) else {
      return Ok(());
    };
    if meta.name == old_name || meta.name == sanitize_module_name(old_name) {
      set_module_name(new_name)?;
    }
    Ok(())
  }
}

/// Returns all active `local_path_override` entries in the workspace root `MODULE.bazel`.
pub fn workspace_overrides() -> Vec<BazelOverride> {
  let Ok(content) = fs::read_to_string(MODULE_BAZEL) else {
    return Vec::new();
  };
  parse_top_level_calls(&content)
    .into_iter()
    .filter(|call| call.func == "local_path_override")
    .filter_map(|call| {
      Some(BazelOverride {
        module_name: call.arg_value("module_name")?.to_string(),
        path: call.arg_value("path")?.to_string(),
      })
    })
    .collect()
}

fn add_to_module_bazel(repo_name: &str) -> Result<()> {
  let pkg_manifest = Path::new(repo_name).join(MODULE_BAZEL);
  if !pkg_manifest.exists() {
    anyhow::bail!("Package '{}' does not have a MODULE.bazel file", repo_name);
  }
  let pkg_content = fs::read_to_string(&pkg_manifest)?;
  let meta = parse_module_metadata(&pkg_content).unwrap_or_else(|| ModuleMeta {
    name: sanitize_module_name(repo_name),
    version: None,
  });
  let workspace_missing = !Path::new(MODULE_BAZEL).exists();
  info!(
    "📦 Adding Bazel module '{}' ({}) to workspace MODULE.bazel...",
    meta.name, repo_name
  );
  let root_content = read_or_init_workspace_module()?;
  let updated = add_override_to_content(&root_content, &meta, repo_name);
  fs::write(MODULE_BAZEL, updated)?;
  if workspace_missing {
    info!("🌱 Created workspace MODULE.bazel (did not exist before).");
  }
  Ok(())
}

fn remove_from_module_bazel(repo_name: &str) -> Result<()> {
  if !Path::new(MODULE_BAZEL).exists() {
    return Ok(());
  }
  let pkg_manifest = Path::new(repo_name).join(MODULE_BAZEL);
  let mut target_modules = HashSet::new();
  if let Ok(pkg_content) = fs::read_to_string(&pkg_manifest) {
    if let Some(meta) = parse_module_metadata(&pkg_content) {
      target_modules.insert(meta.name);
    }
  }
  info!(
    "📦 Removing Bazel override for '{}' from workspace MODULE.bazel...",
    repo_name
  );
  let root_content = fs::read_to_string(MODULE_BAZEL)?;
  let updated = remove_override_from_content(&root_content, repo_name, &target_modules);
  fs::write(MODULE_BAZEL, updated)?;
  Ok(())
}

fn set_module_name(package_name: &str) -> Result<()> {
  let path = Path::new(package_name).join(MODULE_BAZEL);
  let content = fs::read_to_string(&path)?;
  let module_name = sanitize_module_name(package_name);
  let updated = update_module_name_in_content(&content, &module_name);
  fs::write(&path, updated)?;
  Ok(())
}

fn read_or_init_workspace_module() -> Result<String> {
  match fs::read_to_string(MODULE_BAZEL) {
    Ok(content) if !content.trim().is_empty() => Ok(content),
    Ok(_) => Ok(default_workspace_module()),
    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(default_workspace_module()),
    Err(err) => Err(err.into()),
  }
}

fn default_workspace_module() -> String {
  let dir_name = std::env::current_dir()
    .ok()
    .and_then(|dir| dir.file_name().map(|n| n.to_string_lossy().to_string()))
    .unwrap_or_else(|| "workspace".to_string());
  format!("module(name = \"{}\")\n", sanitize_module_name(&dir_name))
}

fn add_override_to_content(content: &str, meta: &ModuleMeta, repo_name: &str) -> String {
  let (before, managed, after) = split_managed_block(content);
  let before = disable_conflicting_overrides(&before, &meta.name);
  let after = disable_conflicting_overrides(&after, &meta.name);
  let has_external_dep = has_bazel_dep(&before, &meta.name) || has_bazel_dep(&after, &meta.name);
  let mut managed_entries = strip_managed_entries(
    &managed.unwrap_or_default(),
    repo_name,
    &HashSet::from([meta.name.clone()]),
  );
  let snippet = format_managed_entry(meta, repo_name, !has_external_dep);
  if !managed_entries.is_empty() {
    managed_entries.push('\n');
  }
  managed_entries.push_str(&snippet);
  reassemble_module_bazel(&before, Some(&managed_entries), &after)
}

fn remove_override_from_content(
  content: &str,
  repo_name: &str,
  known_modules: &HashSet<String>,
) -> String {
  let norm_repo = normalize_rel_path(repo_name);
  let mut target_modules = known_modules.clone();
  for call in parse_top_level_calls(content) {
    if call.func == "local_path_override"
      && call
        .arg_value("path")
        .is_some_and(|path| normalize_rel_path(path) == norm_repo)
    {
      if let Some(module_name) = call.arg_value("module_name") {
        target_modules.insert(module_name.to_string());
      }
    }
  }
  let (before, managed, after) = split_managed_block(content);
  let before = restore_remote_overrides(
    &remove_unmanaged_local_overrides(&before, norm_repo, &target_modules),
    &target_modules,
  );
  let after = restore_remote_overrides(
    &remove_unmanaged_local_overrides(&after, norm_repo, &target_modules),
    &target_modules,
  );
  let remaining_managed = managed
    .map(|body| strip_managed_entries(&body, repo_name, &target_modules))
    .filter(|body| !body.trim().is_empty());
  reassemble_module_bazel(&before, remaining_managed.as_deref(), &after)
}

fn format_managed_entry(meta: &ModuleMeta, repo_name: &str, include_bazel_dep: bool) -> String {
  let mut out = String::new();
  if include_bazel_dep {
    match meta.version.as_deref().filter(|v| !v.is_empty()) {
      Some(version) => {
        out.push_str(&format!(
          "bazel_dep(name = \"{}\", version = \"{}\")\n",
          meta.name, version
        ));
      }
      None => {
        out.push_str(&format!("bazel_dep(name = \"{}\")\n", meta.name));
      }
    }
  }
  out.push_str(&format!(
    "local_path_override(\n    module_name = \"{}\",\n    path = \"{}\",\n)\n",
    meta.name, repo_name
  ));
  out
}

fn has_bazel_dep(content: &str, module_name: &str) -> bool {
  parse_top_level_calls(content)
    .into_iter()
    .any(|call| call.func == "bazel_dep" && call.arg_value("name") == Some(module_name))
}

fn disable_conflicting_overrides(content: &str, module_name: &str) -> String {
  let calls: Vec<_> = parse_top_level_calls(content)
    .into_iter()
    .filter(|call| {
      CONFLICTING_OVERRIDE_FNS.contains(&call.func.as_str())
        && call.arg_value("module_name") == Some(module_name)
    })
    .collect();
  if calls.is_empty() {
    return content.to_string();
  }
  let mut result = content.to_string();
  for call in calls.into_iter().rev() {
    let raw = result[call.span.clone()].trim_end_matches('\n');
    let mut commented = format!("{}{}\n", WSU_REMOTE_PREFIX, module_name);
    for line in raw.lines() {
      if line.is_empty() {
        commented.push_str("#\n");
      } else {
        commented.push_str(&format!("# {}\n", line));
      }
    }
    commented.push_str(WSU_REMOTE_END);
    commented.push('\n');
    result.replace_range(call.span, &commented);
  }
  result
}

fn restore_remote_overrides(content: &str, target_modules: &HashSet<String>) -> String {
  if target_modules.is_empty() {
    return content.to_string();
  }
  let mut out = Vec::new();
  let mut lines = content.lines().peekable();
  while let Some(line) = lines.next() {
    if let Some(module_name) = line.trim().strip_prefix(WSU_REMOTE_PREFIX) {
      if target_modules.contains(module_name.trim()) {
        for inner in lines.by_ref() {
          if inner.trim() == WSU_REMOTE_END {
            break;
          }
          if let Some(restored) = inner.strip_prefix("# ") {
            out.push(restored.to_string());
          } else if inner == "#" {
            out.push(String::new());
          } else {
            out.push(inner.to_string());
          }
        }
        continue;
      }
    }
    out.push(line.to_string());
  }
  if out.is_empty() {
    String::new()
  } else {
    format!("{}\n", out.join("\n"))
  }
}

fn remove_unmanaged_local_overrides(
  content: &str,
  norm_repo: &str,
  target_modules: &HashSet<String>,
) -> String {
  let calls: Vec<_> = parse_top_level_calls(content)
    .into_iter()
    .filter(|call| {
      call.func == "local_path_override"
        && (call
          .arg_value("path")
          .is_some_and(|p| normalize_rel_path(p) == norm_repo)
          || call
            .arg_value("module_name")
            .is_some_and(|m| target_modules.contains(m)))
    })
    .collect();
  remove_call_spans(content, &calls)
}

fn strip_managed_entries(
  managed_body: &str,
  repo_name: &str,
  target_modules: &HashSet<String>,
) -> String {
  let norm_repo = normalize_rel_path(repo_name);
  let calls: Vec<_> = parse_top_level_calls(managed_body)
    .into_iter()
    .filter(|call| match call.func.as_str() {
      "local_path_override" => {
        call
          .arg_value("path")
          .is_some_and(|p| normalize_rel_path(p) == norm_repo)
          || call
            .arg_value("module_name")
            .is_some_and(|m| target_modules.contains(m))
      }
      "bazel_dep" => call
        .arg_value("name")
        .is_some_and(|n| target_modules.contains(n)),
      _ => false,
    })
    .collect();
  collapse_blank_lines(&remove_call_spans(managed_body, &calls))
}

fn remove_call_spans(content: &str, calls: &[StarlarkCall]) -> String {
  if calls.is_empty() {
    return content.to_string();
  }
  let mut result = content.to_string();
  for call in calls.iter().rev() {
    result.replace_range(call.span.clone(), "");
  }
  result
}

fn split_managed_block(content: &str) -> (String, Option<String>, String) {
  let lines: Vec<&str> = content.lines().collect();
  let start_idx = lines.iter().position(|line| line.trim() == WSU_START);
  let end_idx = start_idx.and_then(|start| {
    lines[start + 1..]
      .iter()
      .position(|line| line.trim() == WSU_END)
      .map(|offset| start + 1 + offset)
  });
  let (Some(start), Some(end)) = (start_idx, end_idx) else {
    return (content.to_string(), None, String::new());
  };
  let before = join_lines(&lines[..start]);
  let managed = join_lines(&lines[start + 1..end]);
  let after = join_lines(&lines[end + 1..]);
  (before, Some(managed), after)
}

fn reassemble_module_bazel(before: &str, managed: Option<&str>, after: &str) -> String {
  let before_trimmed = before.trim_end();
  let after_trimmed = after.trim_start_matches('\n').trim_end();
  let mut sections: Vec<String> = Vec::new();
  if !before_trimmed.is_empty() {
    sections.push(before_trimmed.to_string());
  }
  if let Some(body) = managed {
    let body_trimmed = body.trim();
    if !body_trimmed.is_empty() {
      sections.push(format!("{}\n{}\n{}", WSU_START, body_trimmed, WSU_END));
    }
  }
  if !after_trimmed.is_empty() {
    sections.push(after_trimmed.to_string());
  }
  if sections.is_empty() {
    String::new()
  } else {
    format!("{}\n", sections.join("\n\n"))
  }
}

fn join_lines(lines: &[&str]) -> String {
  if lines.is_empty() {
    String::new()
  } else {
    format!("{}\n", lines.join("\n"))
  }
}

fn collapse_blank_lines(text: &str) -> String {
  let mut out = Vec::new();
  let mut prev_blank = false;
  for line in text.trim().lines() {
    let is_blank = line.trim().is_empty();
    if is_blank && prev_blank {
      continue;
    }
    out.push(line);
    prev_blank = is_blank;
  }
  join_lines(&out)
}

fn update_module_name_in_content(content: &str, module_name: &str) -> String {
  let calls = parse_top_level_calls(content);
  let Some(module_call) = calls.iter().find(|call| call.func == "module") else {
    if content.trim().is_empty() {
      return format!("module(name = \"{}\")\n", module_name);
    }
    return format!("module(name = \"{}\")\n\n{}", module_name, content);
  };
  let mut updated = content.to_string();
  if let Some(name_arg) = module_call.args.iter().find(|arg| arg.name == "name") {
    let replacement = format!("{}{}{}", name_arg.quote, module_name, name_arg.quote);
    updated.replace_range(name_arg.literal_span.clone(), &replacement);
    return updated;
  }
  let inner_empty = content[module_call.open_paren + 1..module_call.close_paren]
    .trim()
    .is_empty();
  let insert = if inner_empty {
    format!("name = \"{}\"", module_name)
  } else {
    format!("name = \"{}\", ", module_name)
  };
  updated.insert_str(module_call.open_paren + 1, &insert);
  updated
}

/// Normalizes a name into a valid Bzlmod module name matching `[a-z]([a-z0-9._-]*[a-z0-9])?`.
pub fn sanitize_module_name(raw: &str) -> String {
  let mut cleaned: String = raw
    .chars()
    .map(|ch| {
      let lower = ch.to_ascii_lowercase();
      if lower.is_ascii_lowercase() || lower.is_ascii_digit() || matches!(lower, '.' | '_' | '-') {
        lower
      } else {
        '_'
      }
    })
    .collect();
  cleaned = cleaned
    .trim_start_matches(|ch: char| !ch.is_ascii_lowercase())
    .trim_end_matches(|ch: char| !ch.is_ascii_lowercase() && !ch.is_ascii_digit())
    .to_string();
  if cleaned.is_empty() {
    "workspace".to_string()
  } else {
    cleaned
  }
}

pub(crate) fn normalize_rel_path(path: &str) -> &str {
  let mut s = path.trim();
  while let Some(rest) = s.strip_prefix("./") {
    s = rest;
  }
  s.trim_end_matches('/')
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ModuleMeta {
  name: String,
  version: Option<String>,
}

fn parse_module_metadata(content: &str) -> Option<ModuleMeta> {
  let module_call = parse_top_level_calls(content)
    .into_iter()
    .find(|call| call.func == "module")?;
  let name = module_call.arg_value("name")?.to_string();
  if name.is_empty() {
    return None;
  }
  let version = module_call.arg_value("version").map(|v| v.to_string());
  Some(ModuleMeta { name, version })
}

#[derive(Debug, Clone)]
struct StarlarkCall {
  func: String,
  span: Range<usize>,
  open_paren: usize,
  close_paren: usize,
  args: Vec<KeywordArg>,
}

impl StarlarkCall {
  fn arg_value(&self, name: &str) -> Option<&str> {
    self
      .args
      .iter()
      .find(|arg| arg.name == name)
      .map(|arg| arg.value.as_str())
  }
}

#[derive(Debug, Clone)]
struct KeywordArg {
  name: String,
  value: String,
  literal_span: Range<usize>,
  quote: char,
}

fn parse_top_level_calls(src: &str) -> Vec<StarlarkCall> {
  let bytes = src.as_bytes();
  let mut calls = Vec::new();
  let mut i = 0;
  let mut depth: usize = 0;
  while i < bytes.len() {
    let b = bytes[i];
    if b == b'#' {
      i = skip_comment(bytes, i);
      continue;
    }
    if let Some((_, next)) = scan_string(src, i) {
      i = next;
      continue;
    }
    if matches!(b, b'(' | b'[' | b'{') {
      depth += 1;
      i += 1;
      continue;
    }
    if matches!(b, b')' | b']' | b'}') {
      depth = depth.saturating_sub(1);
      i += 1;
      continue;
    }
    if depth == 0 && is_ident_start(b) && is_at_line_start(bytes, i) {
      let ident_start = i;
      i = scan_ident_end(bytes, i);
      let func = &src[ident_start..i];
      let paren_pos = skip_inline_ws(bytes, i);
      if paren_pos < bytes.len() && bytes[paren_pos] == b'(' {
        if let Some(close_paren) = find_matching_paren(src, paren_pos) {
          let line_start = line_start_offset(bytes, ident_start);
          let call_end = call_span_end(bytes, close_paren + 1);
          let args = parse_keyword_args(src, paren_pos + 1, close_paren);
          calls.push(StarlarkCall {
            func: func.to_string(),
            span: line_start..call_end,
            open_paren: paren_pos,
            close_paren,
            args,
          });
          i = call_end;
          continue;
        }
      }
      continue;
    }
    i += 1;
  }
  calls
}

fn parse_keyword_args(src: &str, start: usize, end: usize) -> Vec<KeywordArg> {
  let bytes = src.as_bytes();
  let mut args = Vec::new();
  let mut i = start;
  let mut depth: usize = 0;
  while i < end {
    let b = bytes[i];
    if b == b'#' {
      i = skip_comment(bytes, i).min(end);
      continue;
    }
    if let Some((_, next)) = scan_string(src, i) {
      i = next.min(end);
      continue;
    }
    if matches!(b, b'(' | b'[' | b'{') {
      depth += 1;
      i += 1;
      continue;
    }
    if matches!(b, b')' | b']' | b'}') {
      depth = depth.saturating_sub(1);
      i += 1;
      continue;
    }
    if depth == 0 && is_ident_start(b) {
      let name_start = i;
      let name_end = scan_ident_end(bytes, i);
      let eq_pos = skip_ws_and_comments(bytes, name_end, end);
      if eq_pos < end && bytes[eq_pos] == b'=' && bytes.get(eq_pos + 1) != Some(&b'=') {
        let val_start = skip_ws_and_comments(bytes, eq_pos + 1, end);
        if let Some(((value, quote), val_end)) = scan_string(src, val_start) {
          if val_end <= end {
            args.push(KeywordArg {
              name: src[name_start..name_end].to_string(),
              value,
              literal_span: val_start..val_end,
              quote,
            });
            i = val_end;
            continue;
          }
        }
        i = val_start;
        continue;
      }
      i = name_end;
      continue;
    }
    i += 1;
  }
  args
}

fn find_matching_paren(src: &str, open_paren: usize) -> Option<usize> {
  let bytes = src.as_bytes();
  let mut depth = 0usize;
  let mut i = open_paren;
  while i < bytes.len() {
    let b = bytes[i];
    if b == b'#' {
      i = skip_comment(bytes, i);
      continue;
    }
    if let Some((_, next)) = scan_string(src, i) {
      i = next;
      continue;
    }
    match b {
      b'(' | b'[' | b'{' => depth += 1,
      b')' | b']' | b'}' => {
        depth = depth.saturating_sub(1);
        if depth == 0 && b == b')' {
          return Some(i);
        }
      }
      _ => {}
    }
    i += 1;
  }
  None
}

fn scan_string(src: &str, start: usize) -> Option<((String, char), usize)> {
  let bytes = src.as_bytes();
  if start >= bytes.len() {
    return None;
  }
  let mut i = start;
  let mut raw = false;
  if matches!(bytes[i], b'r' | b'R') && bytes.get(i + 1).is_some_and(|b| matches!(b, b'"' | b'\''))
  {
    raw = true;
    i += 1;
  }
  let quote_byte = *bytes.get(i)?;
  if !matches!(quote_byte, b'"' | b'\'') {
    return None;
  }
  let quote = quote_byte as char;
  let triple = bytes.get(i + 1) == Some(&quote_byte) && bytes.get(i + 2) == Some(&quote_byte);
  let delim_len = if triple { 3 } else { 1 };
  i += delim_len;
  let mut value = String::new();
  while i < bytes.len() {
    if !raw && bytes[i] == b'\\' && i + 1 < bytes.len() {
      let escaped = match bytes[i + 1] {
        b'n' => '\n',
        b't' => '\t',
        b'r' => '\r',
        other => other as char,
      };
      value.push(escaped);
      i += 2;
      continue;
    }
    if triple {
      if bytes[i] == quote_byte
        && bytes.get(i + 1) == Some(&quote_byte)
        && bytes.get(i + 2) == Some(&quote_byte)
      {
        return Some(((value, quote), i + 3));
      }
    } else if bytes[i] == quote_byte {
      return Some(((value, quote), i + 1));
    }
    let ch = src[i..].chars().next()?;
    value.push(ch);
    i += ch.len_utf8();
  }
  None
}

fn is_ident_start(b: u8) -> bool {
  b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
  b.is_ascii_alphanumeric() || b == b'_'
}

fn scan_ident_end(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() && is_ident_continue(bytes[i]) {
    i += 1;
  }
  i
}

fn skip_comment(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() && bytes[i] != b'\n' {
    i += 1;
  }
  i
}

fn skip_inline_ws(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
    i += 1;
  }
  i
}

fn skip_ws_and_comments(bytes: &[u8], mut i: usize, end: usize) -> usize {
  while i < end {
    if bytes[i].is_ascii_whitespace() {
      i += 1;
    } else if bytes[i] == b'#' {
      i = skip_comment(bytes, i).min(end);
    } else {
      break;
    }
  }
  i
}

fn line_start_offset(bytes: &[u8], pos: usize) -> usize {
  let mut i = pos;
  while i > 0 && bytes[i - 1] != b'\n' {
    i -= 1;
  }
  i
}

fn is_at_line_start(bytes: &[u8], pos: usize) -> bool {
  let start = line_start_offset(bytes, pos);
  bytes[start..pos].iter().all(|b| matches!(b, b' ' | b'\t'))
}

fn call_span_end(bytes: &[u8], mut pos: usize) -> usize {
  while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t' | b'\r') {
    pos += 1;
  }
  if pos < bytes.len() && bytes[pos] == b'#' {
    pos = skip_comment(bytes, pos);
  }
  if pos < bytes.len() && bytes[pos] == b'\n' {
    pos + 1
  } else {
    pos
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parse_module_metadata_multiline_extracts_name_and_version() {
    let content = r#"
# Header comment
module(
    name = "shared_lib",
    version = '1.2.3',
    compatibility_level = 1,
)
"#;

    let meta = parse_module_metadata(content).unwrap();

    assert_eq!(meta.name, "shared_lib");
    assert_eq!(meta.version.as_deref(), Some("1.2.3"));
  }

  #[test]
  fn update_module_name_preserves_other_fields_and_comments() {
    let content = "# Package\nmodule(\n    name = \"template\",\n    version = \"0.1.0\",\n)\n";

    let updated = update_module_name_in_content(content, "my_pkg");

    assert_eq!(
      updated,
      "# Package\nmodule(\n    name = \"my_pkg\",\n    version = \"0.1.0\",\n)\n"
    );
  }

  #[test]
  fn add_and_remove_preserves_existing_bazel_dep_for_remote_fallback() {
    let initial =
      "module(name = \"ws\")\n\nbazel_dep(name = \"shared_lib\", version = \"1.0.0\")\n";
    let meta = ModuleMeta {
      name: "shared_lib".to_string(),
      version: Some("1.0.0".to_string()),
    };

    let added = add_override_to_content(initial, &meta, "shared-lib");
    assert_eq!(added.matches("bazel_dep").count(), 1);
    assert!(added.contains("local_path_override("));
    assert!(added.contains("module_name = \"shared_lib\""));
    assert!(added.contains("path = \"shared-lib\""));

    let removed = remove_override_from_content(&added, "shared-lib", &HashSet::new());
    assert_eq!(removed, initial);
  }

  #[test]
  fn add_and_remove_disables_and_restores_remote_git_override() {
    let initial = concat!(
      "module(name = \"ws\")\n\n",
      "bazel_dep(name = \"shared_lib\", version = \"1.0.0\")\n",
      "git_override(\n",
      "    module_name = \"shared_lib\",\n",
      "    remote = \"https://github.com/org/shared-lib.git\",\n",
      "    commit = \"deadbeef\",\n",
      ")\n"
    );
    let meta = ModuleMeta {
      name: "shared_lib".to_string(),
      version: Some("1.0.0".to_string()),
    };

    let added = add_override_to_content(initial, &meta, "shared-lib");
    let active_calls: Vec<_> = parse_top_level_calls(&added)
      .into_iter()
      .map(|c| c.func)
      .collect();
    assert_eq!(
      active_calls,
      vec!["module", "bazel_dep", "local_path_override"]
    );

    let removed = remove_override_from_content(&added, "shared-lib", &HashSet::new());
    assert_eq!(removed, initial);
  }

  #[test]
  fn add_override_is_idempotent() {
    let initial = "module(name = \"ws\")\n";
    let meta = ModuleMeta {
      name: "core".to_string(),
      version: Some("0.1.0".to_string()),
    };

    let once = add_override_to_content(initial, &meta, "core");
    let twice = add_override_to_content(&once, &meta, "core");

    assert_eq!(once, twice);
  }

  #[test]
  fn sanitize_module_name_normalizes_invalid_chars() {
    assert_eq!(sanitize_module_name("MyLib"), "mylib");
    assert_eq!(sanitize_module_name("my-lib_v2"), "my-lib_v2");
    assert_eq!(sanitize_module_name("123-bad!"), "bad");
    assert_eq!(sanitize_module_name("___"), "workspace");
  }
}
