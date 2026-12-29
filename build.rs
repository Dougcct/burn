//! Script de build do Burn.
//!
//! Em toolchains Windows GNU autocontidas (`x86_64-pc-windows-gnu` sem MSYS2),
//! a biblioteca de importacao `libshlwapi.a` exigida pela dependencia transitiva
//! `webbrowser` pode nao estar presente no diretorio `self-contained`. Este
//! script disponibiliza exclusivamente `shlwapi.dll` no `OUT_DIR` para o linker
//! sem sombrear nenhuma outra biblioteca do runtime.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_os == "windows" && target_env == "gnu" {
        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let sys_root =
                std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
            let src = std::path::Path::new(&sys_root)
                .join("System32")
                .join("shlwapi.dll");
            let dst_dir = std::path::Path::new(&out_dir).join("shlwapi_link");
            let dst = dst_dir.join("shlwapi.dll");

            if src.exists() && std::fs::create_dir_all(&dst_dir).is_ok() {
                let _ = std::fs::copy(&src, &dst);
                println!("cargo:rustc-link-search=native={}", dst_dir.display());
            }
        }
    }
}
