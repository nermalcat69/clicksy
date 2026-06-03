use std::path::PathBuf;

fn main() {
    let manifest  = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let build_dir = manifest.parent().unwrap().join("dashboard/build");

    if !build_dir.exists() {
        std::fs::create_dir_all(&build_dir).expect("create dashboard/build");
        std::fs::write(build_dir.join("index.html"), PLACEHOLDER).expect("write placeholder");
    }

    // Emit rerun-if-changed for every file in the dashboard build so Cargo
    // knows to rerun this script when `npm run build` produces new output.
    emit_rerun_recursive(&build_dir);

    // Write a version constant to OUT_DIR.  api.rs includes this file, which
    // forces api.rs to be recompiled (and include_dir! to re-embed the files)
    // whenever the dashboard hash changes.
    let ver = dir_hash(&build_dir);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("dashboard_ver.rs"),
        format!("const _DASHBOARD_VER: u64 = {ver}_u64;\n"))
        .expect("write dashboard_ver.rs");
}

fn emit_rerun_recursive(dir: &PathBuf) {
    println!("cargo:rerun-if-changed={}", dir.display());
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut paths: Vec<_> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() { emit_rerun_recursive(&path); }
            else { println!("cargo:rerun-if-changed={}", path.display()); }
        }
    }
}

fn dir_hash(dir: &PathBuf) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    hash_dir_inner(dir, &mut h);
    h.finish()
}

fn hash_dir_inner(dir: &PathBuf, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut paths: Vec<_> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            path.display().to_string().hash(h);
            if path.is_dir() { hash_dir_inner(&path, h); }
            else if let Ok(data) = std::fs::read(&path) { data.hash(h); }
        }
    }
}

const PLACEHOLDER: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>MacStats</title>
  <style>body{background:#0a0a0a;color:#4ade80;font-family:monospace;padding:3rem}</style>
</head>
<body>
  <h2>MacStats Dashboard</h2>
  <pre>cd dashboard &amp;&amp; npm install &amp;&amp; npm run build
cargo build --release &amp;&amp; macstats install</pre>
</body>
</html>
"#;
