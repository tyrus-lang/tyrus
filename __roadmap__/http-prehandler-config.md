# Plano: `preHandler`, `config` tipado e `@statusCode` no runtime HTTP

Recurso derivado da discussão de design de rotas. Objetivo: rotas com uma cadeia de `preHandler` (guards que rodam antes do controller e podem abortar retornando um `HttpResponse`), um objeto `config` totalmente tipado por rota (`bodyLimit`, `rateLimit`, …) e um novo Validator Decoration `@statusCode` para validar códigos HTTP (100–599). Itens `[x]` estão implementados; `[ ]` é trabalho a fazer.

## Decisões de design (fechadas)

- `preHandler: PreHandler[]`, onde `PreHandler = (req: HttpRequest) => HttpResponse | void`. Retornar `HttpResponse` **aborta** a cadeia e é a resposta enviada; retornar `void` (cair no fim) **passa** para o próximo `preHandler` ou para o controller. Nome mantido como `preHandler` (Fastify), não `middlewares`, porque é estritamente pré-handler.
- Quem "responde" é o **runtime**, num único escritor (`crates/rsts-runtime/src/http.rs`), o mesmo caminho que já serializa o retorno de qualquer handler. Não há `reply.send()` disparado pelo `preHandler`; ele apenas retorna um valor. Isso elimina por construção o double-send e o guard `if (reply.sent)`.
- `config` é uma **interface tipada** (`RouteConfig`), não um objeto solto: hover/completion via LSP em cada chave. Começa com `bodyLimit: usize` e `rateLimit: { max: u32; timeWindow: string }`.
- `config.bodyLimit` por rota **sobrescreve** o default do servidor (2 MB, igual ao `DefaultBodyLimit` do Axum). Sem rota → herda o default.
- Status HTTP no rsts é `u32` (não existe `u16` na linguagem). O range válido é 100–599, encapsulado no Validator Decoration `@statusCode` em vez de `@min(100) @max(599)` repetido.

## Fase 1 — Validator Decoration `@statusCode`

- [x] Catálogo em `crates/rsts-core/src/validators.rs`: novo `ValidatorSpec { name: "statusCode", target: Numeric, required_args: &[], optional_args: STRING }`, em ordem alfabética, com descrição e default message. Como o LSP consome `validator_infos()`, hover/completion vêm de graça.
- [x] Validação em tempo de compilação de valor literal em `validate_literal_value`: `100..=599`.
- [x] Enforcement em runtime em `crates/rsts-codegen/src/validators.rs`: arms de inteiro e float emitindo o range check 100–599 (espelhando `@port`).
- [x] Testes: unidade em `rsts-core` (literal válido/ inválido + mensagem) e codegen.
- [x] `README.md`: linha na tabela de numeric validators; `hello-rsts` com exemplo executável e autoverificável.

## Fase 2 — `config` tipado (`bodyLimit`, `rateLimit`) só como contrato

- [x] Type checker aceita `config` no objeto de opções de rota (`check_http_route_config`/`check_http_route_rate_limit` em `crates/rsts-core/src/type_checker.rs`). Decisão de design: validação **inline** (como as demais opções de rota — `body`/`params`/`response` também são special-cased inline, não uma interface exportada), em vez de uma interface nativa `RouteConfig`. Fica coerente com o resto do contrato de rota e evita a máquina de módulo nativo/`Resolved*`/alias, que aqui seria overkill.
- [x] `config.bodyLimit` aceita **qualquer inteiro** (não `usize` estrito, porque `1024 * 1024` infere `i32`); `config.rateLimit` exige `max` (inteiro) e `timeWindow` (string). Sem efeito em runtime nesta fase — só contrato e diagnósticos. Codegen ignora `config` graciosamente (`_ => {}` em `http_route_contract`), verificado compilando uma rota real.
- [x] Testes: `semantic_success.rs` (config válido) e `semantic_failures.rs` (chave desconhecida `E0609`, `bodyLimit` tipo errado `E0308`, `rateLimit` sem `timeWindow` `E2741`, `max` tipo errado `E0308`), com ranges ancorados no campo ofensor. Exemplo em `hello-rsts/src/http/server.rsts`.
- [ ] LSP completion/hover das chaves de `config`: adiado para junto da Fase 3 (quando `bodyLimit` tiver efeito), evitando sugerir no editor uma chave que ainda não faz nada.

## Fase 3 — `config.bodyLimit` efetivo por rota + formato das strings

- [x] `bodyLimit` e `timeWindow` viram **string literal** com validação de formato em tempo de compilação (`crates/rsts-core/src/http_config.rs`): `bodyLimit` usa a crate `bytesize` (`"5mb"`, `"512kib"`, `"off"`; MB=SI/MiB=IEC); `timeWindow` usa um parser de duração hand-roll (~40 linhas, `"10s"`/`"1m"`/`"500ms"`/`"10 seconds"`). Diagnósticos `http-config-invalid-body-limit` e `http-config-invalid-time-window` com formato sugerido; não-literal → `E0308`.
- [x] Runtime aplica o limite **por rota**: `add_route`/`route_function!`/`rsts_http_router_all` recebem `body_limit: i64` (`-1` = default 2 MB, `0` = `off`/ilimitado, `> 0` = bytes), aplicado em `effective_body_limit` no `to_bytes`. Codegen extrai de `config.bodyLimit` (`http_route_body_limit`) e passa o i64 no registro FFI. Excesso → `413`.
- [x] Testes: `http_config.rs` (parsers), `semantic_success`/`semantic_failures` (formato/tipo), runtime `enforces_per_route_body_limit` (413 acima, 200 no default). Verificado end-to-end compilando um servidor com `bodyLimit: "10b"` e testando via `curl`.
- [x] `README` (seção de rotas, com o tradeoff de DoS do `"off"`) + exemplo em `hello-rsts/src/http/server.rsts` (`"5mb"`).
- [ ] **Adiado para tarefa própria**: completion LSP das chaves de `config`. Motivo honesto: **não existe completion para nenhuma chave de opção de rota hoje** (`handler`/`response`/`params`/…). Fazer só para `config` seria inconsistente. Isso é uma feature LSP separada ("completion de chaves de opção de rota"), que deve cobrir todas as chaves de uma vez.

## Fase 4 — `preHandler` (cadeia de guards)

Decisão final: **modelo de retorno sem null** — `type preHandlerResponse = true;` e `preHandler: (req: HttpRequest) => HttpResponse | preHandlerResponse`. Retornar `true` significa "passou pelo preHandler" (segue pro router); retornar um `HttpResponse` significa erro/abort (com status + mensagem do dev, servidos pelo escritor único). O tipo literal `true` (em vez de `boolean`) elimina a ambiguidade: `false` nem é válido. Sem `null` em lugar nenhum. (`true` = passou é mais intuitivo que `false`.)

- [x] **Runtime (executor + FFI)**: `HttpPreHandler = fn(*const HttpRequest, *mut HttpResponse) -> i32` (`1` = produziu resposta/aborta, `0` = passa). `add_route`/`route_function!`/`rsts_http_router_all` recebem `pre_handlers: *const HttpPreHandler` + `pre_handlers_len: usize`; `invoke` roda a cadeia antes do handler e o primeiro que retorna `1` short-circuita via `finalize_response` (escritor único, extraído). Teste `pre_handler_chain_short_circuits` (aborta com 403 no 2º; passa e roda handler com 200). Verde.
- [x] **Codegen ABI-safe**: a chamada FFI de rota já passa `pre_handlers`/`len` (por ora `null`/`0` via `emit_http_pre_handlers`), mantendo o ABI consistente — programas HTTP gerados continuam funcionando (verificado com `curl`).
- [x] **Bloqueador do modelo de retorno resolvido** (troca de `HttpResponse?`/`void` por `HttpResponse | true`): o problema era retornar "ausência" (`null` não é valor; `return;` → `E0069`; fall-off → `E0310`). Com `HttpResponse | preHandlerResponse` (onde `type preHandlerResponse = true`), **os dois paths retornam um valor concreto** (um `HttpResponse` ou `true`) — sem ausência, sem null. Faltava só a coerção de literal no `return`.
- [x] **Fix de linguagem: coerção de literal no `return`** (`type_checker.rs`, `Stmt::Return`): o `return` passou a checar contra o tipo de retorno declarado (`check_expr_as`) em vez de `check_expr` cru, então `return false` coage para o membro literal `false` da união (igual à anotação de variável), em vez de alargar para `boolean`. Melhoria geral (não só preHandler). Teste `coerces_literal_return_to_union_member` em `semantic_success.rs`; suíte inteira sem regressão. Nota: no `check_program` cru o alias (`type Pass = false`) só resolve no pipeline completo (`analyze`/`rsts build`) — o teste usa a forma inline `T | false`.
- [ ] **Checker (4b)**: aceitar e validar `preHandler: (HttpRequest) => HttpResponse | preHandlerResponse` (1º corte: referência de função nomeada). Ainda rejeitado (`E0609`) até o codegen ligar, para não virar no-op silencioso.
- [ ] **Codegen wrapper (4c)**: gerar por preHandler um `fn(*const HttpRequest, *mut HttpResponse) -> i32` que **discrimina a união** do retorno: `HttpResponse` → escreve no slot + `1` (aborta); `true` → `0` (passa). Montar o array global e passar no lugar do `null`/`0`.
- [ ] Testes end-to-end + `README` + exemplo `hello-rsts`.

## Fase 5 — `config.rateLimit` efetivo

- [ ] **Default no `rsts.json` + override por rota**: haverá uma chave de `rateLimit` no `rsts.json` com o valor padrão da API inteira (ou `"off"`); cada endpoint pode sobrescrever via `config.rateLimit`. `rateLimit` **não é** `preHandler` — vive no objeto `config` da rota. (Implementação depois.)
- [ ] **Ordem (segurança, achado do code review)**: o `rateLimit` deve rodar **antes** da leitura do corpo (`to_bytes`), **não** como um `preHandler` (que hoje roda depois do body por precisar inspecioná-lo). Caso contrário, um cliente sob rate-limit ainda força a bufferização do corpo (até o `bodyLimit`, ou ilimitado se `"off"`) antes de levar `429` — amplificação de DoS. Portanto `rateLimit` é uma checagem dedicada no início do `invoke`, separada da cadeia de `preHandler`.
- [ ] Runtime: limitador de taxa por janela (`max` por `timeWindow`), com estado concorrente por chave (IP/rota) seguro sob requests paralelos. Estouro → `429` com corpo padrão de erro.
- [ ] Parsing de `timeWindow` (`"1 minute"`, `"10 seconds"`, …) validado em tempo de compilação quando literal.
- [ ] Testes de runtime do limitador (dentro e acima do limite, reset de janela) e de concorrência.
- [ ] `README` + exemplo `hello-rsts`.

## Correções do code review

- [x] **Range do diagnóstico de handler HTTP** (`E0308` "must accept the inferred route request..." e `http-reply-required`): antes ancorava em `1:1` (início do arquivo), porque o subject era o nome do método (`get`, não resolvível) e a mensagem contém a palavra `return`, disparando o fallback genérico que procura um `Token::Return` inexistente. Corrigido em `type_checker.rs`: o subject passou a ser o **nome do handler** (identificador → referência `handler: name`; arrow inline → chave `handler`). Teste de range em `tests/unit/analysis.rs`.
- [ ] **`pre_handlers_len` como `i64` no FFI de rota** (achado do review): o codegen passa o comprimento como `i64`, enquanto o padrão do codebase usa `usize` (ex.: `RstsStringArray.length`). Em 64-bit é ABI-safe (i64 ≡ usize, contagem não-negativa), mas por consistência trocar por um inteiro do tamanho de ponteiro (ou documentar a premissa 64-bit). Sem impacto funcional no alvo atual.
- [ ] **Bug de narrowing ao comparar campo de `HttpRequest` com `===`**: `request.cookies === "{}"` num guard falha no codegen com `discriminant narrowing requires a union value, found HttpRequest`. Comparar um campo `string` de `HttpRequest` com `===` não deveria disparar narrowing de discriminante de união. Afeta guards reais (que inspecionam o request). Investigar e cobrir com teste.
- [ ] **Range impreciso no `E0308` de retorno em união**: quando um `return X` não bate com o tipo de retorno em união (ex.: `return false` para `HttpResponse | true`), o diagnóstico ancora no **primeiro** `return` da função (o do objeto), não no `return` ofensor. Ajustar o subject/range para o `return` que causou o erro.

## Ideias futuras de API de cookies (não agora)

- [ ] `reply.setCookies([...])` — definir vários cookies de uma vez (hoje há `setCookie` unitário via `rsts_http_reply_set_cookie`).
- [ ] `reply.clearCookies()` — apagar todos os cookies de uma vez (hoje há `clearCookie(name)` unitário).

## Descartado / fora de escopo agora

- `postHandler`/`onResponse` (pós-resposta): descartado a pedido; sem headers de resposta configuráveis hoje, o único caso seria logging. Reavaliar depois de headers/cookies de resposta.
- `middlewares` estilo Express com `next()` e wrapping de resposta: não; o modelo é `preHandler` só-antes com short-circuit por retorno.
