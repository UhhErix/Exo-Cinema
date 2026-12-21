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
    // The version as people read it: 0.x shows as "Beta 0.x".
    let parts: Vec<u32> = version
        .split(['.', '-', '+'])
        .take(3)
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    let beta = parts.first() == Some(&0) && parts.iter().skip(1).any(|p| *p > 0);
    let label = if beta {
        format!("Beta {version}")
    } else {
        version.clone()
    };
    println!("cargo:rustc-env=EXO_LABEL={label}");
    println!("cargo:rerun-if-env-changed=EXO_CINEMA_SETUP_TEST_ROOT");
    if let Ok(root) = std::env::var("EXO_CINEMA_SETUP_TEST_ROOT") {
        println!("cargo:rustc-env=EXO_SETUP_TEST_ROOT={root}");
    }
    embed_exe_resources(&[ExeResourceSpec {
        bin: "exo-cinema-setup",
        file_description: "Exo Cinema Setup",
        internal_name: "ExoSetup",
        original_filename: "ExoSetup.exe",
        manifest_name: "ExoCinema.Setup",
        dpi_aware: true,
    }]);
}
