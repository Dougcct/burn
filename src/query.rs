//! Interpretador de consultas de busca avancadas do Burn.
//!
//! Suporta busca multi-termo estilo *Everything*, frases entre aspas e operadores
//! estruturados:
//! - `ext:pdf` ou `*.pdf` (filtra por extensao; aceita lista `ext:pdf,docx`)
//! - `drive:d` ou `d:` (filtra por unidade)
//! - `dir:` / `pasta:` (apenas pastas)
//! - `file:` / `arquivo:` (apenas arquivos)
//! - `path:financeiro` (filtra por trecho do caminho)
//! - `>10mb` / `<500kb` (filtra por tamanho minimo/maximo)
//! - `data:hoje`, `data:7d`, `data:30d`, `data:ano` (filtro de data)
//! - `conteudo:termo` ou `content:termo` (busca dentro do conteudo de arquivos de texto)

use crate::model::DateFilter;

/// Consulta ja analisada e normalizada pronta para o motor de busca.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedQuery {
    /// Termos textuais livres em minusculas (todos devem casar - logica AND).
    pub tokens: Vec<String>,
    /// Extensoes exigidas em minusculas sem ponto (logica OR entre si).
    pub extensions: Vec<String>,
    /// Unidades exigidas em maiusculo (logica OR entre si).
    pub drives: Vec<char>,
    /// Restringe resultados apenas a pastas.
    pub only_dirs: bool,
    /// Restringe resultados apenas a arquivos.
    pub only_files: bool,
    /// Tamanho minimo em bytes.
    pub min_size: Option<u64>,
    /// Tamanho maximo em bytes.
    pub max_size: Option<u64>,
    /// Trechos que devem constar no caminho completo (logica AND).
    pub path_tokens: Vec<String>,
    /// Filtro de data especificado diretamente na consulta (sobrescreve o filtro da barra).
    pub date_filter: Option<DateFilter>,
    /// Termo para busca dentro do conteudo dos arquivos de texto.
    pub content_query: Option<String>,
}

impl ParsedQuery {
    /// Analisa uma string digitada pelo usuario em um `ParsedQuery`.
    pub fn parse(input: &str) -> Self {
        let mut parsed = Self::default();
        for raw_token in split_respecting_quotes(input) {
            let trimmed = raw_token.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_lowercase();

            if let Some(rest) = lower.strip_prefix("ext:") {
                for ext in rest.split(',') {
                    let clean = ext.trim().trim_start_matches('.');
                    if !clean.is_empty() {
                        parsed.extensions.push(clean.to_string());
                    }
                }
                continue;
            }

            if let Some(rest) = lower.strip_prefix("*.") {
                let clean = rest.trim();
                if !clean.is_empty() {
                    parsed.extensions.push(clean.to_string());
                }
                continue;
            }

            if let Some(rest) = lower.strip_prefix("drive:") {
                if let Some(letter) = rest.chars().find(|c| c.is_ascii_alphabetic()) {
                    parsed.drives.push(letter.to_ascii_uppercase());
                }
                continue;
            }

            if lower.len() == 2 && lower.ends_with(':') {
                if let Some(letter) = lower.chars().next() {
                    if letter.is_ascii_alphabetic() {
                        parsed.drives.push(letter.to_ascii_uppercase());
                        continue;
                    }
                }
            }

            if lower == "dir:" || lower == "pasta:" || lower == "folder:" {
                parsed.only_dirs = true;
                continue;
            }

            if lower == "file:" || lower == "arquivo:" {
                parsed.only_files = true;
                continue;
            }

            if let Some(rest) = lower
                .strip_prefix("data:")
                .or_else(|| lower.strip_prefix("date:"))
            {
                if let Some(df) = parse_date_filter_literal(rest) {
                    parsed.date_filter = Some(df);
                    continue;
                }
            }

            if let Some(rest) = lower
                .strip_prefix("conteudo:")
                .or_else(|| lower.strip_prefix("conteúdo:"))
                .or_else(|| lower.strip_prefix("content:"))
                .or_else(|| lower.strip_prefix("grep:"))
            {
                let clean = rest.trim();
                if !clean.is_empty() {
                    parsed.content_query = Some(clean.to_string());
                }
                continue;
            }

            if let Some(rest) = lower
                .strip_prefix("path:")
                .or_else(|| lower.strip_prefix("caminho:"))
                .or_else(|| lower.strip_prefix("pasta:"))
            {
                let clean = rest.trim().replace('/', "\\");
                if !clean.is_empty() {
                    parsed.path_tokens.push(clean);
                }
                continue;
            }

            if let Some(rest) = lower.strip_prefix(">=").or_else(|| lower.strip_prefix('>')) {
                if let Some(bytes) = parse_size_literal(rest) {
                    parsed.min_size = Some(bytes);
                    continue;
                }
            }

            if let Some(rest) = lower.strip_prefix("<=").or_else(|| lower.strip_prefix('<')) {
                if let Some(bytes) = parse_size_literal(rest) {
                    parsed.max_size = Some(bytes);
                    continue;
                }
            }

            if lower.contains('\\') || lower.contains('/') {
                parsed.path_tokens.push(lower.replace('/', "\\"));
                continue;
            }

            parsed.tokens.push(lower);
        }

        parsed
    }

    /// Indica se nenhum termo ou operador foi informado na busca.
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
            && self.extensions.is_empty()
            && self.drives.is_empty()
            && !self.only_dirs
            && !self.only_files
            && self.min_size.is_none()
            && self.max_size.is_none()
            && self.path_tokens.is_empty()
            && self.date_filter.is_none()
            && self.content_query.is_none()
    }
}

fn parse_date_filter_literal(raw: &str) -> Option<DateFilter> {
    match raw.trim() {
        "hoje" | "today" | "1d" => Some(DateFilter::Today),
        "7d" | "semana" | "week" => Some(DateFilter::Last7Days),
        "30d" | "mes" | "mês" | "month" => Some(DateFilter::Last30Days),
        "ano" | "year" | "365d" => Some(DateFilter::ThisYear),
        "all" | "todas" | "qualquer" => Some(DateFilter::Any),
        _ => None,
    }
}

/// Divide a consulta por espacos preservando expressoes delimitadas por aspas duplas.
fn split_respecting_quotes(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Converte literais de tamanho como `10mb`, `500kb`, `1.5gb` ou `2048` para bytes.
pub fn parse_size_literal(raw: &str) -> Option<u64> {
    let s = raw.trim().to_lowercase().replace(',', ".");
    if s.is_empty() {
        return None;
    }

    let split_idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());

    let (num_part, unit_part) = s.split_at(split_idx);
    let value: f64 = num_part.parse().ok()?;
    if value < 0.0 || !value.is_finite() {
        return None;
    }

    let multiplier: f64 = match unit_part.trim() {
        "" | "b" => 1.0,
        "k" | "kb" => 1024.0,
        "m" | "mb" => 1024.0 * 1024.0,
        "g" | "gb" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };

    Some((value * multiplier) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combined_query_operators() {
        let q = ParsedQuery::parse(
            r#""relatorio anual" 2026 ext:pdf,docx d: >2mb <50mb file: data:7d conteudo:"select *""#,
        );
        assert_eq!(q.tokens, vec!["relatorio anual", "2026"]);
        assert_eq!(q.extensions, vec!["pdf", "docx"]);
        assert_eq!(q.drives, vec!['D']);
        assert_eq!(q.min_size, Some(2 * 1024 * 1024));
        assert_eq!(q.max_size, Some(50 * 1024 * 1024));
        assert!(q.only_files);
        assert!(!q.only_dirs);
        assert_eq!(q.date_filter, Some(DateFilter::Last7Days));
        assert_eq!(q.content_query.as_deref(), Some("select *"));
    }

    #[test]
    fn parses_wildcard_extension_and_path() {
        let q = ParsedQuery::parse("*.xlsx path:financeiro/2026 data:hoje");
        assert_eq!(q.extensions, vec!["xlsx"]);
        assert_eq!(q.path_tokens, vec!["financeiro\\2026"]);
        assert_eq!(q.date_filter, Some(DateFilter::Today));
    }

    #[test]
    fn parses_size_literals_with_comma() {
        assert_eq!(
            parse_size_literal("1,5mb"),
            Some((1.5 * 1024.0 * 1024.0) as u64)
        );
        assert_eq!(parse_size_literal("512b"), Some(512));
        assert_eq!(parse_size_literal("invalido"), None);
    }
}
