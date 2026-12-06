use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .expect("failed to read templates directory")
        .map(|res| res.expect("failed to read directory entry").path())
        .collect();
    entries.sort();

    for path in entries {
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file() {
            println!("cargo:rerun-if-changed={}", path.display());
            let rel = path
                .strip_prefix(root)
                .expect("template path must be under manifest dir")
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let templates_dir = manifest_dir.join("templates");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest_path = out_dir.join("embedded_templates.rs");

    let mut files = Vec::new();
    collect_files(&manifest_dir, &templates_dir, &mut files);

    let mut out = fs::File::create(&dest_path).expect("failed to create embedded_templates.rs");
    writeln!(
        out,
        "pub(crate) const EMBEDDED_TEMPLATES: &[(&str, &[u8])] = &["
    )
    .unwrap();
    for rel in files {
        writeln!(
            out,
            "    ({rel:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{rel}\"))),"
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
}
