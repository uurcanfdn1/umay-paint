fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/umay-paint.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winres::WindowsResource::new();
        // Some installations have the SDK but no registry entry exposing rc.exe.
        if let Ok(program_files) = std::env::var("ProgramFiles(x86)") {
            let sdk_bin = std::path::Path::new(&program_files)
                .join("Windows Kits").join("10").join("bin");
            if let Ok(versions) = std::fs::read_dir(sdk_bin) {
                let mut candidates: Vec<_> = versions.filter_map(Result::ok)
                    .map(|item| item.path().join("x64"))
                    .filter(|dir| dir.join("rc.exe").is_file()).collect();
                candidates.sort();
                if let Some(dir) = candidates.pop() {
                    resource.set_toolkit_path(dir.to_string_lossy().as_ref());
                }
            }
        }
        resource
            .set("ProductName", "Paint")
            .set("FileDescription", "Paint")
            .set("FileVersion", "0.1.3")
            .set("ProductVersion", "0.1.3")
            .set("OriginalFilename", "Paint.exe")
            .set_icon("assets/umay-paint.ico")
            .compile()
            .expect("Paint Windows icon resource compilation failed");
    }
}
