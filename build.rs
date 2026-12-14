fn main() {
    // include_dir! expands at compile time and needs the built frontend. Give
    // a clear message instead of a cryptic macro error when it is missing.
    if std::env::var_os("CARGO_FEATURE_EMBED_FRONTEND").is_some() {
        let root = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
        let index = std::path::Path::new(&root)
            .join("frontend")
            .join("dist")
            .join("index.html");
        if !index.is_file() {
            panic!(
                "embed-frontend requires a built frontend (missing {}).\nRun: cd frontend && bun install && bun run build",
                index.display()
            );
        }
        println!("cargo:rerun-if-changed=frontend/dist");
    }
}
