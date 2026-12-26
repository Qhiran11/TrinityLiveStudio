//! Build script Windows untuk menanamkan ikon dan metadata PE `VS_VERSION_INFO`
//! pada biner sidecar `trinity-tiktok-connector.exe` (ADR-003).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon.ico");

    #[cfg(target_os = "windows")]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../assets/app-icon.ico");
            res.set(
                "ProductName",
                "Trinity Live Studio Connector (Engineered by QHIRAN)",
            );
            res.set(
                "FileDescription",
                "Pure Rust TikTok LIVE Sidecar Connector Engine",
            );
            res.set("CompanyName", "QHIRAN Studio");
            res.set(
                "LegalCopyright",
                "Copyright (c) 2026 Muh. Qhiran. N (QHIRAN Studio). All rights reserved.",
            );
            res.set("OriginalFilename", "trinity-tiktok-connector.exe");
            res.set("InternalName", "trinity-tiktok-connector");

            if let Err(err) = res.compile() {
                eprintln!("Gagal menanamkan Windows resource pada connector sidecar: {err}");
                std::process::exit(1);
            }
        }
    }
}
