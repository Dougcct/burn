//! Persistencia de configuracoes do usuario em `%LOCALAPPDATA%\Burn\config.json`.

use crate::model::{FileEntry, PinnedItem, SortOrder, ViewMode};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

const MAX_RECENT_SEARCHES: usize = 15;

/// Preferencias persistentes do aplicativo Burn.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Usa tema escuro (padrao: `true`).
    pub dark_mode: bool,
    /// Exibe o painel lateral direito de detalhes e previa (padrao: `true`).
    pub show_inspector: bool,
    /// Modo de exibicao dos resultados (`Detailed` ou `CompactTable`).
    pub view_mode: ViewMode,
    /// Ordem de exibicao preferida pelo usuario (padrao: mais recentes modificados).
    pub sort_order: SortOrder,
    /// Inclui arquivos/pastas ocultos e de sistema na indexacao (padrao: `false`).
    pub include_hidden: bool,
    /// Inclui unidades de rede mapeadas (ex.: `U:\`) na indexacao padrao (padrao: `false`).
    pub include_network_drives: bool,
    /// Segmentos de diretorio ignorados para acelerar a indexacao e reduzir ruido.
    pub excluded_dirs: Vec<String>,
    /// Pastas extras escolhidas manualmente pelo usuario para indexar alem das unidades.
    pub extra_roots: Vec<String>,
    /// Limite maximo de resultados retornados por consulta na interface.
    pub max_results: usize,
    /// Historico das buscas mais recentes realizadas pelo usuario.
    pub recent_searches: Vec<String>,
    /// Arquivos e pastas fixados (favoritos) para acesso em 1 clique.
    pub favorites: Vec<PinnedItem>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            show_inspector: true,
            view_mode: ViewMode::Detailed,
            sort_order: SortOrder::ModifiedDesc,
            include_hidden: false,
            include_network_drives: false,
            excluded_dirs: default_excluded_dirs(),
            extra_roots: Vec::new(),
            max_results: 2_500,
            recent_searches: Vec::new(),
            favorites: Vec::new(),
        }
    }
}

/// Lista padrao de diretorios ignorados para maximo desempenho na indexacao.
pub fn default_excluded_dirs() -> Vec<String> {
    vec![
        "$Recycle.Bin".to_string(),
        "System Volume Information".to_string(),
        "Windows\\WinSxS".to_string(),
        "node_modules".to_string(),
        ".git".to_string(),
    ]
}

impl AppConfig {
    /// Retorna o diretorio de dados locais do Burn (`%LOCALAPPDATA%\Burn`).
    pub fn data_dir() -> PathBuf {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local_app_data).join("Burn");
        }
        std::env::temp_dir().join("Burn")
    }

    /// Caminho completo do arquivo `config.json`.
    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    /// Caminho completo do arquivo de cache binario do indice.
    pub fn cache_path() -> PathBuf {
        Self::data_dir().join("index_cache.bin")
    }

    /// Carrega a configuracao do disco ou retorna os padroes caso nao exista.
    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Salva a configuracao atual no disco em formato JSON legivel.
    pub fn save(&self) -> io::Result<()> {
        let dir = Self::data_dir();
        fs::create_dir_all(&dir)?;
        let content = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(Self::config_path(), content)
    }

    /// Registra uma busca no historico recente sem duplicatas (limite de 15 itens).
    pub fn record_search(&mut self, query: &str) {
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return;
        }
        self.recent_searches
            .retain(|existing| !existing.eq_ignore_ascii_case(trimmed));
        self.recent_searches.insert(0, trimmed.to_string());
        if self.recent_searches.len() > MAX_RECENT_SEARCHES {
            self.recent_searches.truncate(MAX_RECENT_SEARCHES);
        }
    }

    /// Verifica se um caminho completo esta marcado nos favoritos.
    pub fn is_favorite(&self, full_path: &str) -> bool {
        self.favorites
            .iter()
            .any(|fav| fav.path.eq_ignore_ascii_case(full_path))
    }

    /// Adiciona ou remove um item dos favoritos. Retorna `true` se ficou fixado.
    pub fn toggle_favorite(&mut self, entry: &FileEntry) -> bool {
        let full_path = entry.full_path();
        if let Some(pos) = self
            .favorites
            .iter()
            .position(|fav| fav.path.eq_ignore_ascii_case(&full_path))
        {
            self.favorites.remove(pos);
            false
        } else {
            self.favorites.insert(
                0,
                PinnedItem {
                    path: full_path,
                    name: entry.name.clone(),
                    is_dir: entry.is_dir,
                },
            );
            true
        }
    }

    /// Remove um favorito pelo caminho completo.
    pub fn remove_favorite(&mut self, full_path: &str) {
        self.favorites
            .retain(|fav| !fav.path.eq_ignore_ascii_case(full_path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_recent_searches_without_duplicates_and_caps_size() {
        let mut cfg = AppConfig::default();
        for i in 0..20 {
            cfg.record_search(&format!("busca_{i}"));
        }
        assert_eq!(cfg.recent_searches.len(), MAX_RECENT_SEARCHES);
        assert_eq!(cfg.recent_searches[0], "busca_19");

        cfg.record_search("BUSCA_15");
        assert_eq!(cfg.recent_searches[0], "BUSCA_15");
        assert_eq!(cfg.recent_searches.len(), MAX_RECENT_SEARCHES);
    }

    #[test]
    fn toggles_favorites_case_insensitively() {
        let mut cfg = AppConfig::default();
        let entry = FileEntry::from_parts(
            "Planilha.xlsx".into(),
            "D:\\Dados".into(),
            1024,
            0,
            false,
        );
        assert!(cfg.toggle_favorite(&entry));
        assert!(cfg.is_favorite("d:\\dados\\planilha.xlsx"));
        assert!(!cfg.toggle_favorite(&entry));
        assert!(!cfg.is_favorite("D:\\Dados\\Planilha.xlsx"));
    }
}
