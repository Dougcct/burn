# Guia de Contribuição — Burn

Obrigado pelo interesse em contribuir com o **Burn**! Este documento estabelece os padrões de código, testes, commits e documentação do repositório.

## Requisitos do Ambiente

- **Rust >= 1.80** (`rustup`, `rustc`, `cargo`)
- **Git >= 2.40**
- **VS Code** com `rust-analyzer` (recomendado)

## Padrão de Código Rust

Antes de abrir um Pull Request ou finalizar um commit, valide os seguintes passos:

```powershell
# 1. Formatação padrão do Rust
cargo fmt --all -- --check

# 2. Análise estática sem avisos
cargo clippy --all-targets -- -D warnings

# 3. Testes unitários e de integração
cargo test

# 4. Compilação release sem erros
cargo build --release
```

### Boas Práticas Obrigatórias
- **Zero `unwrap()` / `expect()`** em caminhos de disco, entradas do usuário ou metadados do Windows (use tratamento seguro com `match`, `if let` ou `unwrap_or_default`).
- **Documentação Rustdoc (`//!` e `///`)** em todos os módulos e funções públicas.
- **Segurança Unicode:** Nunca fatiar `&str` usando índices de bytes obtidos em outra string normalizada; utilize mapeamento por caractere (`chars()`).
- **100% Rust:** Evitar adicionar runtimes externos (Node, Python, WebView2) ou scripts auxiliares fora do ecossistema Cargo.

## Padrão de Commits (Conventional Commits)

Todo commit deve seguir o formato:

```text
<tipo>(<escopo opcional>): <descrição imperativa curta>
```

Tipos permitidos:
- `feat`: nova funcionalidade
- `fix`: correção de defeito
- `perf`: melhoria de desempenho
- `docs`: documentação (README, POP, guias, Rustdoc)
- `test`: adição ou ajuste de testes
- `refactor`: refatoração sem alteração funcional
- `chore`: manutenção, build, configuração, release

Exemplos:
- `feat(search): adiciona operador de filtro por data de modificacao`
- `fix(indexer): ignora junction points protegidos em unidades NTFS`
- `docs(pop): atualiza procedimento de limpeza de cache`

## Versionamento

Consulte [docs/VERSIONAMENTO.md](docs/VERSIONAMENTO.md) para detalhes sobre SemVer, tags Git e checklist de release.
