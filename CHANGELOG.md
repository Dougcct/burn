# Changelog

Todas as alterações relevantes do projeto **Burn** serão documentadas neste arquivo.

O formato segue o padrão [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e este projeto adota o [Versionamento Semântico (SemVer 2.0.0)](https://semver.org/lang/pt-BR/).

## [1.0.0] - 2026-12-29

### Adicionado
- Aplicativo desktop nativo Windows (`burn.exe`) desenvolvido 100% em Rust (`eframe` / `egui`).
- Detecção automática de unidades Windows via Win32 API (`GetLogicalDrives` e `GetDriveTypeW`), diferenciando discos locais, removíveis e unidades de rede.
- Indexador paralelo multi-thread (`rayon`) com streaming em lotes em tempo real, proteção contra loops de *reparse points* e cancelamento cooperativo.
- Cache binário atômico (`%LOCALAPPDATA%\Burn\index_cache.bin`, formato `BURN v1`) para inicialização instantânea a partir da segunda abertura.
- Motor de busca paralela com suporte a múltiplos termos, frases entre aspas, operadores (`ext:`, `*.ext`, `drive:`, `d:`, `dir:`, `file:`, `path:`, `>tamanho`, `<tamanho`) e busca difusa (subsequência).
- Ranking por relevância (match exato, prefixo, fronteira de palavra, substring, caminho e busca difusa) e ordenação por nome, tamanho ou data de modificação.
- Destaque visual Unicode-safe dos caracteres encontrados tanto no nome quanto no diretório do arquivo.
- Lista virtualizada a 60 FPS, badges coloridos por categoria/extensão e painel lateral de metadados com prévia rápida UTF-8.
- Integração nativa com o Windows Shell: abrir arquivo, revelar e destacar no Windows Explorer (`explorer.exe /select`), abrir pasta pai e copiar caminho.
- Alternância entre tema escuro (padrão) e tema claro com persistência em `%LOCALAPPDATA%\Burn\config.json`.
- Suíte de testes unitários e de integração ponta a ponta (`tests/search_integration.rs`).
- Configuração completa para VS Code (`.vscode/tasks.json`, `settings.json`, `extensions.json`, `launch.json`).
- Documentação completa: `README.md`, `docs/ARQUITETURA.md`, `docs/GUIA-DO-USUARIO.md`, `docs/VERSIONAMENTO.md`, `docs/POP-001-OPERACAO-BURN.md` e `CONTRIBUTING.md`.
