---
title: Processos
description: Inicie programas externos e transporte seus streams padrão progressivamente.
---

# Processos

`tyrus:process` inicia um programa externo sem shell e expõe seus descritores padrão de entrada, saída e erro como streams de bytes limitados.

## Imports

<!-- @include: ../../../.fragments/modules/process/api.md -->

`exec(command, args?)` não interpreta aspas, pipes, redirecionamentos ou outra sintaxe de shell. Passe cada argumento como um elemento `string`.

## Processo Atual

O namespace ambiente `process` expõe os argumentos de linha de comando e informações sobre o processo Tyrus em execução.

`process.argv` são os argumentos do processo como um `string[]`. Um programa Tyrus é o próprio executável, então o índice `0` é o caminho do próprio programa e os argumentos do usuário começam no índice `1`.

<!-- @include: ../../../.fragments/docs/environment/argv.md -->

Execute com `tyrus run -- tyrus`; argumentos depois de `--` vão para o programa, e não para o compilador. Ler um argumento que pode não existir continua explícito, porque `at()` devolve `string?`.

::: warning O índice 0 é o programa, não um interpretador
Um binário compilado não tem interpretador na frente, então o primeiro argumento do usuário fica no índice `1`. Código portado de um runtime onde o índice `0` é o interpretador e o índice `1` é o script precisa de `slice(1)` aqui, e não `slice(2)`.
:::

`process.pid` e `process.ppid` são o PID do processo atual e o PID do seu pai, ambos `u32`. `process.cwd()` devolve o diretório de trabalho atual como `string`. `process.uptime()` devolve há quantos milissegundos o processo está em execução, como `u64`. `process.memoryUsage()` devolve um `MemoryInfo` com o tamanho residente do processo em bytes (`rss: u64`), o tyrus compila para código nativo e aloca memória pelo alocador da libc, sem heap gerenciado separado. `process.cpuUsage()` devolve um `CpuUsage` com tempo de CPU de usuário/sistema acumulado em microssegundos desde que o processo começou (`user: u64`, `system: u64`), como tempo acumulado, em vez de uma porcentagem instantânea; em alvos não-Unix devolve `{ user: 0, system: 0 }`.

<!-- @include: ../../../.fragments/docs/environment/process-info.md -->

`process.exit(code)` encerra o programa imediatamente com um código de saída explícito (um `i32`); seu tipo é `never`, então statements depois dele são inalcançáveis. Um programa que retorna normalmente sai com `0`.

## Itens exportados

| Item | Assinatura | Finalidade |
| --- | --- | --- |
| [`exec`](./exec.md) | `(command: string, args?: string[]) => Result<ChildProcess, ProcessError>` | Inicia um programa sem shell. |
| [`ChildProcess`](./child-process.md) | `pid`, `stdin`, `stdout`, `stderr`, `wait()`, `kill()` | Controla um filho e seus streams padrão. |
| [`ProcessError`](./errors.md) | `code: string, message: string` | Descreve uma falha recuperável de processo. |

## Ciclo de vida do filho

`child.wait()` retorna `Promise<Result<i32, ProcessError>>`. Um código de saída diferente de zero é um valor `Ok` normal, enquanto uma falha ao aguardar é retornada como `Err`. `child.kill()` retorna `Promise<Result<void, ProcessError>>`; após uma solicitação bem-sucedida, os streams de saída continuam legíveis para drenar bytes já aceitos.

`stdin.close()` envia EOF somente para a entrada padrão. `stdout` e `stderr` são valores independentes de `ReadableStream<u8[]>` e preservam todos os bytes, inclusive bytes zero.

Liberar o último handle de `ChildProcess` encerra e coleta um filho que ainda está em execução, portanto um handle abandonado não deixa processo órfão nem zumbi.

## Backpressure

Cada descritor usa um buffer limitado de 256 KiB e produz chunks de no máximo 64 KiB. Um consumidor lento pausa a leitura daquele descritor em vez de acumular a saída do processo na memória. Use `pipeTo()` para encaminhar bytes a um arquivo ou a outro destino nativo.

## Erros

`ProcessError` possui os campos estáveis `code` e `message` legível. `exec`, `wait()` e `kill()` o retornam em `Err` para falhas recuperáveis ao iniciar, aguardar e encerrar processos. Saída em `stderr`, saída parcial e código diferente de zero não são valores `ProcessError`.

::: warning Disponibilidade no playground
`tyrus:process` exige acesso a processos do sistema operacional e não está disponível em builds sandboxed.
:::
