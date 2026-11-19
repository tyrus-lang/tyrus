---
title: Lucide
description: Uso de iconos SVG de Lucide como componentes Tyrus eliminables mediante tree-shaking.
---

# Lucide

Lucide publica recursos SVG estáticos independientes del framework mediante [`lucide-static`](https://lucide.dev/guide/static/). Consulta el [catálogo oficial de iconos de Lucide](https://lucide.dev/icons/).

## Nombres de iconos en Tyrus

Los nombres de archivo de Lucide usan kebab-case en minúsculas, mientras que los identificadores de componentes Tyrus usan PascalCase. Escribe con mayúscula la inicial de cada palabra separada por guiones y elimina los guiones: `minus` pasa a `Minus`, y `square-arrow-left-enter` pasa a `SquareArrowLeftEnter`.

El módulo nativo `tyrus:icons/lucide` exporta actualmente `Minus`, `Plus` y `ScreenShare`. Los iconos importados se compilan como SVG inline, y el bundle generado incluye solo las definiciones de los iconos importados. El conjunto disponible actualmente es intencionalmente más pequeño que el catálogo completo de Lucide.

```tyrus
import { Minus, Plus, ScreenShare } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus size="48" /></button>
        <button type="button" aria-label="Increase count"><Plus size="48" /></button>
        <ScreenShare size="24" color="currentColor" strokeWidth={1.5} class="screen-share" ariaLabel="Share screen" />
    </div>
);
```

Los componentes Lucide aceptan las dimensiones opcionales `size`, `width` y `height` como cadenas o enteros. `size` tiene el valor predeterminado `18` y establece ambas dimensiones; `width` y `height` explícitos lo reemplazan de forma independiente. Las propiedades opcionales `color` y `strokeWidth` personalizan el trazo, cuyo valor predeterminado es `currentColor` y ancho `2`. La propiedad `class` se reenvía al elemento SVG. De forma predeterminada, los iconos se ocultan a las tecnologías de asistencia; `ariaLabel` asigna el rol de imagen y un nombre accesible, mientras que `ariaHidden` puede reemplazar explícitamente el valor predeterminado cuando no hay una etiqueta. Los iconos son SVG inline y no requieren solicitudes de red en tiempo de ejecución.

## Licencia

Lucide se distribuye bajo la licencia ISC. Algunos iconos, incluidos `minus` y `plus`, derivan de Feather y también están cubiertos por su licencia MIT. Consulta la [licencia upstream de Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) y conserva los avisos aplicables al redistribuir recursos de iconos o copias generadas.
