# Integração com editores: realce em fonte única

## Objetivo

Fornecer realce de sintaxe e diagnósticos consistentes em vários editores (VS Code, Zed e, talvez, IntelliJ) a partir de uma **única fonte de verdade** — o léxico que o compilador possui — sem redigitar listas de keywords por editor. Adicionar um editor novo deve ser "mais um alvo do gerador + plugar o cliente LSP", nunca uma cópia da lista.

## Princípio

- **Fonte única = o léxico do compilador** (`crates/rsts-core/src/keywords.rs` e, no futuro, o léxico completo: keywords ativas, reservadas, tipos primitivos, operadores). Todo artefato de editor é **gerado ou derivado**, nunca duplicado à mão.
- Duas camadas complementares, como em projetos sérios de linguagem: (1) **semantic tokens via LSP** para realce preciso e editor-agnóstico; (2) **gramáticas estáticas geradas** para fast-paint antes de o LSP conectar.

## Arquitetura

### Camada 1 — Semantic tokens (LSP)

- O `rsts-lsp` já expõe semantic tokens (hoje só `parameter`, em `crates/rsts-lsp/src/server.rs`). É editor-agnóstico: qualquer editor com cliente LSP (VS Code, Zed, IntelliJ) recebe o **mesmo** realce, sempre em sincronia com a análise.
- Classificar palavras reservadas (e, no futuro, as demais categorias léxicas) como semantic tokens vindos da **mesma** análise que possui `RESERVED_FUTURE`. Zero lista replicada por editor.

### Camada 2 — Gramáticas estáticas geradas (fast-paint)

- Semantic tokens chegam depois que o LSP conecta; a gramática colore no instante em que o arquivo abre e quando o LSP está fora.
- Cada editor tem seu formato: VS Code → TextMate (JSON); Zed → Tree-sitter `highlights.scm`; IntelliJ → tabelas de lexer.
- **Codegen em Rust** (`xtask` no workspace) que faz `use rsts_core::keywords` direto — type-safe, sem parsear código-fonte, compartilhando a lista exata — e emite o artefato de cada editor. Modo `--write` (gera) e `--check` (falha no CI se divergiu). É o padrão do rust-analyzer.

## Fases

### Fase A — Semantic tokens para palavras reservadas

- [ ] Estender a legend de semantic tokens do `rsts-lsp` com o tipo apropriado (ex.: `keyword`), além do `parameter` atual.
- [ ] Emitir esse token para toda ocorrência de palavra reservada (ativa e futura) na análise, no range exato do token.
- [ ] Registrar `semanticTokenTypes`/`semanticTokenScopes` no `package.json` da extensão VS Code.
- [ ] Testes cobrindo a emissão do token no range correto.

### Fase B — Codegen em Rust (xtask) para gramáticas

- [ ] Criar crate/binário de codegen no workspace (`xtask` ou `tools/editor-gen`) dependendo de `rsts-core`.
- [ ] Gerar o pattern de reservadas do TextMate (`keyword.other.reserved.rsts`) a partir de `RESERVED_FUTURE`, substituindo o pattern hoje escrito à mão (ver `keywords.md` Fase 6). Usar região marcada por sentinelas no JSON, ou geração total do artefato.
- [ ] Modo `--check` no CI que falha se a gramática divergiu da fonte.
- [ ] Documentar o fluxo: editar só `keywords.rs`, rodar o gerador; nunca editar o artefato gerado à mão.

### Fase C — Zed

- [ ] Estrutura `editors/zed/` com a extensão da linguagem rsts.
- [ ] Cliente LSP apontando para o `rsts-lsp` (semantic tokens + diagnósticos, incluindo `E0003`).
- [ ] Alvo no codegen que gera o `highlights.scm` (Tree-sitter) a partir do léxico.
- [ ] Empacotamento/instalação documentados (análogo ao `scripts/code` do VS Code).

### Fase D — IntelliJ

- [ ] Avaliar o caminho: plugin LSP (semantic tokens) vs. lexer nativo do IntelliJ.
- [ ] Alvo no codegen para as tabelas/keywords do IntelliJ, se o caminho nativo for escolhido.

### Fase E — Generalizar o léxico (quando útil)

- [ ] Expandir a fonte única além das reservadas: keywords ativas, tipos primitivos e operadores.
- [ ] Migrar as demais seções da gramática TextMate (e dos outros editores) para geração, reduzindo edição manual ao mínimo.

## Relação com `keywords.md`

- A Fase 6 de `keywords.md` colocou o pattern de reservadas na gramática TextMate **à mão** (duplicação consciente de `RESERVED_FUTURE`). A Fase B deste roadmap substitui esse pattern por **saída gerada** (mesmo conteúdo, agora derivado da fonte).
- A Camada 1 (semantic tokens) torna o realce preciso e independente de gramática; as gramáticas passam a ser apenas fast-paint.

## Decisões

- **Fonte única em Rust**, não um arquivo de dados neutro: o parser/analyzer já dependem de `keywords.rs`, e um codegen em Rust compartilha os tipos diretamente, sem parsing frágil de código.
- **Codegen em Rust (xtask)**, não em Node: evita regex sobre código-fonte, dá type-safety e roda no mesmo `cargo`/CI dos demais checks.
