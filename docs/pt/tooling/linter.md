---
title: Linter
description: Visão geral dos comandos, fixes, configuração e diagnósticos de lint do rsts.
---

# Linter

O linter do rsts reporta diagnósticos de estilo, segurança e arquitetura separados dos erros do compilador.

## Comandos

```bash
rsts lint
rsts lint --fix
rsts lint --format json
rsts lint --max-warnings 0
rsts lint --explain no-unused-variable
rsts lint --init
rsts lint --default
```

`--fix` aplica fixes seguros e determinísticos e depois roda o lint novamente. `--format json` emite relatórios legíveis por máquina. `--max-warnings` encerra com status diferente de zero quando a contagem de warnings ultrapassa o limite configurado. `--init` mescla regras ausentes em `rsts-lint.json`; `--default` redefine o arquivo para severidades default.

## Diagnósticos

Diagnósticos de lint devem usar nomes de regra estáveis, ranges de origem precisos, ajuda acionável e quick fixes quando existir uma edição determinística.

## Defaults do Target API

Projetos criados com `rsts new --target api` recebem defaults de lint orientados a API para que código HTTP gerado siga as convenções de arquitetura usadas pelo compilador e pelo runtime.
