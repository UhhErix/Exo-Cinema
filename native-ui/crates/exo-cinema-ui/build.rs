include!("../../build_res.rs");

fn main() {
    embed_exe_resources(&[ExeResourceSpec {
        bin: "exo-cinema-ui",
        file_description: "Exo Cinema UI",
        internal_name: "exo-cinema-ui",
        original_filename: "exo-cinema-ui.exe",
        manifest_name: "Exo.Cinema.UI",
        dpi_aware: true,
    }]);
}
