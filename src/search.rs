//! Motor de busca paralela, ranking de relevancia e calculo de destaque visual.
//!
//! Projetado para responder consultas em poucos milissegundos sobre centenas de
//! milhares de arquivos utilizando paralelismo automatico via `rayon` e alocacao
//! minima por item avaliado.

use crate::model::{DateFilter, FileCategory, FileEntry, SearchMatch, SortOrder};
use crate::query::ParsedQuery;
use rayon::prelude::*;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Limiar de entradas a partir do qual o motor ativa paralelismo com `rayon`.
const PARALLEL_THRESHOLD: usize = 15_000;

/// Opcoes de execucao de uma consulta.
#[derive(Debug, Clone)]
pub struct SearchOptions {
    /// Categoria selecionada nos chips rapidos (`FileCategory::All` nao restringe).
    pub category: FileCategory,
    /// Filtro de data selecionado na interface.
    pub date_filter: DateFilter,
    /// Timestamp UNIX de referencia para filtros de data.
    pub now_secs: i64,
    /// Unidades habilitadas na interface (se vazio, considera todas).
    pub enabled_drives: Vec<char>,
    /// Criterio de ordenacao dos resultados.
    pub sort: SortOrder,
    /// Limite maximo de resultados retornados para exibicao.
    pub max_results: usize,
}

impl Default for SearchOptions {
    fn default() -> Self {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self {
            category: FileCategory::All,
            date_filter: DateFilter::Any,
            now_secs,
            enabled_drives: Vec::new(),
            sort: SortOrder::ModifiedDesc,
            max_results: 2_500,
        }
    }
}

/// Resposta completa de uma execucao de busca.
#[derive(Debug, Clone)]
pub struct SearchResponse {
    /// Resultados ordenados e limitados a `max_results`.
    pub matches: Vec<SearchMatch>,
    /// Quantidade total de registros que atenderam aos criterios antes do corte.
    pub total_matched: usize,
    /// Tempo gasto na consulta em milissegundos.
    pub elapsed_ms: f64,
}

/// Executa a busca sobre o indice em memoria, escolhendo automaticamente entre
/// avaliacao sequencial (indices pequenos) e paralela (`rayon`).
pub fn execute_search(
    entries: &[FileEntry],
    query: &ParsedQuery,
    options: &SearchOptions,
) -> SearchResponse {
    let start = Instant::now();
    let effective_date_filter = query.date_filter.unwrap_or(options.date_filter);
    let min_modified = effective_date_filter.min_timestamp_secs(options.now_secs);

    let mut matches: Vec<SearchMatch> = if entries.len() >= PARALLEL_THRESHOLD {
        entries
            .par_iter()
            .enumerate()
            .filter_map(|(idx, entry)| {
                score_entry(entry, query, options, min_modified).map(|score| SearchMatch {
                    entry_index: idx,
                    score,
                })
            })
            .collect()
    } else {
        entries
            .iter()
            .enumerate()
            .filter_map(|(idx, entry)| {
                score_entry(entry, query, options, min_modified).map(|score| SearchMatch {
                    entry_index: idx,
                    score,
                })
            })
            .collect()
    };

    let total_matched = matches.len();

    match options.sort {
        SortOrder::ModifiedDesc => {
            matches.sort_unstable_by(|a, b| {
                entries[b.entry_index]
                    .modified_secs
                    .cmp(&entries[a.entry_index].modified_secs)
                    .then_with(|| b.score.cmp(&a.score))
            });
        }
        SortOrder::ModifiedAsc => {
            matches.sort_unstable_by(|a, b| {
                entries[a.entry_index]
                    .modified_secs
                    .cmp(&entries[b.entry_index].modified_secs)
                    .then_with(|| b.score.cmp(&a.score))
            });
        }
        SortOrder::TypeAsc => {
            matches.sort_unstable_by(|a, b| {
                let ea = &entries[a.entry_index];
                let eb = &entries[b.entry_index];
                ea.is_dir
                    .cmp(&eb.is_dir)
                    .reverse()
                    .then_with(|| ea.ext_lower.cmp(&eb.ext_lower))
                    .then_with(|| eb.modified_secs.cmp(&ea.modified_secs))
            });
        }
        SortOrder::TypeDesc => {
            matches.sort_unstable_by(|a, b| {
                let ea = &entries[a.entry_index];
                let eb = &entries[b.entry_index];
                ea.is_dir
                    .cmp(&eb.is_dir)
                    .then_with(|| eb.ext_lower.cmp(&ea.ext_lower))
                    .then_with(|| eb.modified_secs.cmp(&ea.modified_secs))
            });
        }
        SortOrder::NameAsc => {
            matches.sort_unstable_by(|a, b| {
                entries[a.entry_index]
                    .name_lower
                    .cmp(&entries[b.entry_index].name_lower)
            });
        }
        SortOrder::NameDesc => {
            matches.sort_unstable_by(|a, b| {
                entries[b.entry_index]
                    .name_lower
                    .cmp(&entries[a.entry_index].name_lower)
            });
        }
        SortOrder::PathAsc => {
            matches.sort_unstable_by(|a, b| {
                entries[a.entry_index]
                    .path_lower
                    .cmp(&entries[b.entry_index].path_lower)
            });
        }
        SortOrder::PathDesc => {
            matches.sort_unstable_by(|a, b| {
                entries[b.entry_index]
                    .path_lower
                    .cmp(&entries[a.entry_index].path_lower)
            });
        }
        SortOrder::SizeDesc => {
            matches.sort_unstable_by(|a, b| {
                entries[b.entry_index]
                    .size
                    .cmp(&entries[a.entry_index].size)
                    .then_with(|| b.score.cmp(&a.score))
            });
        }
        SortOrder::SizeAsc => {
            matches.sort_unstable_by(|a, b| {
                entries[a.entry_index]
                    .size
                    .cmp(&entries[b.entry_index].size)
                    .then_with(|| b.score.cmp(&a.score))
            });
        }
        SortOrder::Relevance => {
            matches.sort_unstable_by(|a, b| {
                b.score.cmp(&a.score).then_with(|| {
                    entries[a.entry_index]
                        .name_lower
                        .cmp(&entries[b.entry_index].name_lower)
                })
            });
        }
    }

    if matches.len() > options.max_results {
        matches.truncate(options.max_results);
    }

    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    SearchResponse {
        matches,
        total_matched,
        elapsed_ms,
    }
}

/// Avalia se um `FileEntry` satisfaz todos os filtros e calcula sua pontuacao.
fn score_entry(
    entry: &FileEntry,
    query: &ParsedQuery,
    options: &SearchOptions,
    min_modified: Option<i64>,
) -> Option<i64> {
    if !options.enabled_drives.is_empty()
        && entry.drive != '/'
        && !options.enabled_drives.contains(&entry.drive)
    {
        return None;
    }
    if options.category != FileCategory::All && entry.category != options.category {
        return None;
    }
    if let Some(min_ts) = min_modified {
        if entry.modified_secs < min_ts {
            return None;
        }
    }
    if query.only_dirs && !entry.is_dir {
        return None;
    }
    if query.only_files && entry.is_dir {
        return None;
    }
    if !query.drives.is_empty() && !query.drives.contains(&entry.drive) {
        return None;
    }
    if !query.extensions.is_empty() && !query.extensions.iter().any(|e| e == &entry.ext_lower) {
        return None;
    }
    if let Some(min) = query.min_size {
        if entry.is_dir || entry.size < min {
            return None;
        }
    }
    if let Some(max) = query.max_size {
        if entry.is_dir || entry.size > max {
            return None;
        }
    }
    for path_tok in &query.path_tokens {
        if !entry.path_lower.contains(path_tok.as_str()) {
            return None;
        }
    }

    if query.tokens.is_empty() {
        // Sem termos textuais: prioriza itens modificados mais recentemente.
        return Some(entry.modified_secs / 3600);
    }

    let mut total_score: i64 = 0;
    for token in &query.tokens {
        let token_score = score_token(entry, token)?;
        total_score += token_score;
    }

    // Desempate leve por data de modificacao recente e nomes mais curtos.
    total_score -= (entry.name.len() as i64).min(200);
    total_score += (entry.modified_secs / 86_400).clamp(-10_000, 30_000) / 100;

    Some(total_score)
}

/// Calcula a relevancia de um unico termo de consulta contra o arquivo.
fn score_token(entry: &FileEntry, token: &str) -> Option<i64> {
    let name = entry.name_lower.as_str();

    if name == token {
        return Some(10_000);
    }

    if let Some((stem, _)) = name.rsplit_once('.') {
        if stem == token {
            return Some(8_500);
        }
    }

    if name.starts_with(token) {
        return Some(5_000 - (name.len() as i64 - token.len() as i64).min(300));
    }

    if let Some(pos) = name.find(token) {
        let boundary_bonus = if is_word_boundary(name, pos) {
            1_200
        } else {
            0
        };
        let position_penalty = (pos as i64 * 12).min(600);
        return Some(2_400 + boundary_bonus - position_penalty);
    }

    if entry.path_lower.contains(token) {
        return Some(750);
    }

    // Busca difusa (subsequencia) no nome do arquivo para consultas com >= 2 caracteres.
    if token.chars().count() >= 2 {
        if let Some(fuzzy_score) = fuzzy_subsequence_score(name, token) {
            return Some(fuzzy_score);
        }
    }

    None
}

/// Verifica se o byte `pos` esta logo apos um separador de palavras (`_`, `-`, ` `, `.`).
fn is_word_boundary(text: &str, byte_pos: usize) -> bool {
    if byte_pos == 0 {
        return true;
    }
    text[..byte_pos]
        .chars()
        .next_back()
        .map(|c| matches!(c, '_' | '-' | ' ' | '.' | '(' | '['))
        .unwrap_or(false)
}

/// Avalia se `pattern` e uma subsequencia de `haystack`, premiando caracteres contiguos.
fn fuzzy_subsequence_score(haystack: &str, pattern: &str) -> Option<i64> {
    let mut pat_chars = pattern.chars();
    let mut target = pat_chars.next()?;
    let mut score: i64 = 350;
    let mut last_match_idx: Option<usize> = None;
    let mut consecutive = 0i64;

    for (idx, ch) in haystack.chars().enumerate() {
        if ch == target {
            if let Some(prev) = last_match_idx {
                if idx == prev + 1 {
                    consecutive += 1;
                    score += 45 + consecutive * 10;
                } else {
                    consecutive = 0;
                    score -= ((idx - prev) as i64 * 4).min(60);
                }
            }
            last_match_idx = Some(idx);

            match pat_chars.next() {
                Some(next) => target = next,
                None => return Some(score.max(50)),
            }
        }
    }

    None
}

/// Calcula uma mascara booleana 100% segura para Unicode indicando quais caracteres
/// de `text` correspondem aos termos pesquisados, para destaque visual imediato.
///
/// Cada indice do `Vec<bool>` corresponde exatamente ao indice do caractere em `text.chars()`.
pub fn compute_highlight_mask(text: &str, tokens: &[String]) -> Vec<bool> {
    let orig_chars: Vec<char> = text.chars().collect();
    let mut mask = vec![false; orig_chars.len()];
    if orig_chars.is_empty() || tokens.is_empty() {
        return mask;
    }

    // Mapeia cada caractere original para 1 caractere em minuscula mantendo indice 1:1.
    let lower_chars: Vec<char> = orig_chars
        .iter()
        .map(|&c| c.to_lowercase().next().unwrap_or(c))
        .collect();

    for token in tokens {
        let tok_chars: Vec<char> = token.chars().collect();
        if tok_chars.is_empty() {
            continue;
        }

        // 1. Tenta destacar todas as ocorrencias contiguas (substring exata).
        let mut found_contiguous = false;
        if tok_chars.len() <= lower_chars.len() {
            for start in 0..=(lower_chars.len() - tok_chars.len()) {
                if lower_chars[start..start + tok_chars.len()] == tok_chars[..] {
                    for slot in &mut mask[start..start + tok_chars.len()] {
                        *slot = true;
                    }
                    found_contiguous = true;
                }
            }
        }

        // 2. Fallback: destaca caracteres da subsequencia difusa.
        if !found_contiguous && tok_chars.len() >= 2 {
            let mut matched_positions = Vec::with_capacity(tok_chars.len());
            let mut ti = 0;
            for (ci, &ch) in lower_chars.iter().enumerate() {
                if ch == tok_chars[ti] {
                    matched_positions.push(ci);
                    ti += 1;
                    if ti == tok_chars.len() {
                        break;
                    }
                }
            }
            if ti == tok_chars.len() {
                for pos in matched_positions {
                    mask[pos] = true;
                }
            }
        }
    }

    mask
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entries() -> Vec<FileEntry> {
        vec![
            FileEntry::from_parts(
                "relatorio.pdf".into(),
                "D:\\Documentos".into(),
                500_000,
                1_766_900_000,
                false,
            ),
            FileEntry::from_parts(
                "relatorio_financeiro_2026.xlsx".into(),
                "D:\\Financeiro".into(),
                2_500_000,
                1_766_950_000,
                false,
            ),
            FileEntry::from_parts(
                "backup_relatorio_antigo.zip".into(),
                "C:\\Backups".into(),
                15_000_000,
                1_760_000_000,
                false,
            ),
            FileEntry::from_parts(
                "Orçamento_Ações_2026.docx".into(),
                "C:\\Users\\Equipe".into(),
                80_000,
                1_766_990_000,
                false,
            ),
        ]
    }

    #[test]
    fn ranks_exact_stem_and_prefix_above_substring() {
        let entries = sample_entries();
        let query = ParsedQuery::parse("relatorio");
        let opts = SearchOptions {
            sort: SortOrder::Relevance,
            ..Default::default()
        };
        let resp = execute_search(&entries, &query, &opts);

        assert_eq!(resp.total_matched, 3);
        assert_eq!(entries[resp.matches[0].entry_index].name, "relatorio.pdf");
        assert_eq!(
            entries[resp.matches[1].entry_index].name,
            "relatorio_financeiro_2026.xlsx"
        );
        assert_eq!(
            entries[resp.matches[2].entry_index].name,
            "backup_relatorio_antigo.zip"
        );
    }

    #[test]
    fn defaults_to_most_recently_modified_and_sorts_by_type_path_size() {
        let entries = sample_entries();
        let empty = ParsedQuery::parse("");

        // Padrão: mais recentes primeiro
        let default_resp = execute_search(&entries, &empty, &SearchOptions::default());
        assert_eq!(
            entries[default_resp.matches[0].entry_index].name,
            "Orçamento_Ações_2026.docx"
        );

        // Por tipo (extensão A-Z): docx -> pdf -> xlsx -> zip
        let by_type = execute_search(
            &entries,
            &empty,
            &SearchOptions {
                sort: SortOrder::TypeAsc,
                ..Default::default()
            },
        );
        assert_eq!(entries[by_type.matches[0].entry_index].ext_lower, "docx");
        assert_eq!(entries[by_type.matches[3].entry_index].ext_lower, "zip");

        // Por caminho (A-Z): C:\Backups primeiro
        let by_path = execute_search(
            &entries,
            &empty,
            &SearchOptions {
                sort: SortOrder::PathAsc,
                ..Default::default()
            },
        );
        assert_eq!(entries[by_path.matches[0].entry_index].dir, "C:\\Backups");

        // Por tamanho crescente: 80 KB primeiro
        let by_size_asc = execute_search(
            &entries,
            &empty,
            &SearchOptions {
                sort: SortOrder::SizeAsc,
                ..Default::default()
            },
        );
        assert_eq!(entries[by_size_asc.matches[0].entry_index].size, 80_000);
    }

    #[test]
    fn filters_by_extension_drive_and_size() {
        let entries = sample_entries();
        let query = ParsedQuery::parse("relatorio d: ext:xlsx >1mb");
        let resp = execute_search(&entries, &query, &SearchOptions::default());

        assert_eq!(resp.total_matched, 1);
        assert_eq!(
            entries[resp.matches[0].entry_index].name,
            "relatorio_financeiro_2026.xlsx"
        );
    }

    #[test]
    fn filters_by_date_range() {
        let entries = sample_entries();
        let query = ParsedQuery::parse("relatorio data:7d");
        let opts = SearchOptions {
            now_secs: 1_767_000_000,
            ..Default::default()
        };
        let resp = execute_search(&entries, &query, &opts);
        // backup_relatorio_antigo.zip (1_760_000_000) deve ser excluido
        assert_eq!(resp.total_matched, 2);
    }

    #[test]
    fn highlight_mask_handles_portuguese_accents_safely() {
        let text = "Orçamento_Ações_2026.docx";
        let tokens = vec!["ações".to_string(), "2026".to_string()];
        let mask = compute_highlight_mask(text, &tokens);

        assert_eq!(mask.len(), text.chars().count());
        let highlighted: String = text
            .chars()
            .zip(mask.iter())
            .filter_map(|(c, &on)| on.then_some(c))
            .collect();
        assert_eq!(highlighted, "Ações2026");
    }

    #[test]
    fn fuzzy_subsequence_matches_and_highlights() {
        let entries = sample_entries();
        let query = ParsedQuery::parse("rf26");
        let resp = execute_search(&entries, &query, &SearchOptions::default());

        assert_eq!(resp.total_matched, 1);
        assert_eq!(
            entries[resp.matches[0].entry_index].name,
            "relatorio_financeiro_2026.xlsx"
        );
    }
}
