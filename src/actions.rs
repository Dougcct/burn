//! Acoes nativas do Shell do Windows (abrir arquivo, revelar no Explorer,
//! abrir pasta pai, abrir no VS Code e abrir Terminal na pasta).

#[cfg(target_os = "windows")]
use std::path::Path;
#[cfg(target_os = "windows")]
use std::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Abre o arquivo ou pasta utilizando o aplicativo padrao associado no Windows.
pub fn open_file(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/C", "start", "", path])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Falha ao abrir '{path}': {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Abertura nativa disponível apenas no Windows.".to_string())
    }
}

/// Abre o Windows Explorer com o arquivo ou pasta ja selecionado e destacado.
pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let sanitized = path.replace('"', "");
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{sanitized}\""))
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Falha ao abrir no Explorer '{path}': {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Windows Explorer disponível apenas no Windows.".to_string())
    }
}

/// Abre diretamente o diretorio pai de um arquivo no Windows Explorer.
pub fn open_parent_folder(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let parent = Path::new(path)
            .parent()
            .and_then(|p| p.to_str())
            .unwrap_or(path);
        Command::new("explorer.exe")
            .arg(parent)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Falha ao abrir pasta '{parent}': {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Windows Explorer disponível apenas no Windows.".to_string())
    }
}

/// Abre o arquivo ou pasta diretamente no Visual Studio Code (`code`).
pub fn open_in_vscode(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/C", "code", path])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Não foi possível abrir no VS Code: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Abertura no VS Code disponível apenas no Windows.".to_string())
    }
}

/// Abre o Windows Terminal (ou PowerShell como fallback) no diretorio informado.
pub fn open_terminal_in_dir(path: &str, is_dir: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let target_dir = if is_dir {
            path
        } else {
            Path::new(path)
                .parent()
                .and_then(|p| p.to_str())
                .unwrap_or(path)
        };

        if Command::new("wt.exe")
            .args(["-d", target_dir])
            .spawn()
            .is_ok()
        {
            return Ok(());
        }

        let escaped = target_dir.replace('\'', "''");
        Command::new("powershell.exe")
            .args([
                "-NoExit",
                "-Command",
                &format!("Set-Location -LiteralPath '{escaped}'"),
            ])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Não foi possível abrir o Terminal em '{target_dir}': {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (path, is_dir);
        Err("Terminal nativo disponível apenas no Windows.".to_string())
    }
}
