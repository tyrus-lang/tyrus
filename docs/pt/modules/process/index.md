---
title: Processos
description: Inicie programas externos e transporte seus streams padrão progressivamente.
---

# Processos

`tyrus:process` inicia um programa externo sem shell e expõe seus descritores padrão de entrada, saída e erro como streams de bytes limitados.

## Imports

<!-- @include: ../../../.fragments/modules/process/api.md -->

`exec(command, args?)` não interpreta aspas, pipes, redirecionamentos ou outra sintaxe de shell. Passe cada argumento como um elemento `string`.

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
