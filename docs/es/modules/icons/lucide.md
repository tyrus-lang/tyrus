---
title: Lucide
description: Uso de iconos SVG de Lucide como componentes Tyrus eliminables mediante tree-shaking.
---

# Lucide

Lucide publica recursos SVG estáticos independientes del framework mediante [`lucide-static`](https://lucide.dev/guide/static/). Consulta el [catálogo oficial de iconos de Lucide](https://lucide.dev/icons/).

## Nombres de iconos en Tyrus

Los nombres de archivo de Lucide usan kebab-case en minúsculas, mientras que los identificadores de componentes Tyrus usan PascalCase. Escribe con mayúscula la inicial de cada palabra separada por guiones y elimina los guiones: `minus` pasa a `Minus`, y `square-arrow-left-enter` pasa a `SquareArrowLeftEnter`.

Importa un icono convirtiendo el nombre del archivo a PascalCase. Tyrus resuelve los nombres PascalCase mediante el catálogo fijado de `lucide-static` durante la compilación, por lo que el módulo puede acceder al catálogo sin compilar ni incluir toda la colección en el ejecutable de Tyrus. Por ejemplo, `SquareArrowLeftEnter` corresponde a `square-arrow-left-enter.svg`. La compilación falla con un mensaje claro si el icono no existe en la versión fijada. Los iconos importados se compilan como SVG inline, y solo las definiciones importadas se emiten en el bundle principal o en el chunk lazy que las utiliza.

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

## Descarga y caché durante la compilación

La compilación fija `lucide-static` en la versión `1.75.0`. Si un SVG importado aún no está en caché, Tyrus lee por HTTPS el índice de metadatos de archivos del paquete y descarga únicamente los SVG solicitados. Antes de guardar el recurso, verifica el paquete y la versión, la ruta, el tipo MIME, el tamaño y el valor de integridad SHA-256 proporcionado por esos metadatos HTTPS. La caché está versionada por usuario y, en Unix, sus permisos se restringen al usuario actual. Los recursos en caché se verifican de nuevo en cada compilación. Si el icono está en caché, la compilación puede funcionar sin conexión; un icono que falta requiere acceso a la red. Los errores de red temporales se muestran y se vuelven a intentar cada cinco segundos hasta que haya éxito o se interrumpa el proceso. El navegador nunca descarga iconos de una CDN.

El analizador SVG solo acepta XML limitado con namespace SVG explícito, elementos vectoriales conocidos y listas de atributos permitidos para cada elemento. Rechaza contenido activo, referencias externas, estilos, controladores de eventos, entidades y geometría no admitida. Tyrus conserva los avisos de licencia aplicables de Lucide y Feather en su propia distribución; los proyectos generados y los bundles de la aplicación no reciben archivos de licencia duplicados. Al actualizar la versión fijada del paquete, revisa los nombres del catálogo, el sanitizador con los nuevos recursos, el aviso de licencia y las pruebas de compilación específicas.

## Licencia

Lucide se distribuye bajo la licencia ISC. Algunos iconos, incluidos `minus` y `plus`, derivan de Feather y también están cubiertos por su licencia MIT. Consulta la [licencia upstream de Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) y conserva los avisos aplicables al redistribuir recursos de iconos o copias generadas.
