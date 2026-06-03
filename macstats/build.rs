use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let build_dir = manifest.parent().unwrap().join("dashboard/build");

    // Create a minimal placeholder so include_dir! always has something to embed.
    if !build_dir.exists() {
        std::fs::create_dir_all(&build_dir).expect("create dashboard/build");
        std::fs::write(build_dir.join("index.html"), PLACEHOLDER).expect("write placeholder");
    }

    println!("cargo:rerun-if-changed=../dashboard/build");
}

const PLACEHOLDER: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>MacStats</title>
  <style>
    body { background:#0a0a0a; color:#4ade80; font-family:monospace; padding:3rem; }
    code { background:#111; border:1px solid #1e1e1e; padding:4px 10px; border-radius:4px; }
    a    { color:#38bdf8; }
  </style>
</head>
<body>
  <h2>MacStats Dashboard</h2>
  <p style="color:#888;margin-top:8px">Build the dashboard to see charts and analytics:</p>
  <pre style="margin-top:16px;background:#111;border:1px solid #1e1e1e;padding:16px;border-radius:6px">
cd dashboard
npm install
npm run build
cargo build --release</pre>
  <p style="margin-top:20px">The API is live: <a href="/api/stats">/api/stats</a></p>
</body>
</html>
"#;
