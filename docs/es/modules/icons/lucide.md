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
        <ScreenShare size="24" />
    </div>
);
```

La propiedad `size` establece ambas dimensiones del SVG. También puedes indicar `width` o `height` por separado; una dimensión explícita tiene prioridad sobre `size`. Los iconos usan `currentColor` para el trazo, por lo que su color sigue el color CSS del texto circundante. Los iconos son SVG inline y no requieren solicitudes de red en tiempo de ejecución.

## Licencia

Lucide se distribuye bajo la licencia ISC. Algunos iconos, incluidos `minus` y `plus`, derivan de Feather y también están cubiertos por su licencia MIT. Consulta la [licencia upstream de Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) y conserva los avisos aplicables al redistribuir recursos de iconos o copias generadas.
