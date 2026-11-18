---
title: Iconos Lucide
description: Uso de recursos SVG de Lucide como componentes web de Tyrus.
---

# Iconos Lucide

Lucide publica recursos estáticos independientes del framework, incluidos archivos SVG individuales, mediante [`lucide-static`](https://lucide.dev/guide/static/). Consulta los iconos disponibles en el [catálogo de iconos de Lucide](https://lucide.dev/icons/).

## Nombres de iconos en Tyrus

Los nombres de archivo de Lucide usan kebab-case en minúsculas, mientras que los identificadores de componentes Tyrus usan PascalCase. Convierte en mayúscula la inicial de cada palabra separada por guiones y elimina los guiones: `minus` pasa a `Minus`, y `square-arrow-left-enter` pasa a `SquareArrowLeftEnter`. La integración prevista `tyrus:icons/lucide` asignará estos nombres de componentes a los nombres correspondientes de los archivos SVG de Lucide.

El scaffold web incluye actualmente componentes SVG locales `Minus` y `Plus` para probar la renderización de iconos en JSX. Son componentes del proyecto importados desde `#/components/icons/Minus` y `#/components/icons/Plus`; el import del paquete `tyrus:icons/lucide` todavía no está disponible.

```tyrus
const Minus = () => (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <path d="M5 12h14" />
    </svg>
);

const CounterButton = () => (
    <button type="button" aria-label="Decrease count">
        <Minus />
    </button>
);
```

Cuando se implemente la integración del paquete, el import previsto usará nombres PascalCase y el compilador los asignará a recursos SVG individuales en kebab-case. Solo los iconos importados deberán incluirse en el bundle del proyecto; las aplicaciones no necesitarán realizar solicitudes en tiempo de ejecución a un CDN de Lucide.

## Licencia

El proyecto Lucide se distribuye bajo la licencia ISC. Algunos iconos, incluidos `minus` y `plus`, derivan de Feather y también están cubiertos por la licencia MIT. Consulta la [licencia upstream de Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) y conserva los avisos aplicables al redistribuir archivos de iconos o copias generadas.
