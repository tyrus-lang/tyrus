# Plano: `async`, `await` e `Promise<T>` na linguagem rsts

Este plano define a implementação incremental de `async`/`await` e `Promise<T>` como recurso estrutural da linguagem rsts. O objetivo é permitir APIs nativas assíncronas para HTTP, SQLite/ORM, Redis, fetch, filas, e-mail, crypto e I/O sem depender de Node.js, preservando sintaxe familiar de TypeScript e geração nativa em Rust/LLVM. Itens `[x]` estão implementados; `[ ]` é trabalho a fazer.

## Estado atual

- [x] `async` já existe como token ativo no lexer.
- [x] O parser já consome `async` antes de `function`, function expressions e arrow functions em alguns caminhos.
- [x] O AST preserva se uma função é `async` em declarações, arrows e function expressions.
- [x] `await` já é keyword ativa e expressão parseável.
- [x] `Promise<T>` existe como tipo semântico nativo no checker/resolver.
- [x] O checker valida `async`, `await`, `Promise<T>` e inferência inicial de retorno assíncrono.
- [x] O borrow checker já trata `await` como ponto de suspensão e rejeita referências vivas atravessando esse ponto.
- [x] O codegen rejeita `async`, `await` e `Promise<T>` com erro explícito enquanto lowering/executor assíncrono não existem.
- [ ] O codegen ainda não baixa funções assíncronas, suspensão, continuação, polling ou integração com runtime assíncrono.
- [x] O runtime expõe uma ABI canônica inicial para `Promise<T>` como handle opaco com estados estáveis, payload possuído e erro textual.
- [ ] O LSP ainda não fornece toda a DX específica para `Promise<T>`, `async` e `await`. Item pendente porque completion de `Promise` e Quick Fix de `no-unnecessary-await` existem, mas ainda faltam hover/signature/inlay específicos para funções async.

## Decisões de arquitetura

- A sintaxe pública deve seguir TypeScript sempre que possível: `async function f(): Promise<T>`, `const f = async (): Promise<T> => {}`, `await expr` e `Promise<T>`.
- `await` só é válido dentro de funções `async`; usar `await` fora desse contexto deve gerar diagnóstico estável com range no token `await`.
- Função marcada como `async` sempre retorna `Promise<T>` na superfície de tipos; `async (): T => value` deve ser rejeitado ou normalizado apenas depois de uma decisão explícita, evitando ambiguidade entre retorno síncrono e assíncrono.
- `return value` dentro de `async function f(): Promise<T>` deve validar `value` contra `T`, não contra `Promise<T>`, espelhando TypeScript.
- `return await expr` é permitido, mas deve gerar warning de lint quando for redundante fora de tratamento assíncrono de erro; o lint deve oferecer Quick Fix determinístico para remover `await`.
- `Promise<void>` é o retorno oficial de funções assíncronas sem valor útil; controllers HTTP `async` que usam `reply` devem inferir ou aceitar `Promise<void>`.
- `Promise<T>` é um tipo nativo da linguagem, não uma classe JavaScript e não depende de Node.js.
- O runtime assíncrono deve ser nativo em Rust, com Tokio como detalhe interno quando aplicável; o usuário não configura Tokio diretamente no `rsts.json`.
- O stdout continua reservado para saída normal do programa; erros de runtime assíncrono, panic, cancelamento ou falha de executor devem ir para stderr.
- O borrow checker deve tratar valores capturados por tarefas assíncronas de forma explícita: nenhum borrow de stack pode sobreviver ao frame que o criou sem garantia formal.
- O primeiro corte pode rejeitar capturas não suportadas e escapes complexos com diagnóstico claro, em vez de tentar implementar toda a semântica de suspensão de uma vez.
- A biblioteca pública de `Promise` deve preservar a sintaxe de TypeScript/JavaScript sempre que possível e implementar todos os métodos estáticos e de instância relevantes, incluindo `resolve`, `reject`, `all`, `allSettled`, `any`, `race`, `withResolvers` quando aplicável à especificação usada, `then`, `catch` e `finally`, com runtime nativo em Rust por baixo.
- A implementação deve evitar prometer compatibilidade completa com JavaScript/TypeScript enquanto não houver microtask queue, thenables, cancelamento e interoperabilidade definidos.
- APIs nativas futuras como SQLite, ORM, Redis, fetch e filesystem assíncrono devem consumir o mesmo contrato `Promise<T>`.

## Modelo semântico proposto

- Uma função `async` é tipada como função que retorna `Promise<T>`.
- O corpo de uma função `async` é checado em um contexto especial onde `return expr` espera `T` quando o retorno declarado é `Promise<T>`.
- A expressão `await expr` exige que `expr` seja `Promise<T>` e produz `T`.
- `await` sobre valor não-`Promise` deve ser erro inicialmente; permitir await de valores comuns como JavaScript pode ser avaliado depois, mas enfraquece diagnósticos e clareza.
- `Promise<T>` deve ser covariante apenas se o sistema de tipos e borrow checker puderem garantir segurança; até lá, tratar de forma conservadora.
- `Promise<never>` representa uma operação assíncrona que nunca resolve normalmente.
- `Promise<void>` resolve sem payload.
- Rejeitar `Promise<T?>` não é desejado; `Promise<T?>` deve ser permitido para async que resolve com ausência explícita.
- `async` em callbacks deve ser aceito apenas quando o parâmetro espera função que retorna `Promise<T>`; callbacks síncronos não devem aceitar `async` silenciosamente.

## Diagnósticos mínimos

- `async-await-outside-async`: `await` usado fora de função `async`.
- `async-await-non-promise`: `await` recebeu expressão que não é `Promise<T>`.
- `async-return-type-mismatch`: retorno de função `async` não é compatível com o payload de `Promise<T>`.
- `async-missing-promise-return`: função `async` declarou retorno não-`Promise`.
- `async-missing-return`: função `async` com `Promise<T>` não-void pode terminar sem retornar valor.
- `promise-unknown-type`: `Promise` usado com aridade inválida ou tipo desconhecido.
- `async-borrow-across-await`: borrow ou referência local atravessa ponto de suspensão sem garantia de vida útil.
- `async-unsupported-capture`: closure/função async captura valor que ainda não pode ser movido com segurança para o frame assíncrono.
- `no-unnecessary-await`: lint warning para `return await expr` redundante, com Quick Fix para remover `await`.

## Fase 1 — AST e parser preservando `async`

- [x] Adicionar flag `is_async` ou equivalente em declarações de função, function expressions e arrow functions no AST.
- [x] Preservar `async` em `export const f = async (...) => {}`.
- [x] Preservar `async` em `async function f(...) {}`.
- [x] Preservar `async` em `const f = async function (...) {}`.
- [ ] Garantir que `async` não possa ser usado como identificador comum quando a gramática interpreta função assíncrona.
- [x] Atualizar formatter para imprimir `async` de forma estável.
- [x] Atualizar testes de parser e formatter.
- [x] Atualizar LSP/semantic tokens se `async` precisar de classificação específica além de keyword.

## Fase 2 — Reservar e parsear `await`

- [x] Mover `await` de palavra reservada futura para token/keyword ativo.
- [x] Implementar `Expr::Await` ou estrutura equivalente no AST.
- [x] Definir precedência de `await` compatível com TypeScript.
- [x] Parsear `await call()`, `await value.method()`, `await (expr)` e `return await expr`.
- [ ] Rejeitar `await` em posições inválidas com diagnóstico de parser preciso.
- [x] Atualizar formatter para `await`.
- [ ] Atualizar testes de parser, formatter e ranges de diagnóstico. Item pendente porque parser e formatter já têm testes, mas ainda falta teste de range de diagnóstico específico para posições inválidas de `await`.

## Fase 3 — Tipo nativo `Promise<T>`

- [x] Adicionar `Promise<T>` como tipo nativo reconhecido pelo type resolver.
- [x] Validar aridade exatamente 1 para `Promise<T>`.
- [ ] Garantir hover e completion para `Promise`. Item pendente porque completion já sugere `Promise`, mas ainda falta validar hover específico quando o símbolo não vem de declaração do usuário.
- [ ] Garantir que `Promise` importado ou declarado pelo usuário não conflite silenciosamente com o tipo nativo. Item pendente porque `Promise<T>` já é nativo, mas ainda falta diagnóstico dedicado para shadowing/import conflitante.
- [x] Definir renderização de tipo para `Promise<T>` em diagnósticos, hover e inlay hints.
- [x] Adicionar testes de sucesso e falha para `Promise<T>`.

## Fase 4 — Type checker de funções `async`

- [x] Validar que função `async` declara ou infere retorno `Promise<T>`.
- [x] Inferir `Promise<T>` a partir de `return value` quando o retorno foi omitido.
- [x] Inferir `Promise<void>` para função `async` sem retorno de valor.
- [x] Checar `return value` contra o payload `T` de `Promise<T>`.
- [x] Checar `return;` apenas para `Promise<void>`.
- [x] Checar queda pelo fim da função para `Promise<void>` e rejeitar para `Promise<T>` não-void.
- [ ] Rejeitar função não-async que retorna `Promise<T>` apenas quando o valor retornado não for realmente uma promessa.
- [ ] Adicionar diagnósticos com range no `async`, no tipo declarado ou no `return` ofensor conforme a causa real. Item pendente porque os códigos semânticos já existem, mas ainda falta teste LSP dedicado de range primário/related/help para cada caso.
- [x] Adicionar testes semânticos de sucesso e falha.

## Fase 5 — Type checker de `await`

- [x] Validar que `await` só aparece dentro de função `async`.
- [x] Validar que a expressão aguardada tem tipo `Promise<T>`.
- [x] Fazer `await Promise<T>` produzir `T`.
- [ ] Propagar narrowing após `const value = await promise`.
- [x] Validar `await` em `if`, `return`, inicializadores e argumentos de chamada.
- [x] Rejeitar `await` em contexto global neste corte.
- [ ] Adicionar diagnósticos com range no `await` e related information na expressão aguardada quando útil. Item pendente porque os erros semânticos existem, mas ainda falta cobrir range/related information no LSP.
- [ ] Adicionar testes semânticos e de análise/LSP. Item pendente porque testes semânticos foram adicionados, mas ainda faltam testes de análise/LSP para os diagnósticos novos.

## Fase 6 — Borrow checker e segurança de suspensão

- [x] Identificar pontos de suspensão (`await`) no corpo da função.
- [x] Rejeitar borrow de variável local que atravessa `await` quando o frame assíncrono não puder provar a vida útil.
- [x] Rejeitar captura de referência local em função async escapável.
- [x] Permitir valores `Copy` atravessando `await`.
- [x] Permitir owned values movidos para o frame assíncrono quando não usados depois de forma inválida.
- [ ] Garantir diagnóstico `async-borrow-across-await` com range no borrow e related information no `await`. Item pendente porque o código estável e o range primário no borrow já são publicados pela análise/LSP, mas ainda falta related information apontando para o `await`.
- [x] Adicionar testes de borrow checker para casos aceitos e rejeitados.

## Fase 7 — Modelo runtime e ABI de Promise

- [x] Adicionar guarda pré-codegen para impedir que `Promise<T>`, `async` ou `await` cheguem ao LLVM antes da ABI existir.
- [x] Definir representação ABI de `Promise<T>` gerada pelo codegen.
- [x] Definir estado interno: pending, fulfilled, rejected/cancelled se suportado neste corte.
- [x] Definir como erro assíncrono é representado sem exception JavaScript.
- [x] Definir se `Promise<T>` é await-only inicialmente ou se terá métodos públicos como `then`, `catch` e `finally` depois.
- [ ] Integrar executor nativo com runtime Rust sem expor Tokio ao usuário. Item pendente porque a ABI existe, mas ainda não há scheduler/executor para dirigir tarefas pendentes.
- [ ] Definir política de shutdown: aguardar tarefas pendentes, cancelar, ou abortar com erro claro. Item pendente porque depende do executor nativo e da fila de tarefas da fase seguinte.
- [x] Garantir que falhas internas vão para stderr e status não-zero quando não forem tratadas.

## Fase 8 — Codegen de funções `async`

- [ ] Baixar função `async` para frame/estado assíncrono.
- [ ] Gerar retorno `Promise<T>` para função `async`.
- [ ] Gerar `await` como ponto de suspensão e retomada.
- [ ] Suportar `return value` resolvendo a promise.
- [ ] Suportar `return await expr`.
- [ ] Suportar `try`/`catch`/`finally` em função async apenas depois de definir erro assíncrono; até lá, rejeitar com diagnóstico explícito.
- [ ] Suportar closures async apenas depois que função async nomeada estiver estável.
- [ ] Adicionar testes de LLVM IR/codegen para casos simples.

## Fase 9 — Integração HTTP

- [ ] Permitir controllers HTTP `async` com `(request, reply): Promise<void>`.
- [ ] Inferir `Promise<void>` para controllers async que usam `reply` e omitem anotação de retorno.
- [ ] Garantir que o runtime HTTP aguarde a promise antes de finalizar a resposta.
- [ ] Garantir que `reply.status(...).send(...)` continue com escritor único mesmo após `await`.
- [ ] Diagnosticar caminhos de sucesso que podem terminar sem `reply.send()` em controllers async.
- [ ] Diagnosticar duplo `send()` atravessando `await` quando for detectável.
- [ ] Adicionar testes semânticos, codegen e runtime HTTP com controller async.
- [ ] Atualizar `__roadmap__/api.md` para marcar o item de `Promise<void>` quando esta fase estiver concluída.

## Fase 10 — APIs nativas assíncronas mínimas

- [ ] Definir uma API nativa pequena para testar async sem depender de banco/Redis/OpenAPI.
- [ ] Avaliar `sleep(ms): Promise<void>` como primeira API de runtime assíncrono, desde que o roadmap de `sleep` seja conciliado com este plano.
- [ ] Adicionar exemplo executável em `../hello-rsts` com função async autoverificável.
- [ ] Evitar implementar SQLite, Redis, fetch ou filesystem async nesta fase para manter o escopo controlado.

## Fase 11 — LSP e DX

- [ ] Hover de função async deve mostrar retorno `Promise<T>`.
- [ ] Completion deve sugerir `Promise` e preservar snippets de função async. Item pendente porque `Promise` já é sugerido, mas snippets dedicados de função async ainda não foram adicionados.
- [ ] Signature help deve mostrar payload correto quando uma função retorna `Promise<T>`.
- [ ] Inlay hints devem renderizar `Promise<T>` para retornos inferidos.
- [ ] Diagnósticos de `await` devem aparecer no editor com range preciso.
- [ ] Quick Fix pode sugerir adicionar `async` quando `await` aparece dentro de função não-async, se a mudança for determinística e segura.
- [ ] Quick Fix pode sugerir trocar retorno declarado `T` por `Promise<T>` em função `async`, se a assinatura for local e editável.
- [x] Lint `no-unnecessary-await` deve avisar `return await expr` redundante e oferecer Quick Fix no CLI e LSP para remover `await`.

## Fase 12 — Biblioteca Promise compatível com TypeScript/JavaScript

- [ ] Implementar `Promise.resolve`.
- [ ] Implementar `Promise.reject` depois de definir erro assíncrono.
- [ ] Implementar `Promise.all`.
- [ ] Implementar `Promise.race`.
- [ ] Implementar `Promise.allSettled`.
- [ ] Implementar `Promise.any`.
- [ ] Implementar `Promise.withResolvers` se a especificação ECMAScript usada pelo rsts incluir esse método no momento da implementação.
- [ ] Implementar métodos `then`, `catch` e `finally`.
- [ ] Definir suporte ou rejeição explícita de thenables externos.
- [ ] Documentar diferenças intencionais para JavaScript/TypeScript quando houver.

## Fora de escopo neste primeiro ciclo

- SQLite/ORM/ODM assíncrono.
- Redis assíncrono.
- Fetch nativo.
- WebSocket.
- Workers/actors.
- Microtask queue compatível com JavaScript.
- Interoperabilidade com Node.js.
- Top-level `await`.
- Cancelamento público via `AbortController` ou equivalente.

## Checks globais antes de marcar uma fase como concluída

- [ ] A fase tem testes automatizados de sucesso e falha.
- [ ] A fase tem diagnósticos com código estável, mensagem em inglês e range preciso quando houver erro novo.
- [ ] A fase não quebra exemplos existentes sem decisão explícita de migração.
- [ ] A fase atualiza README quando altera API pública, linguagem, runtime, biblioteca padrão ou fluxo de uso.
- [ ] A fase atualiza LSP/VS Code quando altera sintaxe, tipos, completions, hovers ou diagnósticos.
- [ ] A fase atualiza ou adiciona exemplo executável em `../hello-rsts` quando altera superfície da linguagem ou runtime.
- [ ] A fase passa em `cargo fmt --all -- --check`.
- [ ] A fase passa em `cargo test --workspace`.
- [ ] A fase passa em `cargo check --workspace --all-targets`.
