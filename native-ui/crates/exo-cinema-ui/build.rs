include!("../../build_res.rs");

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let version_path = manifest.join("../../../VERSION");
    println!("cargo:rerun-if-changed={}", version_path.display());
    let version = std::fs::read_to_string(&version_path)
        .unwrap_or_else(|_| "0.0.0".into())
        .trim()
        .to_string();
    let version = if version.is_empty() {
        "0.0.0".to_string()
    } else {
        version
    };
    println!("cargo:rustc-env=EXO_VERSION={version}");
    embed_exe_resources(&[ExeResourceSpec {
        bin: "exo-cinema-ui",
        file_description: "Exo Cinema UI",
        internal_name: "exo-cinema-ui",
        original_filename: "exo-cinema-ui.exe",
        manifest_name: "Exo.Cinema.UI",
        dpi_aware: true,
    }]);
}
