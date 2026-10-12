use std::fs;
use std::path::Path;

fn main() {
    let dir = Path::new("data/tests");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(dir)
        .map(|entries| entries.map(|e| e.unwrap().path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.extension().is_some_and(|e| e == "json"));
    files.sort();
    let entries: Vec<String> = files
        .iter()
        .map(|path| {
            let slug = path.file_stem().unwrap().to_str().unwrap();
            assert!(
                slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "{} is not named <slug>.json",
                path.display()
            );
            println!("cargo:rerun-if-changed={}", path.display());
            format!("\"{slug}\":{}", fs::read_to_string(path).unwrap().trim())
        })
        .collect();
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("tests.json");
    fs::write(out, format!("{{{}}}", entries.join(","))).unwrap();
}
