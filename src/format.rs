//! Utilitarios de formatacao amigavel (PT-BR) e leitura segura de previas (texto e imagem).

use chrono::{DateTime, Local};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// Miniatura RGBA decodificada em memoria para exibicao no painel Inspector.
#[derive(Debug, Clone)]
pub struct LoadedImagePreview {
    /// Largura da miniatura redimensionada.
    pub width: usize,
    /// Altura da miniatura redimensionada.
    pub height: usize,
    /// Largura original do arquivo de imagem.
    pub orig_width: u32,
    /// Altura original do arquivo de imagem.
    pub orig_height: u32,
    /// Pixels em formato RGBA8.
    pub rgba: Vec<u8>,
}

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

/// Verifica se uma extensao em minusculas suporta pre-visualizacao visual de imagem.
pub fn is_previewable_image(ext_lower: &str) -> bool {
    matches!(
        ext_lower,
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico"
    )
}

/// Le com seguranca ate `max_bytes` do inicio de um arquivo de texto para previa no painel.
pub fn read_text_preview(path: &Path, max_bytes: usize) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Não foi possível ler o arquivo: {e}"))?;
    let mut buf = Vec::with_capacity(max_bytes.min(16_384));
    let mut limited = file.take(max_bytes as u64);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| format!("Erro ao ler conteúdo: {e}"))?;

    // Evita exibir arquivos binarios disfarcados como texto.
    if buf.iter().take(512).any(|&b| b == 0) {
        return Err("Arquivo binário (prévia de texto indisponível).".to_string());
    }

    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if buf.len() >= max_bytes {
        text.push_str("\n\n... [prévia truncada para manter desempenho instantâneo]");
    }
    Ok(text)
}

/// Decodifica uma imagem de forma segura e redimensiona para miniatura leve (`max_dim`).
pub fn load_image_preview(
    path: &Path,
    max_file_bytes: u64,
    max_dim: u32,
) -> Result<LoadedImagePreview, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Erro ao acessar imagem: {e}"))?;
    if meta.len() > max_file_bytes {
        return Err(format!(
            "Imagem muito grande para prévia ({} > {}).",
            format_size(meta.len()),
            format_size(max_file_bytes)
        ));
    }

    let img = image::open(path).map_err(|e| format!("Não foi possível decodificar a imagem: {e}"))?;
    let orig_width = img.width();
    let orig_height = img.height();

    let thumb = if orig_width > max_dim || orig_height > max_dim {
        img.thumbnail(max_dim, max_dim)
    } else {
        img
    };

    let rgba_img = thumb.to_rgba8();
    let (w, h) = rgba_img.dimensions();

    Ok(LoadedImagePreview {
        width: w as usize,
        height: h as usize,
        orig_width,
        orig_height,
        rgba: rgba_img.into_raw(),
    })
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

    #[test]
    fn detects_previewable_images() {
        assert!(is_previewable_image("png"));
        assert!(is_previewable_image("jpg"));
        assert!(is_previewable_image("webp"));
        assert!(!is_previewable_image("pdf"));
    }
}
