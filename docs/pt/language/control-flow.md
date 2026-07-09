---
title: Fluxo de Controle
description: Visão geral de condicionais, loops, switch, match, return, throw e try/catch/finally em rsts.
---

# Fluxo de Controle

rsts suporta formas familiares de statements para branches, loops e saídas antecipadas.

## Condicionais

```rsts
if (enabled) {
    console.log("enabled");
} else {
    console.log("disabled");
}
```

## Loops

```rsts
for (const item of items) {
    console.log(item);
}
```

Formas de loop seguem formatos familiares de JavaScript e TypeScript quando suportadas pelo compilador. Prefira loops pequenos e explícitos ao documentar exemplos para a v0.1.0.

## Fluxo de Controle Exaustivo

O checker valida caminhos de retorno e rejeita funções com retornos non-void que podem chegar ao fim sem retornar um valor.

```rsts
function label(enabled: boolean): string {
    if (enabled) {
        return "enabled";
    }

    return "disabled";
}
```

## Áreas Experimentais

`throw`, `try`, `catch`, `finally` e matching exaustivo mais rico fazem parte da direção da linguagem, mas esta página deve documentar apenas comportamento estável quando parser, checker, comportamento de runtime e diagnósticos estiverem todos implementados.
