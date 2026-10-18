---
title: APIs de Processo
description: Argumentos de linha de comando e informações sobre o processo Tyrus atual.
---

# APIs de Processo

O Tyrus expõe os argumentos de linha de comando e as informações do processo pelo namespace `process`.

## Argumentos de Linha de Comando

`process.argv` são os argumentos do processo como um `string[]`. Um programa Tyrus é o próprio executável, então o índice `0` é o caminho do próprio programa e os argumentos do usuário começam no índice `1`.

<!-- @include: ../../.fragments/docs/environment/argv.md -->

Execute com `tyrus run -- tyrus`; argumentos depois de `--` vão para o programa, e não para o compilador. Ler um argumento que pode não existir continua explícito, porque `at()` devolve `string?`.

::: warning O índice 0 é o programa, não um interpretador
Um binário compilado não tem interpretador na frente, então o primeiro argumento do usuário fica no índice `1`. Código portado de um runtime onde o índice `0` é o interpretador e o índice `1` é o script precisa de `slice(1)` aqui, e não `slice(2)`.
:::

## Informações do Processo

`process.pid` e `process.ppid` são o PID do processo atual e o PID do seu pai, ambos `u32`. `process.cwd()` devolve o diretório de trabalho atual como `string`. `process.uptime()` devolve há quantos milissegundos o processo está em execução, como `u64`. `process.memoryUsage()` devolve um `MemoryInfo` com o tamanho residente do processo em bytes (`rss: u64`), o tyrus compila para código nativo e aloca direto pelo alocador da libc, então não existe um heap gerenciado separado para reportar como o Node faz sobre o V8. `process.cpuUsage()` devolve um `CpuUsage` com tempo de CPU de usuário/sistema acumulado em microssegundos desde que o processo começou (`user: u64`, `system: u64`), igual ao `process.cpuUsage()` real do Node em vez de uma porcentagem instantânea; em alvos não-Unix devolve `{ user: 0, system: 0 }`.

<!-- @include: ../../.fragments/docs/environment/process-info.md -->

`process.exit(code)` encerra o programa imediatamente com um código de saída explícito (um `i32`); seu tipo é `never`, então statements depois dele são inalcançáveis. Um programa que retorna normalmente sai com `0`.
