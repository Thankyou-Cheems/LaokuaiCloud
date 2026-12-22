fn main() {
    let base = std::path::Path::new("../../.local/packages/speexdsp-1.2.1");
    let mut lib = cc::Build::new();
    lib.include(base.join("win32"))
        .include(base.join("include"))
        .include(base.join("libspeexdsp"))
        .define("HAVE_CONFIG_H", None)
        .define("_CRT_SECURE_NO_WARNINGS", None)
        .warnings(false);
    for unit in ["mdf", "preprocess", "fftwrap", "smallft", "filterbank"] {
        lib.file(base.join(format!("libspeexdsp/{unit}.c")));
    }
    lib.compile("speexdsp");
    tauri_build::build()
}
