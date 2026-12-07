fn main() {
    println!("cargo:rerun-if-changed=THIRD-PARTY-LICENSES.md");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("third-party.md");
    let text = std::fs::read_to_string("THIRD-PARTY-LICENSES.md").unwrap_or_else(|_| {
        "Third-party license notices are generated at packaging time (`cargo xtask license generate`).".to_string()
    });
    std::fs::write(out, text).unwrap();
}
