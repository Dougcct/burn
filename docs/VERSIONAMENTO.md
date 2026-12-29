# Política de Versionamento e Releases — Burn

O projeto **Burn** segue rigorosamente o **Versionamento Semântico 2.0.0 (SemVer)** combinado com **Conventional Commits** e tags anotadas no Git.

---

## 1. Formato da Versão (`MAJOR.MINOR.PATCH`)

| Segmento | Quando incrementar | Exemplo |
|---|---|---|
| **MAJOR** (`X.0.0`) | Mudanças incompatíveis (ex.: alteração incompatível no formato de `config.json` ou mudança radical de requisitos) | `1.0.0` → `2.0.0` |
| **MINOR** (`0.X.0`) | Novas funcionalidades retrocompatíveis (ex.: novo operador de busca, filtro de data, suporte NTFS MFT) | `1.0.0` → `1.1.0` |
| **PATCH** (`0.0.X`) | Correções de bugs, ajustes de segurança ou otimizações internas sem quebra | `1.0.0` → `1.0.1` |

Pré-lançamentos podem utilizar sufixos como `1.1.0-rc.1` ou `1.1.0-beta.1`.

---

## 2. Estratégia de Branches Git

- `main`: Branch principal sempre estável, compilável e pronta para geração do `burn.exe` de produção.
- `feat/<nome>`: Desenvolvimento de novas funcionalidades.
- `fix/<nome>`: Correção de defeitos identificados em testes ou produção.
- `docs/<nome>`: Atualizações de documentação técnica e POP.

---

## 3. Fonte Única da Versão

A versão oficial do aplicativo é definida no campo `version` do arquivo [Cargo.toml](../Cargo.toml). O código-fonte lê essa versão automaticamente em tempo de compilação via `env!("CARGO_PKG_VERSION")`, garantindo consistência entre:
- Título da janela do `burn.exe`
- Cabeçalho da interface gráfica
- Tag Git (`vX.Y.Z`)
- Registro em [CHANGELOG.md](../CHANGELOG.md)

---

## 4. Checklist Obrigatório para Publicação de Nova Release

1. Garantir que `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passem sem falhas.
2. Atualizar `version` em `Cargo.toml`.
3. Atualizar [CHANGELOG.md](../CHANGELOG.md) com a nova versão, data e itens categorizados (`Adicionado`, `Alterado`, `Corrigido`, `Removido`).
4. Revisar se o [POP-001](POP-001-OPERACAO-BURN.md) requer nova revisão em seu Histórico de Revisões.
5. Compilar o binário final `cargo build --release` e validar a execução de `target\release\burn.exe`.
6. Criar o commit de release:
   ```powershell
   git add Cargo.toml CHANGELOG.md docs/
   git commit -m "chore(release): prepara versao v1.X.Y"
   ```
7. Criar tag anotada:
   ```powershell
   git tag -a v1.X.Y -m "Release Burn v1.X.Y"
   ```
8. Distribuir `target\release\burn.exe` junto com o hash SHA-256 gerado por:
   ```powershell
   Get-FileHash .\target\release\burn.exe -Algorithm SHA256
   ```
