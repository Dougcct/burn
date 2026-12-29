//! Persistencia de configuracoes do usuario em `%LOCALAPPDATA%\Burn\config.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

/// Preferencias persistentes do aplicativo Burn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Usa tema escuro (padrao: `true`).
    pub dark_mode: bool,
    /// Exibe o painel lateral direito de detalhes e previa (padrao: `true`).
    pub show_inspector: bool,
    /// Inclui arquivos/pastas ocultos e de sistema na indexacao (padrao: `false`).
    pub include_hidden: bool,
    /// Inclui unidades de rede mapeadas (ex.: `U:\`) na indexacao padrao (padrao: `false`).
    pub include_network_drives: bool,
    /// Segmentos de diretorio ignorados para acelerar a indexacao e reduzir ruido.
    pub excluded_dirs: Vec<String>,
    /// Limite maximo de resultados retornados por consulta na interface.
    pub max_results: usize,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            show_inspector: true,
            include_hidden: false,
            include_network_drives: false,
            excluded_dirs: vec![
                "$Recycle.Bin".to_string(),
                "System Volume Information".to_string(),
                "Windows\\WinSxS".to_string(),
                "node_modules".to_string(),
                ".git".to_string(),
            ],
            max_results: 2_500,
        }
    }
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
        let content = serde_json::to_string_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::Other, err))?;
        fs::write(Self::config_path(), content)
    }
}
