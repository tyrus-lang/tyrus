# Plano: palavras reservadas (keywords) do rsts

## Objetivo

Reservar **todas** as keywords da linguagem para que não possam ser usadas como identificador de declaração (`const`, `let`, `var`, parâmetro, função, tipo, enum, binding de import, variável de laço, captura de `catch`/`match` etc.). Ao encontrar uma keyword nessas posições, o compilador deve emitir um erro claro no padrão `rustc` (code estável, range no token exato, `^^^^`, `help:`), distinguindo dois casos:

- **Keyword implementada**: `X is a reserved keyword in rsts and cannot be used as an identifier`.
- **Keyword reservada para uso futuro** (ainda não implementada, ex.: `and`, `or`, `class`): `X is reserved for future use in rsts and cannot be used as an identifier`.

## Estado atual (diagnóstico)

- O lexer (`crates/rsts-core/src/lexer.rs`) usa `logos`. Keywords ativas são `#[token("...")]` e viram variantes de `Token`; qualquer outra palavra alfanumérica cai na regra genérica `Ident(String)`.
- Consequência: `const interface = 1` já falha (é `Token::Interface`), mas `const and = 1`, `const class = 1`, `const public = 1` **passam**, pois `and`, `class`, `public` lexam como `Ident`.
- O parser lê nomes de binding de forma ad-hoc em muitos pontos, com o padrão `Some(Token::Ident(name)) => name.clone()`, retornando `Result<_, String>`. Existe `token_ranges: Vec<Range<usize>>` com o span exato de cada token e a função `keyword_text(&Token) -> Option<&str>` que mapeia token de keyword -> texto.
- Erros `String` do parser são embrulhados num diagnóstico genérico `E0002` sem code próprio, sem `help` e sem related (`analysis.rs`), o que não atende ao padrão de qualidade de diagnósticos do projeto.

## Escopo

**Dentro do escopo**: reserva de keywords em posições de **binding/declaração** e (fase secundária) em posição de **referência** de expressão.

**Fora do escopo** (permanecem permissivos, como em TS/JS):

- Nome de membro após `.` (`obj.class`, `foo.default`).
- Chave de object literal (`{ class: 1, type: "x" }`).
- Nome de propriedade em tipo/interface.
- Conteúdo de string/template.

**Fora do escopo (outra funcionalidade)**: proteção contra shadowing de globais do runtime (`console`, `fetch`, `sleep`, `process`, `env`). Isso não é keyword, é binding global e será tratado em roadmap próprio.

## Catálogo de keywords

### A. Já ativas (mensagem "reserved keyword")

Já são `Token`; hoje falham com mensagem genérica. Passarão a falhar com a mensagem e o range corretos.

`const`, `let`, `if`, `else`, `return`, `while`, `for`, `of`, `in`, `break`, `continue`, `do`, `switch`, `case`, `default`, `throw`, `try`, `catch`, `finally`, `function`, `async`, `typeof`, `import`, `export`, `interface`, `enum`, `type`, `from`, `as`, `extends`, `new`, `readonly`, `null`, `true`, `false`, `match`, `when`, `void`, `unknown`, `never`, `boolean`, `string`, `i32`, `i64`, `i128`, `isize`, `u32`, `u64`, `u128`, `usize`, `f32`, `f64`, `f128`.

### B. Reservadas para uso futuro (mensagem "reserved for future use")

Hoje lexam como `Ident` e passam. Serão bloqueadas nas posições de binding.

`abstract`, `and`, `asserts`, `await`, `class`, `constructor`, `debugger`, `declare`, `delete`, `get`, `implements`, `infer`, `instanceof`, `intrinsic`, `is`, `keyof`, `module`, `namespace`, `or`, `out`, `override`, `package`, `private`, `protected`, `public`, `require`, `satisfies`, `set`, `static`, `super`, `this`, `unique`, `var`, `with`, `yield`.

### Observações de classificação

- Reserva-se apenas o que é (ou será) keyword do rsts. Nomes de tipo do TS que o rsts **não tem** (`number`, `any`, `object`, `symbol`, `bigint`, `undefined`) **não** são reservados: o rsts usa `i32`/`f64`, `unknown`, records e `null`/`T?`, então essas palavras são identificadores comuns (inclusive `number` é o prompt do `rsts:cli`).
- `keyof` e `infer` já são usados contextualmente pelo parser como operadores de tipo; como a reserva só vale em posição de binding, o uso contextual continua funcionando.
- `and`/`or` são operadores lógicos planejados do rsts: reservar **agora**, antes de implementar, evita breaking change em código futuro.
- Keywords contextuais internas do rsts (`mut`, `Array`, `test`) **não** entram nesta reserva no primeiro momento, para não quebrar seu uso contextual; reavaliar em fase posterior (ver "Decisões").

## Fases

### Fase 0 — Fonte única da verdade — **CONCLUÍDA**

- [x] Criar módulo `crates/rsts-core/src/keywords.rs` com:
  - [x] `RESERVED_FUTURE: &[&str]` (categoria B) em ordem alfabética.
  - [x] `fn reserved_kind(name: &str) -> Option<ReservedKind>` onde `ReservedKind` distingue `Active` de `Future` (+ `is_reserved_future`).
  - [x] Categoria A como `ACTIVE_KEYWORDS: &[&str]` (por nome). Optei por não reusar `keyword_as_name` (é token->texto, não indexável por nome); o risco de duplicação é coberto por teste de drift que lexa cada palavra.
- [x] Exportar o módulo em `lib.rs`.
- [x] Testes de consistência: listas ordenadas, sem sobreposição, cada ativa lexa para token não-`Ident` e cada futura ainda lexa como `Ident`.

### Fase 1 — Erro estruturado do parser — **CONCLUÍDA**

- [x] Introduzir `ParseError { message: String, code: Option<&'static str>, span: Option<Range<usize>>, help: Vec<String> }` em `parser.rs`.
- [x] `impl From<String>`/`From<&str>` + `Display` para preservar todos os `return Err(format!(...))` e usos de `?` existentes sem refatoração ampla.
- [x] Trocar a assinatura de `parse_program` para `Result<Program, ParseError>`.
- [x] Ajustar o caller em `analysis.rs`: quando `ParseError` traz `code`/`span`/`help`, usar esses campos no `AnalysisDiagnostic`; caso contrário, manter o genérico `E0002` no token atual (comportamento atual inalterado).
- [x] Emitir o code estável **`E0003`** para keyword reservada (ativa e futura, mesmo code, mensagens distintas). Emitido a partir do site `const`/`let` (Fase 3). É nativo do rsts (o rustc não tem code para "keyword como identificador") e agrupa com `E0001` (lexer) e `E0002` (parser), na lacuna entre `E0002` e `E0004`.

### Fase 2 — Helper central de binding — **CONCLUÍDA**

- [x] Adicionar `fn expect_binding_ident(&mut self, kind: BindingKind) -> Result<String, String>` no parser (o erro estruturado vai para o campo `pending_error`, preferido por `parse_program`; o `String` retornado mantém a propagação por `?`) que:
  - [x] Se o token atual é `Ident(name)` e `name ∈ RESERVED_FUTURE` -> erro "reserved for future use", `span` = range do token, `help` sugerindo renomear.
  - [x] Se o token atual é keyword ativa (`keyword_as_name` retorna `Some`) -> erro "reserved keyword", `span` = range do token, `help`.
  - [x] Caso contrário, consumir e devolver o nome.
- [x] `BindingKind` (variável, parâmetro, função, tipo, enum, import, catch) para refinar a mensagem genérica; todas as variantes são usadas após a Fase 3.
- [x] Plumbing: campo `pending_error`, wrapper `parse_program` sobre `parse_program_inner` (que voltou a `Result<_, String>`), caller `analysis.rs` já consumindo `code`/`span`/`help`.
- [x] Hardening do backtracking: `Mark { pos, pending_error }` + `mark()`/`reset()` substituem os `self.pos = checkpoint` crus, para que um `E0003` gravado num ramo especulativo abandonado não vaze para um erro posterior.

### Fase 3 — Aplicar nos sítios de binding — **CONCLUÍDA**

Cada `Some(Token::Ident(name)) => name.clone()` de **posição de declaração** foi trocado por `expect_binding_ident(...)` (ou `reject_reserved_name(...)` quando o nome já vem consumido). Sítios cobertos:

- [x] `const`/`let` — nome simples (`parse_item`, `parse_stmt`) e destructuring (`[a, b]`, `{ x, y }`). `var` não é token; cai no ramo futuro como `Ident`.
- [x] `function` — nome e parâmetros (inclusive destructuring de parâmetro `{...}`/`[...]`).
- [x] type alias, `interface` e type params `<T>` (membros/campos ficam permissivos).
- [x] `enum` — nome e nomes das variantes.
- [x] `import` — alias `as` via `expect_binding_ident`; sem alias, o nome importado é validado via `reject_reserved_name` (o nome de origem em si é referência, permissivo).
- [x] Variável de `for-of`/`for-in` via `reject_reserved_name`.
- [x] `catch`.
- [x] `match`/`when` — capturas `name` e `mut name`. **Falta** binding dentro de padrões de objeto/array do match (`{ k: bind }`, `[a, b]`), deixado por serem raros e o parser de padrões ser delicado.
- [x] **Não** alterado (permissivo): acesso a membro após `.`, chaves de object literal, nomes de campo/propriedade de tipo, nome de decorator `@`, alvo de `new`.

Fixtures/exemplos corrigidos por usarem nome reservado: `codegen.rs` (`number`->`count`), `semantic_failures.rs` (`set`->`assign`), `hello-rsts/bitwise` (`and`/`or`->`andResult`/`orResult`). Nenhum outro quebrou (a colisão de `number` com o prompt do `rsts:cli` foi resolvida tirando os nomes de tipo do TS da lista — ver "Decisões").

### Fase 4 — Referência em expressão — **CONCLUÍDA**

- [x] No `parse_primary`, quando o token é `Ident` de palavra reservada-futura em posição de valor (`const x = and;`), emitir `E0003` em vez de deixar cair em `E0425` "cannot find name". Isso também **resolve a antiga limitação do parâmetro de arrow**: `(and) => ...` e `and => ...` agora dão `E0003` (o `(and)` do backtrack vira expressão cujo primary é este identificador). Categoria A (keyword ativa) continua falhando como `E0002` na posição de valor — fora do escopo, pois já é rejeitada.
- [x] Member/property/keys continuam permitidos (parseados em caminhos distintos do primary).
- [x] `help:` passou a citar o nome (``rename `and` to ...``). Sem Quick Fix para `E0003`: não há substituição determinística (escolher outro nome é do usuário) — ver regra nova no `AGENTS.md`.

### Fase 5 — Testes — **CONCLUÍDA** (em `tests/unit/analysis.rs`)

- [x] Testes por categoria e por sítio de binding (function, param, type, interface, enum, destructure, for-of, import) e por referência/param de arrow, cobrindo:
  - [x] Range primário exatamente sobre o token da keyword (`^^^^`), com referência posterior ao mesmo identificador para travar regressão.
  - [x] Mensagem correta (reserved keyword vs reserved for future use) e `help:` presente.
- [x] Testes negativos: chave de object permissiva, nomes de tipo do TS (`number`/`object`) são identificadores comuns, e o leak do backtracking (`(x as f64) as i32` não dispara `E0003`).
- [x] Render end-to-end verificado (`render_diagnostic`): `error[E0003]` + `^^^` no token exato.
- [x] `cargo fmt --all -- --check`, `cargo test --workspace`, `cargo check --workspace --all-targets`.

### Fase 6 — Extensão do VS Code — **CONCLUÍDA**

- [x] Gramática TextMate: pattern `keyword.other.reserved.rsts` colore a categoria B em `syntaxes/rsts.tmLanguage.json`. Usa `(?<!\.)` para **não** colorir acesso a membro (`obj.get`), que é permissivo. Fonte da verdade continua sendo `RESERVED_FUTURE` (duplicação anotada no comentário do pattern).
- [x] Completion: nada a fazer — palavra reservada não entra em escopo, então o LSP nunca a sugere como identificador. (Sugerir keywords em posição de sintaxe válida fica como melhoria opcional futura.)
- [x] Hover/diagnóstico do LSP: **sem mudança de código**. `diagnostic_to_lsp`/`diagnostic_hover_markdown` já convertem qualquer `AnalysisDiagnostic` (code/range/message/related/help), então o `E0003` aparece no editor automaticamente via análise compartilhada.
- [x] `npm run check` e `npm run build` em `editors/vscode` passam.

### Fase 7 — Documentação — **CONCLUÍDA**

- [x] Seção "Reserved keywords" no `README.md` (dentro de "Language Reference", após "Variables"): explica que keyword não pode ser identificador, mostra o erro `E0003`, lista a categoria B, registra as posições permissivas (chave de object, acesso a membro) e deixa claro que os nomes de tipo do TS ausentes (`number` etc.) não são reservados.
- [x] É erro de compilação, então **não** há exemplo executável em `../hello-rsts` (exemplos rodam com sucesso); a cobertura fica nos testes do compilador (`tests/unit/analysis.rs`).

## Próximo passo (fora deste roadmap)

- A unificação da lista de reservadas em fonte única para múltiplos editores (VS Code, Neovim, Zed, IntelliJ) — via semantic tokens no LSP e codegen em Rust — está planejada em [`implemented-editors-plan.md`](implemented-editors-plan.md). A Fase 6 aqui deixou o pattern do TextMate escrito à mão; a Fase 3 daquele roadmap o substitui por saída gerada de `RESERVED_FUTURE`.

## Decisões

- **Reservar só keyword real do rsts**: nomes de tipo do TS que o rsts não tem (`number`, `any`, `object`, `symbol`, `bigint`, `undefined`) **não** são reservados. Reservá-los não protege construção nenhuma (o rsts usa `i32`/`f64`, `unknown`, records, `null`/`T?`) e só bloqueia identificadores legítimos — `number`, por exemplo, é o prompt do `rsts:cli`. Ficam reservadas apenas as keywords ativas e as futuras de fato (`and`, `or`, `class`/OOP, operadores).
- **Code de diagnóstico**: `E0003`, único para keyword ativa e reservada para o futuro (a mensagem distingue os dois casos).
- **Keywords contextuais internas** (`mut`, `Array`, `test`): **fora** deste recurso. Não fazem parte da lista TS + `and`/`or`; `Array` pertence à proteção de globais (outro roadmap) e `test` é nome comum demais. `mut` fica como única candidata a revisita futura.
