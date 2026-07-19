---
title: Async e Await
description: Status atual em nível de linguagem de funções async, expressões await e Promise<T> em tyrus.
---

# Async e Await

tyrus oferece funções `async` executáveis, expressões `await`, valores nativos `Promise<T>` e tratamento estruturado de rejeições.

## Status

- `async function f(): Promise<T>` é aceito pelo parser e pelo checker.
- `await value` exige que `value` seja `Promise<T>` e produz `T`.
- `Promise` é reservado para o tipo nativo de resultado assíncrono; imports, aliases ou declarações de usuário chamadas `Promise` são rejeitados com `promise-native-shadow`.
- Uma função assíncrona pode retornar um payload `T` ou uma `Promise<T>` nativa. O retorno direto de Promise é adotado sem uma suspensão adicional e preserva fulfillment, rejeição, cancelamento e ownership do payload. O lint `no-unnecessary-await` oferece um Quick Fix seguro para `return await promise` redundante. O Language Server também oferece um Quick Fix para adicionar `async` à função non-async que contém `await` quando a edição é determinística.
- `Error` é o motivo público estável de rejeição e expõe uma `message` readonly; valores arbitrários de rejeição são recusados pelo checker.
- `AggregateError` expõe uma `message` estável e uma lista ordenada readonly `errors: Error[]` para falhas agregadas.
- `try`/`catch`/`finally` assíncrono trata awaits rejeitados e executa `finally` exatamente uma vez. Um `catch` pode conter suspensões diretas repetidas depois de um lançamento síncrono ou de um `try` suspenso. Um `finally` pode conter suspensões diretas repetidas depois de um `try` diretamente suspenso ou de um `try` cujo único `if` suspende em um ou nos dois ramos. Um `finally` assíncrono bem-sucedido preserva uma rejeição pendente, enquanto uma rejeição do próprio `finally` a substitui.
- O Language Server exibe hover, completion e metadados de signature para `Promise<T>`, `Error`, `AggregateError`, combinadores de Promise e continuações agendadas.
- A geração de código aceita funções assíncronas nomeadas que retornam `Promise<void>` ou `Promise<T>` quando `T` é um tipo de valor suportado, incluindo retornos explícitos com valor e delegação com `return await`.
- Uma `async function main(): Promise<void>` sem parâmetros pode suspender e retomar em múltiplas expressões `await` no nível superior, com instruções comuns antes, entre e depois delas.
- Um binding no nível superior como `const value: T = await operation` transfere o payload resolvido para o frame assíncrono e o disponibiliza após a retomada.
- Uma promise pode ser iniciada antes e aguardada depois (`const pending = load(); const value = await pending;`), uma closure `async` guardada em um local pode suspender dentro do próprio corpo e capturar valores do escopo externo, e uma suspensão dentro de um bloco `try` pode ser descartada, vinculada (`const value = await promise;`) ou atribuída a um binding existente. Um único `if` pode suspender em um ou nos dois ramos. Quando ambos suspendem, cada ramo pode descartar seu valor aguardado direto, vinculá-lo sob um nome local distinto e continuar usando esse binding ou atribuí-lo ao mesmo binding existente; um discriminador no frame retoma apenas o ramo selecionado antes de ambos os caminhos convergirem. Dentro de `try`, a rejeição é tratada pelo `catch` local e `finally` roda uma vez em cada caminho.
- Um `switch` pode aguardar seu subject, expressões de case arbitrariamente compostas com uma ou mais suspensões e múltiplas suspensões diretas entre seus cases e o `default`. As expressões de case preservam avaliação da esquerda para a direita e short-circuit, executam sequencialmente e param após a primeira correspondência; o subject é consumido uma vez antes do dispatch e cada retomada preserva bypass, bindings locais do case, fallthrough, `break`, rejeição e ownership de payloads suportados. Um `switch` suspensivo pode aparecer diretamente dentro de `if`, `while`, `do...while`, `for`, `for...of` ou de um `try` cujos handlers sejam síncronos. Um `await` dentro de controle de fluxo adicional no corpo de um case continua como erro explícito `async-await-position-unsupported` até existir lowering geral de CFG.
- Um payload aguardado se alarga para um binding opcional: `const value: T? = await operation` guarda o payload resolvido como um opcional presente.
- Um `throw` que nenhum `catch` da própria função assíncrona trata rejeita a `Promise` que a função retorna, e o chamador observa isso pelo `await`. A rejeição carrega a `message` de um `Error` lançado ou a própria `string` lançada. `throw await promise` segue o mesmo caminho.
- Uma condição de `if` pode ser um `await` direto ou conter uma suspensão aninhada avaliada primeiro, como em `if ((await score()) > 0)`, antes de selecionar e executar exatamente um ramo. Condições de loop aceitam a mesma suspensão direta ou primeira suspensão aninhada. Um guard short-circuit pode preceder uma suspensão de loop, como em `while (active && await next(index) < limit)`: o guard roda antes de a dependência ser criada em cada iteração, e um guard falso encerra o loop sem chamar nem aguardar a dependência. O payload de uma condição aninhada precisa ser Copy porque a condição o consome sem transferir ownership para um binding.
- Parâmetros obrigatórios Copy, strings owned, handles nativos `Promise<T>`, parâmetros opcionais com payloads Copy ou owned suportados, arrays com elementos Copy ou string, arrays `rest` Copy ou string, desestruturação de arrays Copy ou string, desestruturação de objetos Copy, objetos compostos recursivamente por campos Copy, string, arrays de strings ou outros objetos suportados e parâmetros Copy com default ou validação são persistidos com segurança no frame assíncrono antes da primeira suspensão. Boxes temporários de widening opcional e campos aninhados owned pela expressão são liberados depois que o callee clona o argumento para o frame.
- Bindings locais com tipos de valor suportados, incluindo números e booleanos, podem atravessar suspensões posteriores e preservar atribuições. Strings imutáveis e mutáveis também podem atravessar suspensões quando cada valor vem de um literal string ou de um método de string que garante um novo buffer alocado. Literais de array imutáveis com elementos Copy ou literais string, resultados novos com elementos Copy de métodos de array não mutantes e resultados owned de `string.split` são armazenados diretamente no frame e preservam indexação após a retomada. Arrays mutáveis com elementos Copy podem ser reatribuídos a partir de formas owned novas, e arrays mutáveis de strings podem alternar entre arrays de literais string e resultados owned de `string.split`. Literais de objeto imutáveis podem atravessar uma suspensão quando todos os campos são obrigatórios e contêm um valor Copy, um literal string ou um array de literais string.
- Payloads de Promise são transferidos uma única vez através de `await`; strings owned, arrays Copy, arrays de strings e objetos compostos recursivamente por campos suportados recebem clone profundo quando necessário e cleanup tipado de runtime quando descartados sem consumo.
- Uma Promise não pode ser descartada como expressão isolada: `async-unused-promise` exige que o chamador aguarde, retorne ou preserve a Promise para um `await` posterior explícito, impedindo que trabalho assíncrono sobreviva silenciosamente ao limite do programa.
- Frames assíncronos são inicializados com zero e usam callbacks de cleanup gerados para dependências retidas, handles Promise, locals string owned, buffers owned de arrays Copy, cleanup profundo de elementos owned de `string.split`, parâmetros string owned, armazenamento opcional Copy e clone/drop profundo recursivo de parâmetros de objeto suportados. Payloads de Promise usam destrutores específicos gerados por tipo para objetos aninhados suportados. Slots de strings mutáveis carregam um bit de ownership para que a reatribuição e a destruição do frame liberem cada buffer owned exatamente uma vez sem liberar literais estáticos. Slots de arrays Copy mutáveis liberam o buffer anterior antes da substituição e liberam o buffer final durante a destruição do frame. Slots de arrays mutáveis de strings carregam um modo de cleanup para que elementos estáticos recebam cleanup raso do buffer e elementos owned de `string.split` recebam cleanup profundo em cada substituição e na destruição final. Locals de objeto suportados mantêm literais string estáticos e liberam cada buffer de array de strings aninhado uma vez.
- Strings retornadas por funções arbitrárias sem contrato de ownership comprovado, assignments aguardados ou compostos para slots de strings mutáveis, arrays retornados por funções arbitrárias, assignments de arrays Copy mutáveis sem um buffer novo comprovado, assignments de arrays mutáveis de strings fora de arrays de literais string ou `string.split`, mutação indexada ou in-place de arrays mutáveis de strings, métodos de string array com cópia rasa, locals de objeto mutáveis ou com campos opcionais, campos de objeto com valores owned dinâmicos e outros valores sem ownership comprovado são rejeitados semanticamente por `async-owned-local-unsupported`, com range primário na declaração, informação relacionada na suspensão e help acionável. Closures assíncronas com captura usam o diagnóstico equivalente `async-unsupported-capture`. Posições de suspensão aninhadas ou em controle de fluxo e formas de parâmetro não suportadas também usam diagnósticos estáveis do analyzer.

## Fundações de Promise <Badge type="tip" text="Concluída" />

- [x] Rejeições e cancelamentos são propagados através de `await`.
- [x] `try`/`catch`/`finally` assíncrono preserva o erro e executa `finally` uma vez.
- [x] `Error` nativo e `AggregateError` ordenado fornecem motivos estáveis de rejeição.
- [x] Payloads com ownership são transferidos uma vez, e payloads suportados descartados recebem cleanup profundo.
- [x] Arrays de payloads agregados preservam ownership sem cópia rasa ou double-free.
- [x] Entradas perdedoras de `race` e `any` permanecem retidas com segurança até a liquidação.
- [x] `all`, `allSettled`, `any` e `race` possuem regras determinísticas de ordenação.
- [x] Thenables externos são rejeitados com diagnóstico estável.
- [x] Callbacks de continuação são agendados e nunca executados inline durante a liquidação.
- [x] Continuações achatam Promises retornadas.
- [x] Operações agregadas validam limites e overflow de alocação antes de reservar memória.
- [x] Testes de runtime cobrem liquidação, rejeição, concorrência, waiters, ordem, cleanup, entradas vazias, descarte antecipado e ausência de busy-wait.
- [x] O Language Server expõe tipos compartilhados, hover, completion, signature help, diagnósticos e Quick Fixes aplicáveis.
- [x] README, documentação localizada e exemplo executável estão sincronizados.

## Exemplo

<!-- @include: ../../.fragments/language/async-await/async-main.md -->

## Biblioteca Promise <Badge type="tip" text="Concluída" />

A biblioteca pública nativa inclui `Promise.resolve`, `Promise.reject`, `Promise.all`, `Promise.race`, `Promise.allSettled`, `Promise.any`, `Promise.withResolvers`, `then`, `catch` e `finally`. Argumentos de tipo genéricos são aceitos em chamadas de método quando a inferência não está disponível, como em `Promise.reject<i32>(error)` e `Promise.withResolvers<i32>()`.

<!-- @include: ../../.fragments/language/async-await/promise-library.md -->

### Diferenças intencionais

- Apenas valores nativos `Promise<T>` podem ser aguardados; thenables externos são rejeitados com `async-external-thenable`.
- Rejeições usam `Error` ou `AggregateError` em vez de valores arbitrários.
- Continuações são agendadas de forma assíncrona, mas o tyrus não declara a mesma ordem de microtasks do JavaScript.
- Cancelamento cooperativo está disponível por `cancel<T>(promise, reason)` de `tyrus:tasks`; `await` no nível superior e interoperabilidade com Node.js não fazem parte da v0.1.0.
- A geração de código nativo aceita atualmente as categorias de payload assíncrono listadas na seção de status; payloads com ownership não suportados produzem um erro explícito de geração de código em vez de lowering inseguro.

## Status de Runtime

Async e await continuam experimentais até que a IR de continuações, o cleanup geral de locals owned e os handlers HTTP assíncronos passem pelos gates de lançamento da v0.1.0. A liquidação de Promises é orientada por callbacks, sem busy-wait. Operações agregadas preservam a ordem de entrada, retêm entradas perdedoras até a liquidação, aplicam limites de alocação verificados e usam a primeira liquidação observada em corridas. Callbacks de continuação são agendados em vez de executados inline, Promises retornadas são achatadas e a biblioteca Promise completa da v0.1.0 é executável.
