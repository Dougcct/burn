# PROCEDIMENTO OPERACIONAL PADRÃO (POP)

| Campo | Detalhamento |
|---|---|
| **Código do Documento** | `POP-TI-001` |
| **Título** | Compilação, Implantação, Operação e Manutenção do Aplicativo Burn (`burn.exe`) |
| **Versão do POP** | `1.0` |
| **Versão do Software** | `Burn v1.0.0` |
| **Data de Emissão** | `29/12/2026` |
| **Periodicidade de Revisão** | Anual ou a cada nova versão `MINOR`/`MAJOR` |
| **Responsável Técnico** | Equipe de Desenvolvimento / TI |
| **Classificação** | Uso Interno / Operacional |

---

## 1. Objetivo

Padronizar os procedimentos de **compilação**, **distribuição**, **utilização operacional**, **manutenção de cache** e **resolução de incidentes** do aplicativo nativo Windows **Burn (`burn.exe`)**, assegurando busca ultrarrápida, alta visibilidade e integridade dos arquivos consultados nas estações de trabalho.

---

## 2. Campo de Aplicação (Escopo)

Aplica-se a todas as estações de trabalho com **Microsoft Windows 10 ou Windows 11 (64 bits)** que utilizem o aplicativo **Burn** para localização rápida de arquivos em discos locais (`C:\`, `D:\`, `A:\`, etc.) ou unidades de rede mapeadas (ex.: `U:\`).

---

## 3. Referências

- Documentação principal: [README.md](../README.md)
- Arquitetura Técnica: [ARQUITETURA.md](ARQUITETURA.md)
- Guia do Usuário: [GUIA-DO-USUARIO.md](GUIA-DO-USUARIO.md)
- Política de Versionamento: [VERSIONAMENTO.md](VERSIONAMENTO.md)

---

## 4. Requisitos e Recursos Necessários

### 4.1 Para Execução do Aplicativo (Usuário Final)
- Sistema Operacional: Windows 10 ou Windows 11 (x64).
- Memória RAM disponível: mínimo de 100 MB (recomendado 256 MB para discos com mais de 500.000 arquivos).
- Espaço em disco: ~15 MB para o executável `burn.exe` + ~10 a 50 MB em `%LOCALAPPDATA%\Burn\` para cache binário.
- Privilégios: **Usuário padrão** (não exige execução como Administrador).

### 4.2 Para Compilação a partir do Código-Fonte (TI / Desenvolvimento)
- Toolchain Rust `>= 1.80` (`rustc` e `cargo`).
- Git `>= 2.40`.
- VS Code com extensão `rust-analyzer` (opcional, recomendado).

---

## 5. Procedimentos Operacionais

### 5.1 Procedimento A — Compilação e Geração do Executável (`burn.exe`)

1. Abrir o terminal PowerShell no diretório raiz do projeto (`A:\Projetos vscode\Burn`).
2. Confirmar o estado limpo do repositório e a versão desejada:
   ```powershell
   git status
   git tag --list
   ```
3. Executar a suíte de validação automatizada:
   ```powershell
   cargo test
   cargo clippy --all-targets -- -D warnings
   ```
4. Compilar o binário otimizado de produção:
   ```powershell
   cargo build --release
   ```
5. Verificar a geração do arquivo final em `target\release\burn.exe` e registrar o hash de integridade SHA-256:
   ```powershell
   Get-FileHash .\target\release\burn.exe -Algorithm SHA256
   ```

**Critério de Aceite:** Comando finalizado com código `0`, zero erros de teste e binário `burn.exe` funcional ao abrir sem exibir console preto.

---

### 5.2 Procedimento B — Implantação na Estação de Trabalho

1. Copiar o executável validado `burn.exe` para uma pasta fixa da estação (recomendado: `C:\Programas\Burn\burn.exe` ou `%LOCALAPPDATA%\Programs\Burn\burn.exe`).
2. Criar um atalho na Área de Trabalho ou fixar na Barra de Tarefas do Windows.
3. Executar `burn.exe` pela primeira vez e aguardar a mensagem na barra inferior:
   `Indice pronto: X itens em Ys`.
4. Confirmar que o arquivo de cache foi criado em `%LOCALAPPDATA%\Burn\index_cache.bin`.

---

### 5.3 Procedimento C — Operação Diária (Consulta de Arquivos)

1. Abrir o **Burn** pelo atalho.
   - A partir da segunda abertura, o cache é carregado em milissegundos e a caixa de busca já recebe foco automático.
2. Digitar o nome ou trecho do arquivo procurado (ex.: `contrato 2026 ext:pdf`).
3. Utilizar os chips de categoria (**Documentos**, **Planilhas**, **Imagens**, etc.) ou seletor de unidades (`C:`, `D:`, `A:`, `U:`) para refinar a visão.
4. Conferir o destaque colorido do nome, o caminho completo e, quando aplicável, a prévia rápida no painel direito.
5. Executar a ação desejada:
   - `Enter` ou duplo clique → Abre o arquivo no programa padrão.
   - `Ctrl + Enter` ou botão **Pasta** → Abre o Windows Explorer com o arquivo já selecionado.
   - `Ctrl + Shift + C` ou botão **Copiar** → Copia o caminho completo.
6. Caso um arquivo tenha sido criado ou movido há poucos segundos e ainda não conste no índice, pressionar **`F5`** para reindexação rápida.

---

### 5.4 Procedimento D — Manutenção e Limpeza de Cache / Configurações

Quando houver necessidade de redefinir completamente o índice ou restaurar preferências padrão:

1. Fechar o aplicativo **Burn**.
2. Abrir o PowerShell e remover os arquivos locais de cache/configuração:
   ```powershell
   Remove-Item "$env:LOCALAPPDATA\Burn\index_cache.bin" -ErrorAction SilentlyContinue
   # Opcional: para restaurar também tema e filtros padrão
   Remove-Item "$env:LOCALAPPDATA\Burn\config.json" -ErrorAction SilentlyContinue
   ```
3. Reabrir `burn.exe`. O índice será reconstruído automaticamente do zero.

---

### 5.5 Procedimento E — Uso de Unidades de Rede (ex.: `U:\`)

1. Unidades de rede iniciam desmarcadas por padrão para evitar lentidão inicial e sobrecarga na rede.
2. Para consultar arquivos em uma unidade mapeada, clicar no botão correspondente (ex.: `U: (Rede)`) na barra de unidades.
3. Aguardar a atualização de status na barra inferior.
4. Ao finalizar a consulta em rede lenta, recomenda-se desmarcar novamente a unidade caso não seja necessária nas buscas rotineiras.

---

## 6. Matriz de Resolução de Problemas (Troubleshooting)

| Sintoma / Ocorrência | Causa Provável | Ação Corretiva |
|---|---|---|
| Arquivo recém-criado não aparece na busca | Índice em cache anterior à criação do arquivo | Pressionar `F5` (Reindexar) |
| Arquivo oculto ou de sistema não é listado | Opção `Ocultos` desativada por padrão | Clicar em `Ocultos: NAO` para mudar para `Ocultos: SIM` |
| Unidade de rede (`U:\`) não retorna itens | Unidade desativada ou desconectada no Windows | Verificar acesso no Explorer e ativar `U: (Rede)` na barra |
| Aplicativo inicia lento ou com itens obsoletos | Cache `index_cache.bin` corrompido ou muito antigo | Executar o **Procedimento D** (limpeza de cache) |
| Aviso do Windows SmartScreen na primeira execução | Executável compilado internamente sem certificado comercial | Confirmar hash SHA-256 com a TI e selecionar *Mais informações → Executar assim mesmo* |
| Botão "Abrir" não abre um formato específico | Extensão sem aplicativo padrão associado no Windows | Clicar em **Pasta** (`Ctrl+Enter`) e escolher *Abrir com* no Explorer |

---

## 7. Segurança da Informação e Integridade

- O Burn opera em modo **somente leitura** sobre o sistema de arquivos do usuário (não cria, renomeia nem exclui arquivos fora de `%LOCALAPPDATA%\Burn\`).
- Nenhuma telemetria externa ou conexão de rede de saída é realizada pelo aplicativo.
- Em caso de atualização com falha, o **Rollback** consiste simplesmente em substituir `burn.exe` pela versão anterior armazenada no controle de releases e executar o **Procedimento D** caso o formato de cache tenha mudado.

---

## 8. Histórico de Revisões

| Versão | Data | Autor | Descrição da Alteração |
|---|---|---|---|
| `1.0` | `29/12/2026` | Equipe Burn | Emissão inicial do POP para a versão `v1.0.0` do aplicativo Burn. |
