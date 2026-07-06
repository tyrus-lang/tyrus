# Roadmap de segurança do rsts

Derivado de dicas genéricas de segurança para linguagens, filtrado e adaptado ao rsts. Itens marcados com `[x]` já estão implementados no código; `[ ]` é trabalho a fazer. Ao concluir um `[ ]`, marque-o e, se virar teste/código, referencie o arquivo.

## Contexto do rsts (o que muda a análise)

- Compila para **binário nativo via LLVM** (usando `inkwell`, wrapper seguro sobre a API do LLVM).
- É **memory-safe por ownership + borrow checker** (semântica Rust); **não tem Garbage Collector**.
- É **compilado, não interpretado**: **não existe `eval`** nem execução dinâmica de strings como código.
- Foco de uso: scripts, CLI, API e (futuro) web — domínios em que **entrada de usuário nunca é confiável**.

## 1. Geração de código LLVM

- [x] Bounds check antes de indexar arrays (`crates/rsts-codegen/src/arrays.rs`: `emit_array_bounds_check`), abortando via runtime em índice inválido.
- [x] Overflow aritmético com **trapping** por default: overflow, divisão por zero, expoente negativo, unwrap de `null` e range de narrowing passam por `rsts_panic` (ver `AGENTS.md`).
- [ ] Confirmar/gerar metadados `!dbg` (debug location) corretos, para o otimizador não descartar variáveis nem assumir caminhos impossíveis.
- [ ] Revisar TBAA (type-based alias analysis) à luz do `as`: garantir que casts não gerem aliasing indevido nem UB silencioso (o rsts não tem uniões nem `unsafe` no usuário, o que reduz o risco).
- [ ] Validar no IR que `alloca`/`mem2reg` não promovem ponteiros a variáveis fora de escopo (o borrow checker já previne isso no fonte; falta confirmar no código gerado).
- [ ] Testar o IR gerado com `-O2` e `-O3`: essas passagens assumem ausência de UB, então um erro na emissão de IR vira comportamento imprevisível.

## 2. Frontend e parser (lado Rust)

- [ ] Auditar e remover `unwrap()`/`expect()` em caminhos alcançáveis por entrada do usuário no parser/analyzer: um panic inesperado derruba o compilador/LSP (vetor de DoS em CI ou compilação remota).
- [x] **Limite de profundidade de recursão** no parser: `MAX_RECURSION_DEPTH` (contador `depth` + `enter_recursion`) em `parse_expr`/`parse_block`/`parse_type`, mais um cap no loop de tipos array `T[]` (que constrói tipo aninhado iterativamente e estouraria no `Drop`). Nesting adversário retorna erro limpo em vez de estourar a stack. Testes em `tests/unit/parser.rs`. O valor (32) é baixo de propósito: cada nível custa uma ladder inteira de frames grandes e uma stack de 2 MB (worker do LSP) estoura por volta de ~40 níveis.
- [ ] **Ainda aberto (mesma classe de DoS):** cadeias *iterativas* muito longas constroem AST profundo à esquerda (`1+1+...`, `a.b().c()...`) que estoura no `Drop`, e o limite de profundidade acima não pega (não são recursão de parse). Mitigação geral: **limite de tamanho de entrada / nº de tokens** (ver seção 5) e/ou `Drop` iterativo da AST.
- [ ] **Bug pré-existente descoberto (correção, não segurança):** `const x = (expr)` sem anotação de tipo falha, porque o handler de `const nome = (` assume arrow function e não faz backtrack para expressão entre parênteses. `const x: T = (expr)` funciona. Corrigir o atalho para backtrackear quando não for `=>`.
- [x] Parsing de HTTP e JSON usa crates testadas (`axum`, `serde_json`), não parser caseiro — evita HTTP request smuggling e a classe mais comum de CVEs de JSON.
- [x] `import` confinado à raiz do projeto: `module_loader::project_root` acha o diretório com `rsts.json` (ou a pasta da entry), e `resolve_module` rejeita qualquer módulo cujo caminho canonicalizado escape essa raiz (`../../etc/...`). Teste em `tests/unit/module_loader.rs`.

## 3. Sistema de tipos e semântica

- [x] Integer overflow é **trapping** por default (via `rsts_panic`); documentar/implementar wrapping explícito se/quando for oferecido.
- [x] Sem deref de ponteiro nulo: `T?`/`null` com narrowing e unwrap `!` que insere check em runtime (`rsts_panic` no `null`). O sistema de tipos impede o resto.
- [x] Memória não inicializada: análise de definite-assignment (`crates/rsts-core/src/definite_assignment.rs`) impede uso antes de atribuir.

## 4. `unsafe` e interop com LLVM (lado Rust)

- [ ] Auditar os blocos `unsafe` do `rsts-codegen` (interop com `inkwell`/LLVM): confinar em APIs seguras mínimas e comentar a invariante de cada um. O `rsts-core` está **sem `unsafe`** (manter assim).
- [x] Usa `inkwell` (wrapper seguro) em vez de `llvm-sys` cru, o que reduz risco de use-after-free e vazamento por ponteiros raw mal gerenciados.

## 5. Entrada de usuário no runtime (CLI / API / web)

- [x] Limites de tamanho de entrada: o parser rejeita acima de `MAX_TOKENS` (2M tokens) com erro limpo (`parse_program`), e o servidor HTTP limita o corpo de request a 2 MB (`MAX_REQUEST_BODY` → 413, default igual ao `DefaultBodyLimit` do Axum). Nota honesta: é um controle **geral** de DoS; não substitui o `Drop` iterativo da AST para a classe de cadeia longa da seção 2. **A fazer:** tornar o limite configurável por servidor/rota (ver `ROADMAP.md`, upload binário).
- [x] CRLF injection em headers de resposta: **sem superfície hoje** — o `HttpResponse` do runtime só tem `status` + `body` (não há header/cookie de resposta definido pelo usuário; o `content-type` é fixo). A única entrada de usuário que vira header é a config CORS, já validada por `.parse::<HeaderValue>()`/`HeaderName` (rejeita `\r\n`). **Requisito futuro:** quando a API expuser `setHeader`/cookies, validar/rejeitar `\r\n` no valor.
- [ ] Normalizar rotas do servidor HTTP contra path traversal (`/../../etc/passwd`): **N/A hoje** — o servidor é um router de API JSON e não serve arquivos do disco por rota. Reavaliar se/quando servir estáticos.
- [ ] Garantir validação UTF-8 na fronteira (entrada de rede/arquivo) e considerar normalização Unicode (NFC) em comparações sensíveis (ex.: autenticação por nome de usuário).

## 6. Concorrência e paralelismo

- [x] Data races são prevenidos pelo borrow checker (ownership) — mesma garantia do Rust; sem o UB que o LLVM assume em código single-thread.
- [ ] Definir e documentar o modelo seguro de estado compartilhado em servidores (imutável por default / canais / actors) e validar que globais mutáveis não corrompem estado sob requests concorrentes.

## 7. Stack e memória em processos longos

- [ ] Proteger contra stack overflow de recursão profunda no código gerado (scripts recursivos): stack size configurável por thread e/ou limite com erro amigável.
- [ ] Auditar a stdlib/runtime contra vazamento em daemons de longa duração: como não há GC, evitar ciclos de referência (`Rc`/refs circulares) que nunca são liberados.

## 8. Integração com o sistema (futuro — quando houver exec)

- [ ] **Futuro** (o rsts ainda não expõe exec de processo ao usuário): ao adicionar `spawn`/`exec`, usar `execvp` com **array de argumentos**, nunca shell string (`/bin/sh -c`) — evita command injection.
- [ ] **Futuro**: ao chamar binários por nome, exigir caminho absoluto ou PATH controlado (evita PATH injection); cuidado com `LD_PRELOAD` se o runtime carregar bibliotecas dinâmicas.

## 9. Distribuição e segredos

- [x] Segredos: sealed env (`.env` cifrado com `age`, ver `src/sealed_env.rs`) evita chaves hardcoded em texto no binário.
- [x] Runtime linkado como staticlib canônica (`librsts_runtime.a`), reduzindo o risco de substituição por um `.so` malicioso.
- [ ] Documentar que binário nativo é decompilável: não confiar em ofuscação e nunca embutir segredos em texto no código.

## 10. Testes de segurança (transversal)

- [ ] Fuzzing do parser, do compilador e do runtime (JSON/HTTP/CLI) com `cargo-fuzz`/libFuzzer alimentado por entradas malformadas.
- [ ] Rodar sanitizers (ASan, UBSan, TSan) sobre a suíte periodicamente — relevante porque o codegen tem `unsafe` e interage com LLVM.
- [ ] Documentar qual UB a linguagem proíbe (por ser memory-safe, essencialmente todo) e onde há trapping explícito.
