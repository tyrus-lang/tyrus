# Ecossistema de editores da rsts

## Objetivo

Manter toda a inteligência da linguagem centralizada no compilador e no `rsts-lsp`, para que VS Code, Neovim, Zed e (talvez) IntelliJ consumam os mesmos recursos sem duplicar lógica nem redigitar listas (keywords, tipos, operadores). Adicionar um editor deve ser "plugar o cliente LSP + mais um alvo do gerador", nunca copiar regra de linguagem.

## Princípio: fonte única

- A fonte de verdade é o **compilador** (`crates/rsts-core`): léxico, parser, AST, tipos, borrow checker e diagnósticos. O `rsts-lsp` consome o compilador; os editores consomem o LSP. Nenhuma extensão contém regra semântica, parser ou checker próprio.
- Todo artefato **estático** de editor (gramática de realce, snippets de keyword, tabelas de lexer) é **gerado ou derivado** do léxico do compilador, nunca mantido à mão em cada editor. Ex.: `RESERVED_FUTURE` em `crates/rsts-core/src/keywords.rs` é a fonte das palavras reservadas para todos os editores.

## Estrutura do repositório (mantida — já é a idiomática do Rust)

```text
rsts/                      # workspace Cargo
├── Cargo.toml             # pacote raiz `rsts` (CLI) + [workspace]
├── src/                   # fonte do binário CLI (main.rs, sealed_env.rs)
├── crates/
│   ├── rsts-core/         # lexer, parser, AST, análise, tipos, borrow checker, diagnósticos
│   ├── rsts-codegen/      # geração de LLVM IR / código nativo
│   ├── rsts-lsp/          # Language Server (consome core/fmt/lint)
│   ├── rsts-fmt/          # formatador oficial
│   ├── rsts-lint/         # linter (regras de qualidade/arquiteturais/HTTP/REST)
│   ├── rsts-runtime/      # runtime / staticlib
│   └── rsts-validators/   # validator decorations
├── editors/
│   └── vscode/            # cliente VS Code (futuro: zed/, neovim/, intellij/)
├── scripts/               # rsts, code
└── __roadmap__/, *.md     # docs e roadmaps
# exemplos executáveis vivem em ../hello-rsts (repo separado, ver AGENTS.md)
```

Decisão avaliada: **não renomear** `crates/rsts-core` → `compiler/` etc. O layout de workspace com `crates/rsts-*` é o padrão idiomático (rust-analyzer, ripgrep, Deno) e alinha nome-do-crate com a pasta. Não há `docs/`/`examples/`/`tests/` no topo porque testes ficam dentro de cada crate (convenção Rust), docs são os `.md` + `__roadmap__`, e exemplos moram em `../hello-rsts`.

## Responsabilidades

### `crates/rsts-core` (compilador / front-end)

Lexer, parser, AST, resolver, symbol table, type checker, borrow checker e diagnósticos. **Não** depende de LSP, VS Code, formatter, linter nem de extensões. É a fonte única do léxico e da semântica.

### `crates/rsts-codegen` e `crates/rsts-runtime`

Geração de LLVM IR / código nativo e o runtime/staticlib.

### `crates/rsts-lsp`

Consome o compilador e expõe via LSP: diagnostics, hover, completion, go to definition, rename, references, semantic tokens, code actions, auto-import, signature help, e integração com formatter e linter.

### `crates/rsts-fmt` e `crates/rsts-lint`

Formatação oficial (lê `rsts-fmt.json`, usa parser/AST, preserva semântica) e regras de qualidade/arquiteturais (lê `rsts-lint.json`, produz diagnostics e quick fixes).

### `src/` (binário CLI `rsts`)

Parsing de argumentos e orquestração dos comandos (`build`, `check`, `run`, `fmt`, ...). Mantém-se fino; `sealed_env.rs` é o único módulo extra por ser glue específico da CLI (chaves `age`, fingerprint, IO no config do usuário), sem lógica de linguagem.

### `editors/*`

Apenas: registrar a linguagem, realce estático (gerado), snippets, iniciar/conectar ao `rsts-lsp` e expor comandos do editor. **Nenhuma regra de linguagem.**

## Realce de sintaxe em fonte única (duas camadas)

O realce vem de duas camadas complementares, ambas derivadas do léxico do compilador:

1. **Semantic tokens via LSP** — o realce preciso e editor-agnóstico. O `rsts-lsp` já expõe semantic tokens (hoje só `parameter`). Classificar keywords/reservadas/tipos como semantic tokens vindos da mesma análise dá realce **idêntico e sempre em sincronia** em qualquer editor com cliente LSP.
2. **Gramáticas estáticas geradas (fast-paint)** — colorem no instante que o arquivo abre e quando o LSP está fora. Cada editor tem seu formato (TextMate no VS Code, Tree-sitter no Zed/Neovim, tabelas no IntelliJ), mas todas são **geradas** por um codegen em Rust (`xtask`) que faz `use rsts_core::keywords` direto — type-safe, sem parsear código, compartilhando a lista exata. Modo `--write` (gera) e `--check` (falha no CI se divergiu).

## Fluxo ideal

```text
Editor (VS Code / Neovim / Zed / IntelliJ)
  ↓  cliente/extensão fina
rsts-lsp
  ↓
crates/rsts-core (+ codegen / fmt / lint)
```

## Fases

### Fase 1 — Consolidar o VS Code — **CONCLUÍDA**

- [x] Extensão é cliente fino: diagnostics/hover/completion já vinham do LSP; auditado, sem regra de linguagem client-side.
- [x] **Formatting via LSP**: o `rsts-lsp` passou a implementar `textDocument/formatting` chamando `rsts_fmt::format_source` (edit de documento inteiro), com a capability condicionada a `rsts.format.enable` (passado via `initializationOptions`). A extensão removeu o provider manual que fazia `spawn` do `rsts fmt` (CLI) e todo o glue de subprocess (~90 linhas). Núcleo testável extraído em `positions::format_document_edits` com testes.
- [x] O realce estático passou a ser saída **gerada** (Fase 3): o pattern de reservadas do TextMate é gerado pelo `xtask`, não editado à mão.

### Fase 2 — Fortalecer o `rsts-lsp` — **CONCLUÍDA**

- [x] **Semantic tokens**: legend estendida com `keyword` (além de `parameter`); o handler emite `keyword` para palavras reservadas-futuras no range exato, via `rsts_core::keywords` (fonte única), excluindo acesso a membro (`obj.get`) como a gramática. Escopo mapeado no `package.json` (`keyword` -> `keyword.other.reserved.rsts`). Núcleo testável em `positions::{reserved_keyword_ranges, encode_semantic_tokens}` com testes. **Decisão de escopo:** só as reservadas-futuras (que lexam como `Ident`); keywords ativas ficam com a gramática rica do TextMate — emiti-las como um único tipo `keyword` achataria a granularidade de cor no VS Code. Ampliar para mais categorias é a Fase 8.
- [x] **`references`** e **`rename`**: resolvem o símbolo em `symbol_at` e coletam ocorrências (declaração + referências) num helper testável `positions::symbol_occurrence_ranges`, uniforme para todo tipo de símbolo — **parâmetros inclusive** (usos de parâmetro já resolvem via `references`; não há limitação aqui). O `rename` recusa novo nome reservado (erro `E0003`-consistente).
- [x] **`signature_help`**: adicionado campo `range` (do callee ao `)`) em `CallSite` no `rsts-core` para achar a chamada mais interna sob o cursor; parâmetro ativo em `positions::signature_active_parameter` (testado), nomes via `call_parameter_names`.
- [x] `code_action` e **auto-import** já existiam (`imports.rs` + code actions + completion).
- [x] Formatação via `rsts-fmt` pelo LSP (Fase 1) e diagnostics do `rsts-lint` pelo LSP (já existia em `backend.rs`).
- [x] **`references`/`rename` cross-file** (símbolos exportados/importados): `Backend::resolve_symbol_target` mapeia o símbolo sob o cursor para `(arquivo de definição, nome exportado)` (ou `None` para local/`rsts:` nativo); `Backend::{project_rsts_files, cross_file_occurrences}` varrem o projeto e a lógica pura `positions::cross_file_occurrences_in` agrega as ocorrências por arquivo. Semântica de alias implementada e testada: no rename, `import { foo as bar }` só reescreve o especificador `foo` (o alias `bar` e seus usos ficam); `import { foo }` reescreve especificador + usos; nas references, os usos do alias também aparecem. Símbolo local continua single-file (correto). Range do nome importado via `positions::imported_specifier_range`. A varredura é ancorada no projeto: `workspace::nearest_project_root` sobe até o `rsts.json` mais próximo (fallback: workspace do editor, depois a pasta do arquivo), então em monorepo a busca fica dentro de um projeto só. O workspace é usado automaticamente (o editor manda a pasta no `initialize`); o dev não configura nada.

### Fase 3 — Codegen em Rust (xtask) das gramáticas — **CONCLUÍDA**

- [x] Crate `xtask` no workspace, dependendo de `rsts-core`. `cargo run -p xtask` gera; `cargo run -p xtask -- --check` verifica.
- [x] Gera o `match` do pattern `keyword.other.reserved.rsts` do TextMate a partir de `RESERVED_FUTURE`, por substituição cirúrgica (troca só o valor de `match`, preserva o resto do JSON byte a byte). O comentário do pattern na gramática avisa que é gerado e não deve ser editado à mão.
- [x] Modo `--check` **e** teste `grammar_is_in_sync_with_reserved_future` (roda em `cargo test --workspace`) que falha se a gramática divergiu da fonte — round-trip verificado (drift detectado + regenerado idêntico).
- [x] Fluxo documentado; `scripts/code` regenera a gramática antes de empacotar a extensão. Editar só `keywords.rs` e rodar o gerador; nunca editar o `match` gerado.
- [x] Alvo Zed (`queries/highlights.scm` do tree-sitter) adicionado ao mesmo `xtask`. IntelliJ/WebStorm não tem artefato estático (usa LSP4IJ), então não há alvo a gerar lá.

### Fase 4 — Estabilizar a API pública de tooling do `rsts-core` — **CONCLUÍDA**

- [x] Documentada a superfície pública estável no `//!` de `crates/rsts-core/src/lib.rs`: `analysis::analyze`/`analyze_with_context`, `DocumentAnalysis::{symbol_at, type_at}`, `parser::Parser`/`ast`, `lexer::{lex, lex_spanned}`, `keywords` (léxico), `resolve_import_path`/`module_loader`. Deixa explícito que fmt/lint/codegen são crates separados que consomem este, e que o core não depende de editor/LSP. A camada já existia; o trabalho foi nomear/documentar.

### Fase 5 — Neovim — **CONCLUÍDA**

- [x] `editors/neovim/` com `ftdetect/rsts.vim` (filetype), `syntax/rsts.vim` (realce base **gerado** pelo `xtask` a partir do léxico) e `README.md` com a config de cliente LSP (`vim.lsp.config`/`vim.lsp.start`). Neovim ganha o conjunto completo de features via `rsts lsp` (incl. rename/references/signature help/semantic tokens) + realce base. Sem Tree-sitter: o realce base vem do `syntax/`, o semântico dos semantic tokens do LSP (Neovim 0.9+). Config-only, então é usável de fato.

### Fase 6 — Zed — **QUASE COMPLETA** (falta só build no Zed)

- [x] `editors/zed/` com `extension.toml` (registra o `rsts lsp` **e** referencia a grammar), `languages/rsts/config.toml` (`grammar = "rsts"`), `Cargo.toml` e `src/lib.rs` (padrão de extensão do Zed) + `README.md`. Excluído do workspace Cargo (crate WASM à parte).
- [x] **`tree-sitter-rsts` autorada e verificada**: `editors/tree-sitter-rsts/grammar.js` + parser gerado + `queries/highlights.scm` (gerado pelo `xtask`). **Validada contra o corpus inteiro do `hello-rsts` (64/64 arquivos parseiam sem erro)** e a query compila contra a grammar (`tree-sitter highlight`).
- **Ação do usuário (fora do repo):** antes de publicar, definir o `commit` em `[grammars.rsts]` no `extension.toml` (SHA publicado) e instalar/testar como dev-extension no Zed (GUI + `wasm32`, fora do CI). Não é trabalho de código pendente — é o passo de publicação/teste na máquina do usuário.

### Fase 7 — IntelliJ — **DIFERIDO** (documentado)

- [x] `editors/intellij/README.md` documenta a abordagem recomendada (consumir o `rsts lsp` via LSP4IJ, sem parser/checker próprio) e o escopo. Um plugin de fato é um projeto Kotlin/Gradle separado; fica para quando houver demanda (como o próprio roadmap previa).

### Fase 8 — Generalizar o léxico gerado — **CONCLUÍDA** (para os artefatos gerados de raiz)

- [x] Léxico expandido em `rsts_core::keywords`: `PRIMITIVE_TYPES` e `LITERAL_KEYWORDS` (subconjuntos de `ACTIVE_KEYWORDS`, com teste de consistência), além de `ACTIVE_KEYWORDS`/`RESERVED_FUTURE`.
- [x] O `xtask` gera três artefatos a partir do léxico, com teste de sincronização único: o pattern de reservadas do TextMate (VS Code), o `syntax/rsts.vim` inteiro (Neovim) e o `queries/highlights.scm` do Tree-sitter (Zed/nvim-treesitter — keyword/type/reserved lists via captura e `#any-of?`).
- [x] A gramática TextMate do VS Code **mantém** os patterns de keyword ativa escritos à mão de propósito: um único escopo gerado achataria a granularidade fina (control vs loop vs import). Só o pattern de reservadas é gerado lá.

## Regras importantes

- Nenhum editor implementa regra semântica, parser ou checker próprio.
- Todo diagnóstico vem do compilador, do `rsts-lint` ou do `rsts-lsp`.
- Todo formatter usa `rsts-fmt`; toda regra arquitetural vem do `rsts-lint`.
- Todo artefato estático de editor (gramática, snippets de keyword) é gerado a partir do léxico do compilador, nunca mantido à mão.

## Decisões

- **Layout mantido** em `crates/rsts-*` (idiomático do Rust); sem reorganização para `compiler/lsp/...`.
- **Fonte única em Rust**, não um arquivo de dados neutro: o parser/analyzer já dependem de `keywords.rs`, e um codegen em Rust compartilha os tipos diretamente, sem parsing frágil.
- **Codegen em Rust (xtask)**, não em Node: evita regex sobre código-fonte, dá type-safety e roda no mesmo `cargo`/CI dos demais checks.
- **Ordem Neovim antes de Zed**: suporte a Neovim é quase de graça (cliente LSP + ftdetect) e valida cedo que o LSP é editor-agnóstico.
- O foco imediato é **fortalecer o `rsts-lsp`** e garantir que toda inteligência fique fora das extensões.
