use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const ALLOWED_EXTERNAL: &[&str] = &["wgpu", "winit", "pollster", "cpal"];
const LOWER_NO_GPU: &[&str] = &[
    "v2_math",
    "v2_reflect_derive",
    "v2_ecs",
    "v2_assets",
    "v2_audio",
    "v2_world",
    "v2_physics",
    "v2_animation",
    "v2_ui",
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn parse_deps_from_cargo_toml(path: &Path) -> (String, BTreeSet<String>) {
    let text = fs::read_to_string(path).expect("read Cargo.toml");
    let mut name = String::new();
    let mut deps = BTreeSet::new();
    let mut section = String::new();

    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if section == "package" && key == "name" {
                name = v.trim().trim_matches('"').to_string();
            } else if matches!(
                section.as_str(),
                "dependencies" | "dev-dependencies" | "build-dependencies"
            ) {
                let dep = key.split('.').next().unwrap_or(key).trim();
                deps.insert(dep.to_string());
            }
        }
    }
    (name, deps)
}

fn collect_manifests(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.join("crates"), root.join("examples")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.file_name().and_then(|n| n.to_str()) != Some("target") {
                stack.push(p);
            } else if p.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn count_crate_loc(crate_dir: &Path) -> usize {
    let mut total = 0usize;
    let mut stack = vec![crate_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if p.file_name().and_then(|n| n.to_str()) != Some("target") {
                    stack.push(p);
                }
            } else if matches!(p.extension().and_then(|e| e.to_str()), Some("rs" | "wgsl")) {
                let text = fs::read_to_string(&p).unwrap_or_default();
                total += text.lines().count();
            }
        }
    }
    total
}

#[test]
fn only_allowed_external_crates_and_strict_dag() {
    let root = workspace_root();
    let manifests = collect_manifests(&root);
    let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut locals: BTreeSet<String> = BTreeSet::new();

    for m in &manifests {
        let (pkg, deps) = parse_deps_from_cargo_toml(m);
        locals.insert(pkg.clone());
        graph.insert(pkg, deps);
    }

    for (pkg, deps) in &graph {
        for dep in deps {
            if !locals.contains(dep) {
                assert!(
                    ALLOWED_EXTERNAL.contains(&dep.as_str()),
                    "crate `{pkg}` depends on forbidden external crate `{dep}`"
                );
            }
            if dep == "v2_editor" {
                assert_eq!(
                    pkg, "v2_sandbox_editor",
                    "only editor binaries may depend on `v2_editor`, found `{pkg}`"
                );
            }
            if LOWER_NO_GPU.contains(&pkg.as_str()) {
                assert!(
                    dep != "wgpu" && dep != "winit",
                    "lower crate `{pkg}` must not depend on `{dep}`"
                );
            }
        }
    }
}

#[test]
fn crate_loc_budgets_remain_lean() {
    let root = workspace_root();
    let budgets: BTreeMap<&str, usize> = BTreeMap::from([
        ("v2_math", 2_000),
        ("v2_reflect_derive", 1_000),
        ("v2_ecs", 5_200),
        ("v2_assets", 6_600),
        ("v2_animation", 6_700),
        ("v2_audio", 4_000),
        ("v2_world", 3_500),
        ("v2_physics", 20_200),
        ("v2_ui", 7_600),
        ("v2_render", 6_400),
        ("v2_runtime", 15_000),
        ("v2_editor", 5_800),
        ("v2_arch_guard", 300),
    ]);

    let mut total = 0usize;
    for m in collect_manifests(&root) {
        let (pkg, _) = parse_deps_from_cargo_toml(&m);
        let dir = m.parent().unwrap();
        let loc = count_crate_loc(dir);
        total += loc;
        if let Some(&limit) = budgets.get(pkg.as_str()) {
            assert!(
                loc <= limit,
                "crate `{pkg}` exceeded LOC budget: {loc} > {limit}"
            );
        }
    }
    assert!(
        total < 93_000,
        "total v2 workspace LOC exceeded 93,000 budget: {total}"
    );
    println!("v2 total LOC (rs+wgsl): {total}");
}
