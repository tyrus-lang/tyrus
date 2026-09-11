---
title: Executando testes
description: Descoberta, opções de linha de comando e o relatório.
---

# Executando testes

## Descoberta

`tyrus test` executa o `src/main.tyr` e todo arquivo `*.test.tyr` dentro de `src/` e `tests/`. Cada arquivo é compilado em um binário próprio e roda em um processo próprio, então um arquivo que cai não interrompe os outros, e uma execução com mais de um arquivo termina com um resumo combinado. Quando existem arquivos de teste e o `src/main.tyr` não declara testes, ele fica de fora. Passe um caminho para executar um único arquivo.

## Opções

- `--filter <text>` mantém apenas os testes cujo caminho completo `suite > name` contém `<text>`.
- `--bail` para na primeira falha.
- `--ci` desliga as cores, implica `--bail` e recusa um arquivo que foca testes com `.only`.
- `--color` aceita `auto` (o padrão, baseado no terminal e em `NO_COLOR`), `always` ou `never`.
- `--release` compila os testes com otimizações.

<!-- @include: ../../../.fragments/tooling/cli/test-options.md -->

## Relatório

Cada arquivo imprime uma linha por teste, indentada sob as suas suítes, seguida de um resumo. Um teste que falha imprime a sua mensagem abaixo do nome, e o processo encerra com status 1 quando qualquer teste falha.

<!-- @include: ../../../.fragments/tooling/cli/test-report.md -->
