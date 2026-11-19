---
title: Diagnósticos de accesibilidad JSX
description: Advertencias del compilador y del editor para problemas comunes de accesibilidad en plantillas JSX.
---

# Diagnósticos de accesibilidad JSX

El compilador y el Language Server advierten sobre problemas comunes de accesibilidad en plantillas JSX. Las comprobaciones ayudan a detectar nombres accesibles ausentes, referencias locales a IDs rotas y controladores de clic que solo funcionan con puntero, sin bloquear compilaciones para casos que requieren criterio humano.

## Nombres accesibles

Los botones y enlaces sin texto visible necesitan un nombre accesible, como `aria-label` o `aria-labelledby`. Los controles de formulario necesitan una etiqueta, `aria-label` o `aria-labelledby`; la etiqueta puede envolver el control o asociarlo a su `id` mediante `for`.

```tyr
const Search = () => (
    <>
        <label for="query">Search</label>
        <input id="query" type="search" />
        <button aria-label="Clear search">Clear</button>
    </>
);
```

## Referencias a IDs e interacción por teclado

Los valores estáticos de `aria-labelledby`, `aria-describedby`, `aria-controls`, `aria-owns`, `aria-flowto`, `aria-details` y `aria-errormessage` se comprueban frente a los IDs de la misma raíz JSX. Las referencias estáticas de `label for` se comprueban del mismo modo. Un elemento interactivo nativo como `button` o un enlace con `href` ofrece comportamiento de teclado integrado; un elemento no nativo con `onClick` también debe proporcionar `onKeyDown` o `onKeyUp`.

```tyr
const openHelp = (): void => {};

const DialogTrigger = () => (
    <>
        <button aria-controls="help-panel" onClick={openHelp}>Help</button>
        <section id="help-panel" aria-labelledby="help-title">
            <h2 id="help-title">Help</h2>
        </section>
    </>
);
```

## Límites

Estas comprobaciones son un análisis estático conservador, no una auditoría WCAG completa. Las expresiones dinámicas de ID, los IDs creados fuera de la misma raíz JSX, la semántica de componentes personalizados, el contraste visual, el orden del foco y el contenido generado en runtime requieren revisión o pruebas en el navegador. El compilador no inventa textos ni IDs en Quick Fixes porque esos valores dependen de la intención de la aplicación. Usa el rango de la advertencia y la sugerencia `help:` para corregir el problema.
