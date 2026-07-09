---
title: Formatador
description: Visão geral do formatter do rsts e da configuração de formatação.
---

# Formatador

O formatter do rsts normaliza arquivos fonte de acordo com a configuração do projeto.

## Configuração

Opções de formatação são documentadas no arquivo `RSTS-FMT.md` do repositório e devem ser espelhadas aqui conforme o site de documentação amadurecer.

## Comandos

```bash
rsts fmt
rsts fmt --check
rsts fmt --stdout src/main.rsts
rsts fmt --init
rsts fmt --default
```

`--check` reporta se os arquivos já estão formatados. `--stdout` imprime a saída formatada para caminhos explícitos. `--init` adiciona opções ausentes a `rsts-fmt.json` preservando valores existentes. `--default` redefine `rsts-fmt.json` para valores default.

## Status

O formatter faz parte do tooling do repositório e deve continuar documentado junto com `RSTS-FMT.md` até que o site se torne a referência canônica voltada ao usuário.
