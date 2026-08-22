---
title: Variáveis de Ambiente
description: Arquivos .env tipados, validação, diagnósticos, artefatos sealed e acesso por process.env.
---

# Variáveis de Ambiente

Quando `tyrus.json` define `security.envFile`, o compilador lê esse arquivo `.env` e expõe variáveis por `process.env` com tipos estáticos. O binário não embute secrets. O compilador e o Language Server compartilham a mesma análise.

## Configuração

<!-- @include: ../../.fragments/docs/config.md -->

## .env Tipado

<!-- @include: ../../.fragments/docs/typed-env.md -->

O parser separa no primeiro `=`, exige valor, remove aspas opcionais, suporta interpolação `${VAR}`, ignora comentários e linhas em branco, aceita `export KEY=value` e trata `#` inline como parte do valor. Toda variável deve ter `@type`, raw ou comentado como `# @type(...)` para compatibilidade com outros loaders de `.env`.

## Acesso

<!-- @include: ../../.fragments/docs/access.md -->

Member access e destructuring são tipados a partir da declaração do `.env`. Acesso indexado como `process.env["PORT"]` é rejeitado para que o compilador preserve garantias estáticas.

## Argumentos de Linha de Comando

`process.argv` são os argumentos do processo como um `string[]`. Um programa Tyrus é o próprio executável, então o índice `0` é o caminho do próprio programa e os argumentos do usuário começam no índice `1`.

<!-- @include: ../../.fragments/docs/environment/argv.md -->

Execute com `tyrus run -- tyrus`; argumentos depois de `--` vão para o programa, e não para o compilador. Ler um argumento que pode não existir continua explícito, porque `at()` devolve `string?`.

::: warning O índice 0 é o programa, não um interpretador
Um binário compilado não tem interpretador na frente, então o primeiro argumento do usuário fica no índice `1`. Código portado de um runtime onde o índice `0` é o interpretador e o índice `1` é o script precisa de `slice(1)` aqui, e não `slice(2)`.
:::

## Informações do Processo

`process.pid` e `process.ppid` são o PID do processo atual e o PID do seu pai, ambos `u32`. `process.cwd()` devolve o diretório de trabalho atual como `string`. `process.uptime()` devolve há quantos milissegundos o processo está em execução, como `u64`. `process.memoryUsage()` devolve um `MemoryInfo` com o tamanho residente do processo em bytes (`rss: u64`) — o tyrus compila para código nativo e aloca direto pelo alocador da libc, então não existe um heap gerenciado separado para reportar como o Node faz sobre o V8. `process.cpuUsage()` devolve um `CpuUsage` com tempo de CPU de usuário/sistema acumulado em microssegundos desde que o processo começou (`user: u64`, `system: u64`), igual ao `process.cpuUsage()` real do Node em vez de uma porcentagem instantânea; em alvos não-Unix devolve `{ user: 0, system: 0 }`.

<!-- @include: ../../.fragments/docs/environment/process-info.md -->

`process.exit(code)` encerra o programa imediatamente com um código de saída explícito (um `i32`); seu tipo é `never`, então statements depois dele são inalcançáveis. Um programa que retorna normalmente sai com `0`.

## Diagnósticos

Diagnósticos comuns incluem `env-missing-type`, `env-missing-value`, `env-unknown-type`, `env-undefined-reference`, `env-cyclic-reference`, `env-export-raw-decorator`, `env-index-access`, `env-syntax`, `env-duplicate-variable`, `env-value-invalid`, `env-undeclared-variable`, `env-not-configured`, `env-invalid-process-use` e `env-file-missing`.

Um diagnóstico de `.env` nunca imprime o valor que ele rejeita. Ele nomeia a variável e a regra que falhou, e seu code frame mostra o valor como `<redacted>` — e não uma máscara do mesmo tamanho, que ainda publicaria quantos caracteres o segredo tem. Um build que falha escreve seus diagnósticos direto num log de CI, e o code frame imprime a linha para a qual aponta, então uma mensagem cuidadosa sozinha não bastaria.

## Resolução em Runtime

Valores em runtime resolvem nesta ordem: o ambiente real do processo vence, e o arquivo `.env` é fallback. A inicialização valida presença, `@type` e Validator Decorations compatíveis antes do código do usuário rodar. Falhas imprimem em stderr e encerram com status diferente de zero.

## Variáveis Reservadas

`TYRUS_WORKER_THREADS` é lida pelo próprio runtime, não pelo seu programa. Ela define quantas threads de trabalho o runtime assíncrono pode usar e sobrepõe `runtime.workerThreads` do `tyrus.json` — um deploy consegue encolher um programa para a máquina em que ele caiu sem recompilá-lo. Quando nenhuma das duas está definida, o runtime usa uma worker por CPU lógica.

Um valor que não seja um inteiro positivo é ignorado com um aviso em stderr em vez de ser fatal, e uma contagem bem acima do número detectado de CPUs lógicas é respeitada, mas também reportada, já que sobrecarregar a máquina é ocasionalmente deliberado.

`TYRUS_REPORT_PENDING_TASKS=1` pede ao runtime que reporte, em stderr, quantas tarefas assíncronas ainda estavam pendentes quando o `main` terminou. Ela vem desligada porque um programa correto pode terminar com tarefas pendentes de propósito; ligue-a quando uma tarefa parecer não ter rodado nada.

## Env Sealed

Defina `security.envSealed` como `true` para criptografar a origem do env em `target/.env.sealed` com `age`. O binário gerado passa a exigir `.env.sealed` ao lado do executável e rejeita fingerprints ou chaves incompatíveis. Use `tyrus build --rotate-seal-key` para gerar um novo par de chaves e reseal.

## .env.example

Tyrus mantém automaticamente um espelho seguro `<envFile>.example` ao lado do arquivo de env. Sempre que você adiciona, remove ou renomeia uma variável no `.env`, Tyrus espelha a mudança no `.env.example` — preservando ordem e decorators enquanto limpa valores após `=`. Esse arquivo deve ser commitado para que a equipe saiba quais variáveis são necessárias sem expor seus valores.
