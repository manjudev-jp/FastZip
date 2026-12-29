fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_winres::WindowsResource::new()
        .set_icon("icons/icon.ico")
        .set("ProductName", "FastZip")
        .set("FileDescription", "FastZip")
        .set("ProductVersion", env!("CARGO_PKG_VERSION"))
        .set_manifest(include_str!("native/app.manifest"))
        .append_rc_content(include_str!("native/options.rc"))
        .compile()
        .unwrap();
    cc::Build::new()
        .cpp(true)
        .file("native/ui.cpp")
        .flag("/std:c++17")
        .flag("/utf-8")
        .flag("/EHsc")
        .compile("desktop");
    for lib in [
        "comctl32",
        "comdlg32",
        "shell32",
        "shlwapi",
        "dwmapi",
        "ole32",
        "oleaut32",
        "uuid",
        "gdiplus",
        "dwrite",
        "gdi32",
        "user32",
        "advapi32",
        "uxtheme",
        "windowscodecs",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
