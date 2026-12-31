// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Traceability (Standard §21.3): every requirement in `doc/requirements.texi`
//! is complete, traces to a need, and is `verified` exactly when a test names
//! it. With `TRACE_OUT` set, the matrix is written there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs" || e == "py") {
            out.push(path);
        }
    }
}

/// `CLD-SRS-001` → the files whose `Verifies:` lines name it.
fn markers(root: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let mut all = Vec::new();
    for dir in ["src", "tests", "crates"] {
        files(&root.join(dir), &mut all);
    }
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for file in all {
        let name = file.strip_prefix(root).unwrap().display().to_string();
        for line in std::fs::read_to_string(&file).unwrap().lines() {
            let line = line.trim().trim_start_matches("//").trim();
            let Some(ids) = line.strip_prefix("Verifies: ") else { continue };
            for id in ids.split(',') {
                found.entry(id.trim().to_string()).or_default().insert(name.clone());
            }
        }
    }
    found
}

/// The value of `Key: value.` on an attribute line.
fn attribute<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_once(&format!("{key}: "))?.1.split_once('.').map(|(v, _)| v)
}

#[test]
fn requirements_and_evidence_match() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("doc/requirements.texi")).unwrap();
    let marks = markers(root);
    let mut problems = Vec::new();
    let mut needs = BTreeSet::new();
    let mut used = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut matrix = String::from("| Requirement | Need | Method | Status | Evidence |\n|---|---|---|---|---|\n");

    for item in text.split("@item ").skip(1) {
        let lines: Vec<&str> = item.lines().take_while(|l| !l.starts_with("@end")).collect();
        let id = lines[0].trim();
        if !ids.insert(id.to_string()) {
            problems.push(format!("{id}: used twice"));
        }
        if id.starts_with("CLD-NEED-") {
            needs.insert(id.to_string());
            continue;
        }
        if !lines.get(1).is_some_and(|l| l.contains(" shall ")) {
            problems.push(format!("{id}: no “shall” sentence"));
        }
        if !lines.iter().any(|l| l.starts_with("Rationale: ")) {
            problems.push(format!("{id}: no rationale"));
        }
        let attributes = lines.iter().find(|l| l.starts_with("Source: ")).copied().unwrap_or_default();
        let mut value = |key: &str, allowed: &[&str]| {
            let v = attribute(attributes, key).unwrap_or_default().to_string();
            if !allowed.is_empty() && !allowed.contains(&v.as_str()) {
                problems.push(format!("{id}: {key} “{v}”"));
            }
            v
        };
        let source = value("Source", &[]);
        value("Priority", &["mandatory", "expected", "optional"]);
        let method = value("Method", &["test", "analysis", "inspection", "review of design"]);
        let status = value("Status", &["draft", "baselined", "implemented", "verified", "withdrawn"]);
        if !needs.contains(&source) {
            problems.push(format!("{id}: unknown need “{source}”"));
        }
        used.insert(source.clone());
        let evidence = marks.get(id).map(|f| f.iter().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default();
        if method == "test" && (status == "verified") == evidence.is_empty() {
            problems.push(format!("{id}: status {status}, evidence “{evidence}”"));
        }
        if status == "withdrawn" && !evidence.is_empty() {
            problems.push(format!("{id}: withdrawn, but {evidence} still names it"));
        }
        matrix.push_str(&format!("| {id} | {source} | {method} | {status} | {evidence} |\n"));
    }
    for need in needs.difference(&used) {
        problems.push(format!("{need}: no requirement traces to it"));
    }
    for id in marks.keys().filter(|id| !ids.contains(*id)) {
        problems.push(format!("{id}: named in {:?}, but not a requirement", marks[id]));
    }

    if let Some(out) = std::env::var_os("TRACE_OUT") {
        std::fs::write(out, &matrix).unwrap();
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
