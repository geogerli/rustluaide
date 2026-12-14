use std::path::Path;

fn main() {
    // `include_dir!` requires frontend/dist to exist at compile time. Create a
    // placeholder when the frontend has not been built yet, so `cargo check`
    // and `cargo build` still work. `build.sh` builds the real frontend first.
    let dist = Path::new("frontend/dist");
    let index = dist.join("index.html");
    if !index.is_file() {
        let _ = std::fs::create_dir_all(dist);
        let placeholder = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>LuaIDE</title></head>
<body style="font-family: sans-serif; background:#1e1f22; color:#dfe1e5; padding:40px">
<h1>Frontend not built</h1>
<p>Run <code>./build.sh</code> (or <code>cd frontend &amp;&amp; bun install &amp;&amp; bun run build</code> and rebuild the backend).</p>
</body></html>
"#;
        let _ = std::fs::write(index, placeholder);
        println!("cargo:warning=frontend/dist 不存在，已生成占位页面；生产构建请使用 ./build.sh");
    }
    println!("cargo:rerun-if-changed=frontend/dist");
}
