//! Modelos de dados centrais do aplicativo Burn.
//!
//! Define as estruturas leves otimizadas para armazenamento em memoria de
//! centenas de milhares de arquivos e pastas indexados no Windows.

use chrono::{Datelike, Local, TimeZone};
use serde::{Deserialize, Serialize};

/// Categorias visuais e de filtragem rapida de arquivos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileCategory {
    /// Todos os itens (usado apenas como opcao de filtro).
    All,
    /// Diretorios / pastas.
    Folder,
    /// Documentos de texto, PDFs e apresentacoes.
    Document,
    /// Planilhas e dados tabulares.
    Spreadsheet,
    /// Imagens e graficos vetoriais.
    Image,
    /// Videos.
    Video,
    /// Arquivos de audio.
    Audio,
    /// Codigo-fonte, configuracoes e scripts.
    Code,
    /// Executaveis e instaladores do Windows.
    Executable,
    /// Arquivos compactados.
    Archive,
    /// Outros tipos de arquivo.
    Other,
}

impl FileCategory {
    /// Classifica um item com base na extensao em minusculas e se e pasta.
    pub fn from_extension(ext_lower: &str, is_dir: bool) -> Self {
        if is_dir {
            return Self::Folder;
        }
        match ext_lower {
            "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "ppt" | "pptx" | "odp"
            | "epub" => Self::Document,
            "xls" | "xlsx" | "xlsm" | "ods" | "csv" | "tsv" => Self::Spreadsheet,
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff"
            | "heic" | "psd" => Self::Image,
            "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" => Self::Video,
            "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" | "wma" | "opus" => Self::Audio,
            "rs" | "toml" | "json" | "yaml" | "yml" | "xml" | "html" | "htm" | "css" | "scss"
            | "js" | "jsx" | "ts" | "tsx" | "py" | "java" | "kt" | "cs" | "c" | "cpp" | "h"
            | "hpp" | "go" | "rb" | "php" | "sql" | "sh" | "ps1" | "bat" | "cmd" | "ini"
            | "cfg" | "conf" | "env" | "log" => Self::Code,
            "exe" | "msi" | "msix" | "dll" | "sys" | "lnk" | "appx" => Self::Executable,
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "cab" => Self::Archive,
            _ => Self::Other,
        }
    }

    /// Rotulo amigavel em portugues (PT-BR) para exibicao na interface.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todos",
            Self::Folder => "Pastas",
            Self::Document => "Documentos",
            Self::Spreadsheet => "Planilhas",
            Self::Image => "Imagens",
            Self::Video => "Vídeos",
            Self::Audio => "Áudio",
            Self::Code => "Código",
            Self::Executable => "Executáveis",
            Self::Archive => "Compactados",
            Self::Other => "Outros",
        }
    }

    /// Etiqueta curta (badge) exibida ao lado de cada resultado para visibilidade rapida.
    pub fn badge(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Folder => "DIR",
            Self::Document => "DOC",
            Self::Spreadsheet => "XLS",
            Self::Image => "IMG",
            Self::Video => "VID",
            Self::Audio => "AUD",
            Self::Code => "COD",
            Self::Executable => "EXE",
            Self::Archive => "ZIP",
            Self::Other => "ARQ",
        }
    }

    /// Lista ordenada de categorias exibidas nos chips de filtro rapido.
    pub fn filter_chips() -> &'static [Self] {
        &[
            Self::All,
            Self::Folder,
            Self::Document,
            Self::Spreadsheet,
            Self::Image,
            Self::Video,
            Self::Audio,
            Self::Code,
            Self::Executable,
            Self::Archive,
        ]
    }
}

/// Filtro rapido por data da ultima modificacao do arquivo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFilter {
    /// Qualquer data (sem restricao).
    #[default]
    Any,
    /// Modificados hoje (desde 00:00 no horario local).
    Today,
    /// Modificados nos ultimos 7 dias.
    Last7Days,
    /// Modificados nos ultimos 30 dias.
    Last30Days,
    /// Modificados no ano corrente.
    ThisYear,
}

impl DateFilter {
    /// Rotulo amigavel em portugues (PT-BR).
    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Qualquer data",
            Self::Today => "Hoje",
            Self::Last7Days => "Últimos 7 dias",
            Self::Last30Days => "Últimos 30 dias",
            Self::ThisYear => "Este ano",
        }
    }

    /// Lista completa de filtros de data disponiveis na interface.
    pub fn all() -> &'static [Self] {
        &[
            Self::Any,
            Self::Today,
            Self::Last7Days,
            Self::Last30Days,
            Self::ThisYear,
        ]
    }

    /// Calcula o timestamp UNIX minimo aceito para o filtro relativo a `now_secs`.
    pub fn min_timestamp_secs(self, now_secs: i64) -> Option<i64> {
        match self {
            Self::Any => None,
            Self::Today => {
                let dt = Local.timestamp_opt(now_secs, 0).single()?;
                let start = Local
                    .with_ymd_and_hms(dt.year(), dt.month(), dt.day(), 0, 0, 0)
                    .earliest()?;
                Some(start.timestamp())
            }
            Self::Last7Days => Some(now_secs.saturating_sub(7 * 86_400)),
            Self::Last30Days => Some(now_secs.saturating_sub(30 * 86_400)),
            Self::ThisYear => {
                let dt = Local.timestamp_opt(now_secs, 0).single()?;
                let start = Local
                    .with_ymd_and_hms(dt.year(), 1, 1, 0, 0, 0)
                    .earliest()?;
                Some(start.timestamp())
            }
        }
    }
}

/// Modo de exibicao dos resultados na area principal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    /// Lista detalhada em 2 linhas por item (nome destacado + caminho + acoes inline).
    #[default]
    Detailed,
    /// Tabela compacta em 1 linha com colunas alinhadas (Tipo | Nome | Caminho | Tamanho | Data).
    CompactTable,
}

impl ViewMode {
    /// Rotulo amigavel em portugues.
    pub fn label(self) -> &'static str {
        match self {
            Self::Detailed => "Lista",
            Self::CompactTable => "Tabela",
        }
    }
}

/// Item fixado pelo usuario na barra de favoritos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedItem {
    /// Caminho completo do arquivo ou pasta.
    pub path: String,
    /// Nome de exibicao amigavel.
    pub name: String,
    /// Indica se o favorito e um diretorio.
    pub is_dir: bool,
}

/// Tipo de unidade logica detectada no sistema operacional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriveKind {
    /// Disco rigido ou SSD local.
    Fixed,
    /// Pendrive, cartao SD ou disco removivel.
    Removable,
    /// Compartilhamento de rede mapeado (ex.: U:\).
    Network,
    /// Unidade optica (CD/DVD).
    CdRom,
    /// Disco em memoria RAM.
    RamDisk,
    /// Tipo desconhecido.
    Unknown,
}

impl DriveKind {
    /// Descricao legivel do tipo da unidade.
    pub fn label(self) -> &'static str {
        match self {
            Self::Fixed => "Disco Local",
            Self::Removable => "Removível",
            Self::Network => "Rede",
            Self::CdRom => "CD/DVD",
            Self::RamDisk => "RAM Disk",
            Self::Unknown => "Desconhecido",
        }
    }

    /// Indica se a unidade deve ser indexada automaticamente por padrao.
    pub fn is_default_enabled(self) -> bool {
        matches!(self, Self::Fixed | Self::Removable | Self::RamDisk)
    }
}

/// Informacoes sobre uma unidade de disco disponivel no Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveInfo {
    /// Letra da unidade em maiusculo (ex.: `'C'`, `'D'`, `'U'`).
    pub letter: char,
    /// Caminho raiz da unidade (ex.: `"C:\\"`).
    pub root: String,
    /// Classificacao do dispositivo.
    pub kind: DriveKind,
    /// Define se esta unidade participa da indexacao e busca atual.
    pub enabled: bool,
}

/// Registro compacto de um arquivo ou pasta no indice em memoria.
///
/// Armazena versoes pre-normalizadas em minusculas (`name_lower`, `path_lower`,
/// `ext_lower`) para eliminar alocacoes durante consultas em tempo real.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// Nome original do arquivo ou pasta (ex.: `Relatorio_2026.pdf`).
    pub name: String,
    /// Nome em minusculas para comparacao rapida.
    pub name_lower: String,
    /// Diretorio pai (ex.: `D:\Documentos\Financeiro`).
    pub dir: String,
    /// Caminho completo em minusculas para busca por caminho.
    pub path_lower: String,
    /// Extensao em minusculas sem ponto (ex.: `pdf`), vazia para pastas.
    pub ext_lower: String,
    /// Tamanho do arquivo em bytes (0 para pastas).
    pub size: u64,
    /// Timestamp UNIX (segundos desde 1970-01-01 UTC) da ultima modificacao.
    pub modified_secs: i64,
    /// Indica se o registro representa uma pasta.
    pub is_dir: bool,
    /// Letra da unidade de origem em maiusculo (ex.: `'C'`).
    pub drive: char,
    /// Categoria visual pre-calculada.
    pub category: FileCategory,
}

impl FileEntry {
    /// Constroi um `FileEntry` calculando automaticamente os campos derivados.
    pub fn from_parts(
        name: String,
        dir: String,
        size: u64,
        modified_secs: i64,
        is_dir: bool,
    ) -> Self {
        let name_lower = name.to_lowercase();
        let ext_lower = if is_dir {
            String::new()
        } else {
            extract_extension_lower(&name_lower)
        };
        let drive = extract_drive_letter(&dir);
        let full = join_dir_and_name(&dir, &name);
        let path_lower = full.to_lowercase();
        let category = FileCategory::from_extension(&ext_lower, is_dir);

        Self {
            name,
            name_lower,
            dir,
            path_lower,
            ext_lower,
            size,
            modified_secs,
            is_dir,
            drive,
            category,
        }
    }

    /// Monta o caminho completo no formato nativo do Windows.
    pub fn full_path(&self) -> String {
        join_dir_and_name(&self.dir, &self.name)
    }
}

/// Junta diretorio pai e nome de arquivo evitando barras duplicadas na raiz (`C:\`).
pub fn join_dir_and_name(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        return name.to_string();
    }
    if dir.ends_with('\\') || dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}\\{name}")
    }
}

/// Extrai a extensao em minusculas a partir de um nome ja em minusculas.
fn extract_extension_lower(name_lower: &str) -> String {
    match name_lower.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && !ext.contains('\\') => {
            ext.to_string()
        }
        _ => String::new(),
    }
}

/// Extrai a letra da unidade de um caminho Windows (ex.: `"D:\\Pasta"` -> `'D'`).
fn extract_drive_letter(dir: &str) -> char {
    let mut chars = dir.chars();
    match (chars.next(), chars.next()) {
        (Some(c), Some(':')) if c.is_ascii_alphabetic() => c.to_ascii_uppercase(),
        _ => '/',
    }
}

/// Critério de ordenação dos resultados na tela.
///
/// O padrão do Burn é `ModifiedDesc` (mais recentemente modificados primeiro).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortOrder {
    /// Modificados mais recentemente primeiro (padrão).
    #[default]
    ModifiedDesc,
    /// Modificados mais antigamente primeiro.
    ModifiedAsc,
    /// Agrupado por tipo / extensão (A-Z).
    TypeAsc,
    /// Agrupado por tipo / extensão (Z-A).
    TypeDesc,
    /// Ordem alfabética crescente pelo nome (A-Z).
    NameAsc,
    /// Ordem alfabética decrescente pelo nome (Z-A).
    NameDesc,
    /// Ordem alfabética crescente pelo caminho completo (A-Z).
    PathAsc,
    /// Ordem alfabética decrescente pelo caminho completo (Z-A).
    PathDesc,
    /// Maiores arquivos primeiro.
    SizeDesc,
    /// Menores arquivos primeiro.
    SizeAsc,
    /// Maior relevância textual primeiro.
    Relevance,
}

impl SortOrder {
    /// Rótulo amigável em português (PT-BR).
    pub fn label(self) -> &'static str {
        match self {
            Self::ModifiedDesc => "Modificado (Recentes)",
            Self::ModifiedAsc => "Modificado (Antigos)",
            Self::TypeAsc => "Tipo (A-Z)",
            Self::TypeDesc => "Tipo (Z-A)",
            Self::NameAsc => "Nome (A-Z)",
            Self::NameDesc => "Nome (Z-A)",
            Self::PathAsc => "Caminho (A-Z)",
            Self::PathDesc => "Caminho (Z-A)",
            Self::SizeDesc => "Tamanho (Maiores)",
            Self::SizeAsc => "Tamanho (Menores)",
            Self::Relevance => "Relevância",
        }
    }

    /// Todas as opções disponíveis de ordenação.
    pub fn all() -> &'static [Self] {
        &[
            Self::ModifiedDesc,
            Self::ModifiedAsc,
            Self::TypeAsc,
            Self::TypeDesc,
            Self::NameAsc,
            Self::NameDesc,
            Self::PathAsc,
            Self::PathDesc,
            Self::SizeDesc,
            Self::SizeAsc,
            Self::Relevance,
        ]
    }
}

/// Resultado individual retornado pelo motor de busca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    /// Indice do item no vetor principal `Vec<FileEntry>`.
    pub entry_index: usize,
    /// Pontuacao calculada pelo motor de relevancia.
    pub score: i64,
}

/// Trecho encontrado durante a busca dentro do conteudo de um arquivo de texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentSnippet {
    /// Numero da primeira linha onde o termo foi localizado (1-indexado).
    pub line_number: usize,
    /// Trecho resumido da linha encontrada.
    pub snippet: String,
    /// Quantidade total de linhas com ocorrencia no arquivo.
    pub match_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_file_entry_and_full_path_correctly() {
        let root_file = FileEntry::from_parts(
            "Relatorio_2026.PDF".into(),
            "D:\\".into(),
            2048,
            1_700_000_000,
            false,
        );
        assert_eq!(root_file.full_path(), "D:\\Relatorio_2026.PDF");
        assert_eq!(root_file.ext_lower, "pdf");
        assert_eq!(root_file.drive, 'D');
        assert_eq!(root_file.category, FileCategory::Document);

        let nested = FileEntry::from_parts(
            "orcamento.xlsx".into(),
            "C:\\Users\\Equipe\\Docs".into(),
            4096,
            1_700_000_000,
            false,
        );
        assert_eq!(nested.full_path(), "C:\\Users\\Equipe\\Docs\\orcamento.xlsx");
        assert_eq!(nested.category, FileCategory::Spreadsheet);
    }

    #[test]
    fn dotfiles_do_not_produce_false_extension() {
        let dotfile = FileEntry::from_parts(".gitignore".into(), "A:\\Burn".into(), 120, 0, false);
        assert_eq!(dotfile.ext_lower, "");
        assert_eq!(dotfile.category, FileCategory::Other);
    }

    #[test]
    fn date_filter_computes_monotonic_cutoffs() {
        let now = 1_767_000_000; // Dez/2025-2026
        assert!(DateFilter::Any.min_timestamp_secs(now).is_none());
        let today = DateFilter::Today.min_timestamp_secs(now).unwrap();
        let d7 = DateFilter::Last7Days.min_timestamp_secs(now).unwrap();
        let d30 = DateFilter::Last30Days.min_timestamp_secs(now).unwrap();
        assert!(today <= now);
        assert!(d7 < now);
        assert!(d30 < d7);
    }
}
