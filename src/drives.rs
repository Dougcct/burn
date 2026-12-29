//! Deteccao automatica de unidades logicas no Windows via Win32 API.
//!
//! Utiliza `GetLogicalDrives` e `GetDriveTypeW` da crate `windows-sys` para
//! listar todas as unidades ativas (`A:\` a `Z:\`) e classificar automaticamente
//! discos locais, removiveis e unidades de rede.

use crate::model::{DriveInfo, DriveKind};

/// Detecta todas as unidades disponiveis no sistema.
///
/// Quando `include_network` for `true`, unidades de rede mapeadas (ex.: `U:\`)
/// tambem iniciam habilitadas automaticamente.
pub fn detect_drives(include_network: bool) -> Vec<DriveInfo> {
    detect_drives_platform(include_network)
}

#[cfg(target_os = "windows")]
fn detect_drives_platform(include_network: bool) -> Vec<DriveInfo> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    use windows_sys::Win32::System::WindowsProgramming::{
        DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
    };

    let mut drives = Vec::new();
    // SAFETY: GetLogicalDrives nao recebe ponteiros e retorna apenas uma mascara de bits.
    let bitmask = unsafe { GetLogicalDrives() };
    if bitmask == 0 {
        return drives;
    }

    for bit in 0..26u8 {
        if (bitmask & (1 << bit)) == 0 {
            continue;
        }
        let letter = (b'A' + bit) as char;
        let root = format!("{letter}:\\");
        let wide_root: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();

        // SAFETY: `wide_root` e uma string UTF-16 terminada em NUL valida durante a chamada.
        let raw_type = unsafe { GetDriveTypeW(wide_root.as_ptr()) };
        let kind = match raw_type {
            DRIVE_FIXED => DriveKind::Fixed,
            DRIVE_REMOVABLE => DriveKind::Removable,
            DRIVE_REMOTE => DriveKind::Network,
            DRIVE_CDROM => DriveKind::CdRom,
            DRIVE_RAMDISK => DriveKind::RamDisk,
            _ => DriveKind::Unknown,
        };

        let enabled = kind.is_default_enabled() || (include_network && kind == DriveKind::Network);

        drives.push(DriveInfo {
            letter,
            root,
            kind,
            enabled,
        });
    }

    drives
}

#[cfg(not(target_os = "windows"))]
fn detect_drives_platform(_include_network: bool) -> Vec<DriveInfo> {
    vec![DriveInfo {
        letter: '/',
        root: "/".to_string(),
        kind: DriveKind::Fixed,
        enabled: true,
    }]
}
