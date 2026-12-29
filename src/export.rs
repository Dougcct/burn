//! Exportacao da lista de resultados para arquivos CSV (compatível com Excel PT-BR) e TXT.

use crate::format::{format_size, format_timestamp};
use crate::model::{FileEntry, SearchMatch};
use chrono::Local;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// Formato de saida suportado na exportacao de resultados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// CSV com BOM UTF-8 e separador `;` (abre perfeitamente no Excel em portugues).
    Csv,
    /// Relatorio em texto puro com caminho completo, tamanho e data.
    Txt,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Txt => "txt",
        }
    }
}

/// Exporta os resultados atuais para a Area de Trabalho do usuario (ou pasta temporaria).
pub fn export_results(
    entries: &[FileEntry],
    matches: &[SearchMatch],
    query_label: &str,
    format: ExportFormat,
) -> Result<PathBuf, String> {
    let dir = default_export_dir();
    let timestamp = Local::now().format("%Y%m%d_%H%M%S");
    let filename = format!("burn_resultados_{timestamp}.{}", format.extension());
    let target = dir.join(filename);
    export_results_to_path(&target, entries, matches, query_label, format)?;
    Ok(target)
}

/// Exporta os resultados para um caminho especifico.
pub fn export_results_to_path(
    path: &Path,
    entries: &[FileEntry],
    matches: &[SearchMatch],
    query_label: &str,
    format: ExportFormat,
) -> Result<(), String> {
    let file =
        File::create(path).map_err(|e| format!("Falha ao criar arquivo de exportação: {e}"))?;
    let mut writer = BufWriter::new(file);

    match format {
        ExportFormat::Csv => {
            // BOM UTF-8 para garantir acentos corretos ao abrir direto no Microsoft Excel.
            writer
                .write_all(b"\xEF\xBB\xBF")
                .map_err(|e| format!("Erro de escrita CSV: {e}"))?;
            writeln!(
                writer,
                "Nome;Categoria;Extensão;Tamanho (Bytes);Tamanho Legível;Modificado;Unidade;Caminho Completo"
            )
            .map_err(|e| format!("Erro de escrita CSV: {e}"))?;

            for m in matches {
                if let Some(entry) = entries.get(m.entry_index) {
                    let size_label = if entry.is_dir {
                        "Pasta".to_string()
                    } else {
                        format_size(entry.size)
                    };
                    writeln!(
                        writer,
                        "{};{};{};{};{};{};{}:\\;{}",
                        csv_escape(&entry.name),
                        csv_escape(entry.category.label()),
                        csv_escape(&entry.ext_lower),
                        entry.size,
                        csv_escape(&size_label),
                        csv_escape(&format_timestamp(entry.modified_secs)),
                        entry.drive,
                        csv_escape(&entry.full_path()),
                    )
                    .map_err(|e| format!("Erro de escrita CSV: {e}"))?;
                }
            }
        }
        ExportFormat::Txt => {
            writeln!(
                writer,
                "BURN v{} - Exportação de Resultados ({})",
                env!("CARGO_PKG_VERSION"),
                Local::now().format("%d/%m/%Y %H:%M:%S")
            )
            .map_err(|e| format!("Erro de escrita TXT: {e}"))?;
            writeln!(
                writer,
                "Consulta: {}",
                if query_label.trim().is_empty() {
                    "(todos os itens)"
                } else {
                    query_label.trim()
                }
            )
            .map_err(|e| format!("Erro de escrita TXT: {e}"))?;
            writeln!(writer, "Total exportado: {}", matches.len())
                .map_err(|e| format!("Erro de escrita TXT: {e}"))?;
            writeln!(writer, "{}", "=".repeat(80))
                .map_err(|e| format!("Erro de escrita TXT: {e}"))?;

            for m in matches {
                if let Some(entry) = entries.get(m.entry_index) {
                    let size_label = if entry.is_dir {
                        "Pasta".to_string()
                    } else {
                        format_size(entry.size)
                    };
                    writeln!(
                        writer,
                        "[{}] {} | {} | {}",
                        entry.category.badge(),
                        entry.full_path(),
                        size_label,
                        format_timestamp(entry.modified_secs),
                    )
                    .map_err(|e| format!("Erro de escrita TXT: {e}"))?;
                }
            }
        }
    }

    writer
        .flush()
        .map_err(|e| format!("Falha ao finalizar gravação: {e}"))?;
    Ok(())
}

fn default_export_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let desktop = PathBuf::from(&profile).join("Desktop");
        if desktop.is_dir() {
            return desktop;
        }
        let docs = PathBuf::from(&profile).join("Documents");
        if docs.is_dir() {
            return docs;
        }
    }
    std::env::temp_dir()
}

fn csv_escape(field: &str) -> String {
    if field.contains(';') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;

    #[test]
    fn exports_csv_with_utf8_bom_and_proper_columns() {
        let entries = vec![FileEntry::from_parts(
            "Relatório;2026.pdf".into(),
            "D:\\Docs".into(),
            2048,
            1_766_900_000,
            false,
        )];
        let matches = vec![SearchMatch {
            entry_index: 0,
            score: 100,
        }];

        let csv_path = env::temp_dir().join("burn_test_export.csv");
        export_results_to_path(&csv_path, &entries, &matches, "relatorio", ExportFormat::Csv)
            .expect("falha ao exportar csv");
        let raw = fs::read(&csv_path).expect("falha ao ler csv");
        assert!(raw.starts_with(b"\xEF\xBB\xBF"));
        let text = String::from_utf8_lossy(&raw[3..]);
        assert!(text.contains("\"Relatório;2026.pdf\""));
        assert!(text.contains("D:\\Docs\\Relatório;2026.pdf"));
        let _ = fs::remove_file(&csv_path);
    }

    #[test]
    fn exports_txt_report() {
        let entries = vec![FileEntry::from_parts(
            "notas.txt".into(),
            "C:\\Temp".into(),
            512,
            1_766_900_000,
            false,
        )];
        let matches = vec![SearchMatch {
            entry_index: 0,
            score: 100,
        }];

        let txt_path = env::temp_dir().join("burn_test_export.txt");
        export_results_to_path(&txt_path, &entries, &matches, "notas", ExportFormat::Txt)
            .expect("falha ao exportar txt");
        let text = fs::read_to_string(&txt_path).expect("falha ao ler txt");
        assert!(text.contains("Consulta: notas"));
        assert!(text.contains("C:\\Temp\\notas.txt"));
        let _ = fs::remove_file(&txt_path);
    }
}
