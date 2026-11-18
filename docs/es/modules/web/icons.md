---
title: Iconos Lucide
description: Uso de recursos SVG de Lucide como componentes web de Tyrus.
---

# Iconos Lucide

Lucide publica recursos estáticos independientes del framework, incluidos archivos SVG individuales, mediante [`lucide-static`](https://lucide.dev/guide/static/). Consulta los iconos disponibles en el [catálogo de iconos de Lucide](https://lucide.dev/icons/).

## Nombres de iconos en Tyrus

Los nombres de archivo de Lucide usan kebab-case en minúsculas, mientras que los identificadores de componentes Tyrus usan PascalCase. Convierte en mayúscula la inicial de cada palabra separada por guiones y elimina los guiones: `minus` pasa a `Minus`, y `square-arrow-left-enter` pasa a `SquareArrowLeftEnter`. La integración prevista `tyrus:icons/lucide` asignará estos nombres de componentes a los nombres correspondientes de los archivos SVG de Lucide.

El módulo `tyrus:icons/lucide` exporta actualmente `Minus` y `Plus`. El scaffold web los importa directamente, y el compilador incluye en el bundle generado solo las definiciones de los componentes de icono importados. El resto del catálogo Lucide y la descarga bajo demanda de otros SVG están previstos.

```tyrus
import { Minus, Plus } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus /></button>
        <button type="button" aria-label="Increase count"><Plus /></button>
    </div>
);
```

El compilador actual asigna los nombres de componentes PascalCase compatibles a sus definiciones SVG. A medida que crezca el catálogo, Tyrus asignará nombres como `SquareArrowLeftEnter` a `square-arrow-left-enter.svg`, descargará solo los SVG solicitados a una caché local versionada y evitará solicitudes a un CDN durante la ejecución en el navegador.

## Licencia

El proyecto Lucide se distribuye bajo la licencia ISC. Algunos iconos, incluidos `minus` y `plus`, derivan de Feather y también están cubiertos por la licencia MIT. Consulta la [licencia upstream de Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) y conserva los avisos aplicables al redistribuir archivos de iconos o copias generadas.
