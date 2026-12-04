//! Embeds the Windows icon, application manifest and version information into
//! `vexlore.exe`. On non-Windows hosts this script does nothing.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");

    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set_manifest_file("assets/app.manifest");
        resource.set("ProductName", "Vexlore");
        resource.set("FileDescription", "Vexlore file explorer");
        resource.set("CompanyName", "Vexlore contributors");
        resource.set("LegalCopyright", "Copyright (c) 2026 Vexlore contributors. MIT License.");
        resource.set("OriginalFilename", "vexlore.exe");
        resource.set("InternalName", "vexlore");
        resource
            .compile()
            .expect("failed to embed Windows resources (icon, manifest, version info)");
    }
}
