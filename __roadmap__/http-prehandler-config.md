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

## Fase 3 — `config.bodyLimit` efetivo por rota

- [ ] Codegen passa o `bodyLimit` da rota para o registro FFI da rota; runtime aplica o limite por rota (via `DefaultBodyLimit::max` no `Router`/rota do Axum ou parametrizando o `to_bytes`), com fallback no default de 2 MB. Excesso → `413`.
- [ ] Testes de runtime: rota com `bodyLimit` menor rejeita corpo acima; rota sem `bodyLimit` herda 2 MB.
- [ ] `README` + exemplo `hello-rsts`.

## Fase 4 — `preHandler` (cadeia de guards)

- [ ] Parser/analyzer aceitam `preHandler: PreHandler[]` nas opções de rota; o checker valida a assinatura `(HttpRequest) => HttpResponse | void` de cada elemento (identificador de função ou arrow inline), reusando a infra de `emit_http_callback_wrapper`.
- [ ] Novo registro FFI de rota que recebe, além do handler, o array de ponteiros de `preHandler` (ponteiro + comprimento). O runtime executa a cadeia antes do handler; o primeiro que retornar um `HttpResponse` short-circuita e vai ao escritor único; se todos retornarem `void`, roda o handler.
- [ ] Narrowing de `HttpResponse | void` no executor da cadeia; borrow checker/ownership da ABI de callback cobrindo o request compartilhado entre `preHandler`s.
- [ ] Testes: cadeia que passa; cadeia que aborta no primeiro; cadeia que aborta no segundo; ordem de execução; `HttpResponse` retornado é servido com status/corpo corretos.
- [ ] `README` + exemplo `hello-rsts` (ex.: `verifyRoles([Roles.ADMIN])` retornando `401`/`403`).

## Fase 5 — `config.rateLimit` efetivo

- [ ] Runtime: limitador de taxa por janela (`max` por `timeWindow`), com estado concorrente por chave (IP/rota) seguro sob requests paralelos. Estouro → `429` com corpo padrão de erro.
- [ ] Parsing de `timeWindow` (`"1 minute"`, `"10 seconds"`, …) validado em tempo de compilação quando literal.
- [ ] Testes de runtime do limitador (dentro e acima do limite, reset de janela) e de concorrência.
- [ ] `README` + exemplo `hello-rsts`.

## Descartado / fora de escopo agora

- `postHandler`/`onResponse` (pós-resposta): descartado a pedido; sem headers de resposta configuráveis hoje, o único caso seria logging. Reavaliar depois de headers/cookies de resposta.
- `middlewares` estilo Express com `next()` e wrapping de resposta: não; o modelo é `preHandler` só-antes com short-circuit por retorno.
