//! Script de build do Burn.
//!
//! 1. Em toolchains Windows GNU autocontidas (`x86_64-pc-windows-gnu` sem MSYS2),
//!    disponibiliza `shlwapi.dll` no `OUT_DIR` para resolver o link da dependência
//!    transitiva `webbrowser` sem sombrear nenhuma outra biblioteca do runtime.
//! 2. No Windows x86_64, embute automaticamente o ícone `assets/burn.ico` no
//!    executável final `burn.exe` gerando um objeto COFF `.rsrc` em Rust puro
//!    (sem exigir `rc.exe` ou `windres.exe`).

use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/burn.ico");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    if target_os != "windows" {
        return;
    }

    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };

    if target_env == "gnu" {
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let src = Path::new(&sys_root).join("System32").join("shlwapi.dll");
        let dst_dir = Path::new(&out_dir).join("shlwapi_link");
        let dst = dst_dir.join("shlwapi.dll");

        if src.exists() && fs::create_dir_all(&dst_dir).is_ok() {
            let _ = fs::copy(&src, &dst);
            println!("cargo:rustc-link-search=native={}", dst_dir.display());
        }
    }

    if target_arch == "x86_64" {
        let ico_path = Path::new("assets").join("burn.ico");
        if let Ok(ico_bytes) = fs::read(&ico_path) {
            if let Some(coff_obj) = build_icon_coff_x64(&ico_bytes) {
                let obj_path = Path::new(&out_dir).join("burn_icon_rsrc.o");
                if fs::write(&obj_path, coff_obj).is_ok() {
                    println!("cargo:rustc-link-arg-bin=burn={}", obj_path.display());
                }
            }
        }
    }
}

/// Constrói um arquivo objeto COFF x86_64 contendo a seção `.rsrc` com o ícone
/// principal (`RT_GROUP_ICON` id=1 e `RT_ICON` ids=1..=N) em Rust puro.
fn build_icon_coff_x64(ico: &[u8]) -> Option<Vec<u8>> {
    if ico.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let res_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || res_type != 1 || count == 0 || ico.len() < 6 + count * 16 {
        return None;
    }

    let mut group_blob = Vec::with_capacity(6 + count * 14);
    group_blob.extend_from_slice(&ico[0..6]);

    let mut icon_blobs: Vec<&[u8]> = Vec::with_capacity(count);
    for i in 0..count {
        let off = 6 + i * 16;
        let bytes_in_res = u32::from_le_bytes([ico[off + 8], ico[off + 9], ico[off + 10], ico[off + 11]]) as usize;
        let img_offset = u32::from_le_bytes([ico[off + 12], ico[off + 13], ico[off + 14], ico[off + 15]]) as usize;
        let end = img_offset.checked_add(bytes_in_res)?;
        if end > ico.len() {
            return None;
        }
        icon_blobs.push(&ico[img_offset..end]);
        group_blob.extend_from_slice(&ico[off..off + 12]);
        group_blob.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }

    // Monta árvore de diretórios .rsrc (3 níveis: Tipo -> ID -> Idioma -> DataEntry -> Blobs)
    let total_items = count + 1; // N RT_ICON + 1 RT_GROUP_ICON
    let root_dir_off = 0usize;
    let root_dir_size = 16 + 2 * 8;
    let icon_type_dir_off = root_dir_off + root_dir_size;
    let icon_type_dir_size = 16 + count * 8;
    let group_type_dir_off = icon_type_dir_off + icon_type_dir_size;
    let group_type_dir_size = 16 + 8;

    let lang_dirs_off = group_type_dir_off + group_type_dir_size;
    let lang_dirs_size = total_items * 24;

    let data_entries_off = lang_dirs_off + lang_dirs_size;
    let data_entries_size = total_items * 16;

    let mut blobs_off = align4(data_entries_off + data_entries_size);

    let mut rsrc = Vec::with_capacity(blobs_off + ico.len() + 64);

    // Nível 1: Root (RT_ICON = 3, RT_GROUP_ICON = 14)
    push_dir_header(&mut rsrc, 2);
    push_dir_entry(&mut rsrc, 3, (icon_type_dir_off as u32) | 0x8000_0000);
    push_dir_entry(&mut rsrc, 14, (group_type_dir_off as u32) | 0x8000_0000);

    // Nível 2a: RT_ICON (IDs 1..=count)
    push_dir_header(&mut rsrc, count as u16);
    for i in 0..count {
        let lang_off = lang_dirs_off + i * 24;
        push_dir_entry(&mut rsrc, (i + 1) as u32, (lang_off as u32) | 0x8000_0000);
    }

    // Nível 2b: RT_GROUP_ICON (ID 1)
    push_dir_header(&mut rsrc, 1);
    let group_lang_off = lang_dirs_off + count * 24;
    push_dir_entry(&mut rsrc, 1, (group_lang_off as u32) | 0x8000_0000);

    // Nível 3: Diretórios de idioma (0x0409 = en-US padrão)
    for i in 0..total_items {
        let data_entry_off = data_entries_off + i * 16;
        push_dir_header(&mut rsrc, 1);
        push_dir_entry(&mut rsrc, 0x0409, data_entry_off as u32);
    }

    // Data Entries + Relocations (ADDR32NB = 3)
    let mut relocations: Vec<u32> = Vec::with_capacity(total_items);
    let mut blob_slices: Vec<&[u8]> = Vec::with_capacity(total_items);
    for blob in &icon_blobs {
        blob_slices.push(blob);
    }
    blob_slices.push(&group_blob);

    let mut cur_blob_off = blobs_off;
    for (i, blob) in blob_slices.iter().enumerate() {
        let entry_pos = data_entries_off + i * 16;
        relocations.push(entry_pos as u32);
        rsrc.extend_from_slice(&(cur_blob_off as u32).to_le_bytes()); // OffsetToData (relocado via ADDR32NB)
        rsrc.extend_from_slice(&(blob.len() as u32).to_le_bytes()); // Size
        rsrc.extend_from_slice(&0u32.to_le_bytes()); // CodePage
        rsrc.extend_from_slice(&0u32.to_le_bytes()); // Reserved
        cur_blob_off = align4(cur_blob_off + blob.len());
    }

    while rsrc.len() < blobs_off {
        rsrc.push(0);
    }
    for blob in blob_slices {
        rsrc.extend_from_slice(blob);
        blobs_off = align4(rsrc.len());
        while rsrc.len() < blobs_off {
            rsrc.push(0);
        }
    }

    // Monta o arquivo COFF x86_64 completo
    let raw_data_ptr: u32 = 20 + 40;
    let reloc_ptr: u32 = raw_data_ptr + rsrc.len() as u32;
    let sym_ptr: u32 = reloc_ptr + (relocations.len() * 10) as u32;

    let mut coff = Vec::with_capacity(sym_ptr as usize + 22);

    // COFF File Header (20 bytes)
    coff.extend_from_slice(&0x8664u16.to_le_bytes()); // IMAGE_FILE_MACHINE_AMD64
    coff.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    coff.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    coff.extend_from_slice(&sym_ptr.to_le_bytes()); // PointerToSymbolTable
    coff.extend_from_slice(&1u32.to_le_bytes()); // NumberOfSymbols
    coff.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    coff.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // Section Header ".rsrc" (40 bytes)
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
    coff.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    coff.extend_from_slice(&(rsrc.len() as u32).to_le_bytes()); // SizeOfRawData
    coff.extend_from_slice(&raw_data_ptr.to_le_bytes()); // PointerToRawData
    coff.extend_from_slice(&reloc_ptr.to_le_bytes()); // PointerToRelocations
    coff.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
    coff.extend_from_slice(&(relocations.len() as u16).to_le_bytes()); // NumberOfRelocations
    coff.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
    coff.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // INITIALIZED_DATA | MEM_READ

    // Raw Section Data
    coff.extend_from_slice(&rsrc);

    // Relocations (10 bytes cada)
    for va in relocations {
        coff.extend_from_slice(&va.to_le_bytes()); // VirtualAddress
        coff.extend_from_slice(&0u32.to_le_bytes()); // SymbolTableIndex (.rsrc)
        coff.extend_from_slice(&3u16.to_le_bytes()); // IMAGE_REL_AMD64_ADDR32NB
    }

    // Symbol Table (1 símbolo estático ".rsrc" = 18 bytes)
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes()); // Value
    coff.extend_from_slice(&1i16.to_le_bytes()); // SectionNumber (1-based)
    coff.extend_from_slice(&0u16.to_le_bytes()); // Type
    coff.push(3); // IMAGE_SYM_CLASS_STATIC
    coff.push(0); // NumberOfAuxSymbols

    // String Table (4 bytes indicando tamanho mínimo)
    coff.extend_from_slice(&4u32.to_le_bytes());

    Some(coff)
}

fn push_dir_header(buf: &mut Vec<u8>, id_entries: u16) {
    buf.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    buf.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    buf.extend_from_slice(&0u16.to_le_bytes()); // MajorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // MinorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // NumberOfNamedEntries
    buf.extend_from_slice(&id_entries.to_le_bytes()); // NumberOfIdEntries
}

fn push_dir_entry(buf: &mut Vec<u8>, id: u32, offset: u32) {
    buf.extend_from_slice(&id.to_le_bytes());
    buf.extend_from_slice(&offset.to_le_bytes());
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}
