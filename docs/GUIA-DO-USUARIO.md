# Guia do Usuário — Burn

Bem-vindo ao **Burn**! Este guia prático mostra como encontrar qualquer arquivo no seu computador Windows em segundos.

---

## 1. Conhecendo a Tela Principal

```text
+--------------------------------------------------------------------------------------+
| BURN v1.0.0 | Busca Instantânea   [Ocultos: NAO] [Tema Claro] [Detalhes] [Reindexar] |
| +----------------------------------------------------------------------------------+ |
| | BUSCAR  relatorio 2026 ext:pdf d:                                       [Limpar] | |
| +----------------------------------------------------------------------------------+ |
| [Todos] [Pastas] [Documentos] [Planilhas] [Imagens] [Código] ...   Ordenar: [Relev.] |
| Unidades: [C:] [D:] [A:] [U: (Rede)]                                                 |
+------------------------------------------------------+-------------------------------+
| [PDF ] Relatorio_Financeiro_2026.pdf      [Abrir][P] | [DOC] Documentos              |
|        D:\Documentos\Financeiro                      | Relatorio_Financeiro_2026.pdf |
|------------------------------------------------------| [Abrir] [Explorer] [Copiar]   |
| [XLS ] relatorio_2026_vendas.xlsx           2,4 MB   |                               |
|        D:\Planilhas                  29/12/2026 10h  | Unidade:   D:\                |
|------------------------------------------------------| Tamanho:   1,2 MB             |
| [DIR ] Relatorios_2026                       Pasta   | Modificado: 29/12/2026 11:15  |
|        C:\Users\Equipe                               | Caminho: D:\Documentos\...    |
|                                                      |                               |
|                                                      | Prévia Rápida (para TXT/LOG)  |
+------------------------------------------------------+-------------------------------+
| Índice pronto: 342.180 itens em 4,2s | 3 resultados em 2,14 ms     Atalhos: Ctrl+F   |
+--------------------------------------------------------------------------------------+
```

---

## 2. Como Pesquisar de Forma Rápida

1. **Abra o `burn.exe`:** A barra de busca já inicia focada — basta começar a digitar imediatamente.
2. **Digite palavras-chave em qualquer ordem:**
   - Exemplo: `nota fiscal março` encontra `Março_2026_Nota_Fiscal_Cliente.pdf`.
3. **Veja os trechos destacados:** Os caracteres que bateram com sua pesquisa acendem em laranja/dourado tanto no nome quanto no caminho.
4. **Filtre com 1 clique:**
   - Use os botões de categoria (**Documentos**, **Planilhas**, **Imagens**, **Pastas**, etc.).
   - Clique nas unidades (`C:`, `D:`, `A:`, `U: (Rede)`) para ativar ou desativar discos na busca.

---

## 3. Filtros Avançados na Barra de Busca

| O que você precisa | Digite na barra |
|---|---|
| Apenas PDFs | `ext:pdf` ou `*.pdf` |
| PDFs ou planilhas Excel | `ext:pdf,xlsx` |
| Apenas no disco `D:` | `d: orcamento` |
| Apenas pastas chamadas "Backup" | `dir: backup` |
| Arquivos maiores que 50 MB | `>50mb` |
| Arquivos menores que 100 KB | `<100kb` |
| Arquivos dentro de uma pasta específica | `path:projetos\burn` |
| Nome com espaços exatos | `"ata de reuniao"` |

---

## 4. Ações Imediatas sobre o Arquivo Encontrado

Ao clicar em um resultado (ou navegar com `↑` / `↓`), você pode:
- **Abrir o arquivo:** pressione `Enter`, dê **duplo clique** na linha ou clique em **Abrir**.
- **Abrir a pasta com o arquivo já selecionado no Explorer:** pressione `Ctrl + Enter` ou clique em **Pasta** / **Mostrar no Explorer**.
- **Copiar o caminho completo:** pressione `Ctrl + Shift + C` ou clique em **Copiar**.
- **Ler o conteúdo sem abrir outro programa:** arquivos de texto (`.txt`, `.log`, `.sql`, `.csv`, `.json`, `.md`, `.ini`, código-fonte) exibem uma **Prévia Rápida** automática no painel direito!

---

## 5. Perguntas Frequentes (FAQ)

**1. O Burn altera ou apaga meus arquivos?**
Não. O Burn realiza exclusivamente leitura de metadados para indexação e prévia segura de texto. Nenhuma operação de exclusão ou modificação de arquivos do usuário existe no aplicativo.

**2. Por que minha unidade de rede (`U:\`) não foi indexada automaticamente?**
Para manter a abertura instantânea e evitar tráfego desnecessário na rede corporativa, unidades mapeadas iniciam desmarcadas. Basta clicar no botão **`U: (Rede)`** na barra de unidades quando desejar incluí-la.

**3. Criei um arquivo novo agora e ele ainda não apareceu. O que fazer?**
Pressione **`F5`** (ou clique em **Reindexar**) para atualizar o índice imediatamente.

**4. Onde ficam salvas minhas preferências e o cache?**
Em `%LOCALAPPDATA%\Burn\`:
- `config.json` (tema, painel lateral, pastas excluídas)
- `index_cache.bin` (índice em cache)
