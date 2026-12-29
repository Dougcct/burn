//! Cache binario ultrarrapido do indice de arquivos (`index_cache.bin`).
//!
//! Permite que, a partir da segunda abertura do `burn.exe`, centenas de milhares
//! de arquivos sejam carregados instantaneamente em memoria (~50 a 150 ms) enquanto
//! uma reindexacao em segundo plano atualiza os dados silenciosamente.
//!
//! ## Formato Binario (BURN v1)
//!
//! | Campo            | Tipo       | Descricao                                |
//! |------------------|------------|------------------------------------------|
//! | `magic`          | `[u8; 4]`  | Assinatura fixa `"BURN"`                 |
//! | `version`        | `u8`       | Versao do formato (`1`)                  |
//! | `saved_at_secs`  | `i64` (LE) | Timestamp UNIX da geracao do cache       |
//! | `entry_count`    | `u64` (LE) | Quantidade de registros armazenados      |
//! | `entries[..]`    | repetido   | `is_dir`, `size`, `modified`, `name`, `dir` |

use crate::model::FileEntry;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const MAGIC: &[u8; 4] = b"BURN";
const FORMAT_VERSION: u8 = 1;

/// Dados carregados do cache binario persistido em disco.
#[derive(Debug)]
pub struct LoadedCache {
    /// Timestamp UNIX de quando o cache foi gravado.
    pub saved_at_secs: i64,
    /// Entradas restauradas do disco.
    pub entries: Vec<FileEntry>,
}

/// Salva o indice completo em formato binario de forma atomica (via arquivo `.tmp`).
pub fn save_cache(path: &Path, entries: &[FileEntry]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp_path = path.with_extension("bin.tmp");
    {
        let file = File::create(&tmp_path)?;
        let mut writer = BufWriter::with_capacity(256 * 1024, file);

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        writer.write_all(MAGIC)?;
        writer.write_all(&[FORMAT_VERSION])?;
        writer.write_all(&now_secs.to_le_bytes())?;
        writer.write_all(&(entries.len() as u64).to_le_bytes())?;

        for entry in entries {
            let is_dir_byte = u8::from(entry.is_dir);
            writer.write_all(&[is_dir_byte])?;
            writer.write_all(&entry.size.to_le_bytes())?;
            writer.write_all(&entry.modified_secs.to_le_bytes())?;
            write_str(&mut writer, &entry.name)?;
            write_str(&mut writer, &entry.dir)?;
        }

        writer.flush()?;
    }

    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Carrega o indice binario do disco, validando assinatura e versao.
pub fn load_cache(path: &Path) -> io::Result<LoadedCache> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(256 * 1024, file);

    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Assinatura de cache BURN invalida",
        ));
    }

    let mut version = [0u8; 1];
    reader.read_exact(&mut version)?;
    if version[0] != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Versao de cache nao suportada: {}", version[0]),
        ));
    }

    let saved_at_secs = read_i64(&mut reader)?;
    let count = read_u64(&mut reader)? as usize;

    let mut entries = Vec::with_capacity(count.min(2_000_000));
    for _ in 0..count {
        let mut is_dir_buf = [0u8; 1];
        reader.read_exact(&mut is_dir_buf)?;
        let is_dir = is_dir_buf[0] != 0;
        let size = read_u64(&mut reader)?;
        let modified_secs = read_i64(&mut reader)?;
        let name = read_str(&mut reader)?;
        let dir = read_str(&mut reader)?;
        entries.push(FileEntry::from_parts(
            name,
            dir,
            size,
            modified_secs,
            is_dir,
        ));
    }

    Ok(LoadedCache {
        saved_at_secs,
        entries,
    })
}

fn write_str<W: Write>(writer: &mut W, s: &str) -> io::Result<()> {
    let bytes = s.as_bytes();
    writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
    writer.write_all(bytes)
}

fn read_str<R: Read>(reader: &mut R) -> io::Result<String> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

fn read_u64<R: Read>(reader: &mut R) -> io::Result<u64> {
    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf)?;
    Ok(u64::from_le_bytes(buf))
}

fn read_i64<R: Read>(reader: &mut R) -> io::Result<i64> {
    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf)?;
    Ok(i64::from_le_bytes(buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn binary_cache_roundtrip_preserves_entries() {
        let path = env::temp_dir().join("burn_test_cache_roundtrip.bin");
        let entries = vec![
            FileEntry::from_parts(
                "Relatorio_Anual.pdf".into(),
                "D:\\Documentos".into(),
                123_456,
                1_766_900_000,
                false,
            ),
            FileEntry::from_parts(
                "Projetos".into(),
                "A:\\".into(),
                0,
                1_766_900_100,
                true,
            ),
        ];

        save_cache(&path, &entries).expect("falha ao salvar cache");
        let loaded = load_cache(&path).expect("falha ao carregar cache");

        assert_eq!(loaded.entries.len(), 2);
        assert_eq!(loaded.entries[0].name, "Relatorio_Anual.pdf");
        assert_eq!(loaded.entries[0].size, 123_456);
        assert_eq!(loaded.entries[0].drive, 'D');
        assert!(loaded.entries[1].is_dir);
        assert_eq!(loaded.entries[1].full_path(), "A:\\Projetos");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn rejects_invalid_magic_header() {
        let path = env::temp_dir().join("burn_test_cache_invalid.bin");
        fs::write(&path, b"NOPE\x01\x00").expect("falha ao criar arquivo invalido");
        let err = load_cache(&path).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        let _ = fs::remove_file(&path);
    }
}
