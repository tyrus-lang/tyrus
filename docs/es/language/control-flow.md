---
title: Flujo de Control
description: Vista general de condicionales, loops, switch, match, return, throw y try/catch/finally en rsts.
---

# Flujo de Control

rsts soporta formas familiares de statements para branches, loops y salidas anticipadas.

## Condicionales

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

Las formas de loop siguen formatos familiares de JavaScript y TypeScript cuando el compilador las soporta. Prefiere loops pequeños y explícitos al documentar ejemplos para v0.1.0.

## Flujo de Control Exhaustivo

El checker valida caminos de retorno y rechaza funciones con retornos non-void que pueden llegar al final sin retornar un valor.

```rsts
function label(enabled: boolean): string {
    if (enabled) {
        return "enabled";
    }

    return "disabled";
}
```

## Áreas Experimentales

`throw`, `try`, `catch`, `finally` y matching exhaustivo más rico forman parte de la dirección del lenguaje, pero esta página debe documentar solo comportamiento estable cuando parser, checker, comportamiento de runtime y diagnósticos estén todos implementados.
