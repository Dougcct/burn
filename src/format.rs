//! Utilitarios de formatacao amigavel (PT-BR) e leitura segura de previa de texto.

use chrono::{DateTime, Local};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Formata um tamanho em bytes para exibicao legivel (ex.: `14,2 MB`).
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB).replace('.', ",")
    } else if b >= GB {
        format!("{:.2} GB", b / GB).replace('.', ",")
    } else if b >= MB {
        format!("{:.1} MB", b / MB).replace('.', ",")
    } else if b >= KB {
        format!("{:.1} KB", b / KB).replace('.', ",")
    } else {
        format!("{bytes} B")
    }
}

/// Formata um timestamp UNIX para data/hora local no padrao `DD/MM/AAAA HH:MM`.
pub fn format_timestamp(unix_secs: i64) -> String {
    if unix_secs <= 0 {
        return "-".to_string();
    }
    match DateTime::from_timestamp(unix_secs, 0) {
        Some(utc) => {
            let local: DateTime<Local> = utc.with_timezone(&Local);
            local.format("%d/%m/%Y %H:%M").to_string()
        }
        None => "-".to_string(),
    }
}

/// Formata inteiros grandes com separador de milhar brasileiro (ex.: `125.430`).
pub fn format_count(n: usize) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(b as char);
    }
    out
}

/// Verifica se uma extensao em minusculas suporta pre-visualizacao instantanea de texto.
pub fn is_previewable_text(ext_lower: &str) -> bool {
    matches!(
        ext_lower,
        "txt"
            | "md"
            | "rs"
            | "toml"
            | "json"
            | "yaml"
            | "yml"
            | "xml"
            | "csv"
            | "tsv"
            | "log"
            | "ini"
            | "cfg"
            | "conf"
            | "sql"
            | "html"
            | "htm"
            | "css"
            | "js"
            | "ts"
            | "jsx"
            | "tsx"
            | "py"
            | "java"
            | "cs"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "ps1"
            | "bat"
            | "cmd"
            | "sh"
            | "env"
    )
}

/// Le com seguranca ate `max_bytes` do inicio de um arquivo de texto para previa no painel.
pub fn read_text_preview(path: &Path, max_bytes: usize) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Nao foi possivel ler o arquivo: {e}"))?;
    let mut buf = Vec::with_capacity(max_bytes.min(16_384));
    let mut limited = file.take(max_bytes as u64);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| format!("Erro ao ler conteudo: {e}"))?;

    // Evita exibir arquivos binarios disfarcados como texto.
    if buf.iter().take(512).any(|&b| b == 0) {
        return Err("Arquivo binario (previa de texto indisponivel).".to_string());
    }

    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if buf.len() >= max_bytes {
        text.push_str("\n\n... [previa truncada para manter desempenho instantaneo]");
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_in_pt_br() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1,5 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5,0 MB");
        assert_eq!(format_size(2 * 1024 * 1024 * 1024), "2,00 GB");
    }

    #[test]
    fn formats_counts_with_dots() {
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1_234), "1.234");
        assert_eq!(format_count(1_250_430), "1.250.430");
    }

    #[test]
    fn handles_zero_timestamp() {
        assert_eq!(format_timestamp(0), "-");
    }
}
