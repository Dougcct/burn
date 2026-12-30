//! Biblioteca central do aplicativo **Burn**.
//!
//! O Burn e um aplicativo nativo Windows (`.exe`) escrito 100% em Rust para
//! busca ultrarrapida e de alta visibilidade de arquivos e pastas em discos
//! locais e unidades de rede.

pub mod actions;
pub mod cache;
pub mod config;
pub mod content_search;
pub mod drives;
pub mod export;
pub mod format;
pub mod indexer;
pub mod media_player;
pub mod model;
pub mod query;
pub mod search;
pub mod ui;
