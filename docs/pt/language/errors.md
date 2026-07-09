---
title: Erros e Diagnósticos
description: Como o rsts reporta diagnósticos do compilador, linter, runtime e editor.
---

# Erros e Diagnósticos

Diagnósticos do rsts usam códigos estáveis, ranges de origem precisos e ajuda acionável sempre que possível.

## Diagnósticos do Compilador

Diagnósticos do compilador são emitidos pela análise semântica compartilhada usada tanto pela CLI quanto pelo Language Server.

Erros do compilador devem apontar para o token, expressão, declaração ou inicializador de origem que causou o problema. Quando existe uma correção objetiva, os diagnósticos devem incluir ajuda acionável e o Language Server deve expor um quick fix correspondente.

## Diagnósticos do Linter

O linter reporta problemas de estilo e arquitetura separadamente dos erros do compilador.

```bash
rsts lint
rsts lint --fix
rsts lint --format json
```

## Falhas de Runtime

Programas gerados escrevem falhas de runtime em stderr e encerram com status diferente de zero.

Falhas de runtime incluem checagens de segurança inseridas, como overflow aritmético, divisão por zero, narrowing inválido, unwrap inválido de `null` e falhas de validação. A saída normal do programa permanece em stdout.

## Diagnósticos do Editor

Diagnósticos do editor vêm do Language Server. Integrações de VS Code, Neovim, Zed e IntelliJ/WebStorm devem compartilhar a mesma inteligência do compilador e do linter em vez de duplicar regras da linguagem em cada cliente de editor.
