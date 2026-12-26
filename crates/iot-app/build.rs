//! Build script Windows untuk menanamkan ikon aplikasi (`assets/app-icon.ico`)
//! dan metadata PE `VS_VERSION_INFO` milik **Muh. Qhiran. N (QHIRAN Studio)**
//! pada executable `trinity-live-studio.exe` (08-BRANDING-IP-AND-LICENSING.md Lapis 4).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon.ico");

    #[cfg(target_os = "windows")]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../assets/app-icon.ico");
            res.set("ProductName", "Trinity Live Studio (Engineered by QHIRAN)");
            res.set(
                "FileDescription",
                "Trinity Live Studio - Live Interactive Studio (Trinity Entertainment Agency Edition)",
            );
            res.set("CompanyName", "QHIRAN Studio");
            res.set(
                "LegalCopyright",
                "Copyright (c) 2026 Muh. Qhiran. N (QHIRAN Studio). All rights reserved.",
            );
            res.set("OriginalFilename", "trinity-live-studio.exe");
            res.set("InternalName", "trinity-live-studio");
            res.set(
                "Comments",
                "Original Creator & Lead Architect: Muh. Qhiran. N (QHIRAN Studio) | Custom Branded Build for Trinity Entertainment Agency",
            );

            if let Err(err) = res.compile() {
                eprintln!("Gagal menanamkan Windows resource (icon & VS_VERSION_INFO): {err}");
                std::process::exit(1);
            }
        }
    }
}
