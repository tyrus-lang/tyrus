---
title: tyrus:web
description: Primitivas para aplicaciones web reactivas, montaje en el DOM y enrutamiento.
---

# tyrus:web

`tyrus:web` proporciona las primitivas esenciales para crear aplicaciones de página única (SPA) reactivas en Tyrus. Incluye reactividad fina basada en señales, conversión automática a Virtual DOM para plantillas nativas de JSX/HTML, CSS con ámbito por componente, un enrutador SPA declarativo e integración con WebAssembly.

## Importaciones

Importe cada nombre de `tyrus:web` por su nombre, incluidos los tipos que menciona una anotación de tipo:

<!-- @include: ../../../.fragments/modules/web/index/imports.md -->

## Referencia por Tema

Todas las exportaciones de `tyrus:web`, agrupadas por la página que las documenta. Para elegir entre ramas en un componente, vea [Renderizado Condicional](./conditional-rendering.md).

### Componentes

<!-- @include: ../../../.fragments/modules/web/index/components.md -->

### Reactividad

<!-- @include: ../../../.fragments/modules/web/index/reactivity.md -->

### Ciclo de Vida

<!-- @include: ../../../.fragments/modules/web/index/lifecycle.md -->

### Montaje y Renderizado

<!-- @include: ../../../.fragments/modules/web/index/rendering.md -->

### Enrutamiento

<!-- @include: ../../../.fragments/modules/web/index/routing.md -->

### Formularios

<!-- @include: ../../../.fragments/modules/web/index/forms.md -->

### Temporizadores y Planificación

<!-- @include: ../../../.fragments/modules/web/index/timers.md -->

### HTTP y Red

<!-- @include: ../../../.fragments/modules/web/index/networking.md -->

### Almacenamiento

<!-- @include: ../../../.fragments/modules/web/index/storage.md -->

### Portapapeles

<!-- @include: ../../../.fragments/modules/web/index/clipboard.md -->

### DOM y Elementos

<!-- @include: ../../../.fragments/modules/web/index/dom.md -->

### Página, Historial y Desplazamiento

<!-- @include: ../../../.fragments/modules/web/index/page.md -->

### Archivos y Descargas

<!-- @include: ../../../.fragments/modules/web/index/files.md -->

### Dispositivo y Capacidades del Navegador

<!-- @include: ../../../.fragments/modules/web/index/device.md -->

### Medios, Audio y Voz

<!-- @include: ../../../.fragments/modules/web/index/media.md -->

### Interacción, Gestos y Animación

<!-- @include: ../../../.fragments/modules/web/index/interaction.md -->

### Texto, Formato y Codificación

<!-- @include: ../../../.fragments/modules/web/index/text-utilities.md -->

### Workers y Mensajería

<!-- @include: ../../../.fragments/modules/web/index/workers.md -->

### Utilidades Reactivas

<!-- @include: ../../../.fragments/modules/web/index/reactive-utilities.md -->

### Tipos

<!-- @include: ../../../.fragments/modules/web/index/types.md -->

## Conceptos Principales

- [CSS con Ámbito](./scoped-css.md): estilos de componentes sin configuración utilizando archivos `.css` complementarios.
- [WebAssembly](./wasm.md): compile y ejecute módulos `.wasm` nativos de alto rendimiento desde `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representación de nodos virtuales con inferencia de tipo automática del compilador.
- [Tipos y Errores](./types.md): interfaces estructuradas para propiedades de rutas, enlaces y errores.

## Integración con Tailwind CSS

Establece `project.target` en `web` y `css.tailwind` en `true` en `tyrus.json`. Tyrus sigue aceptando la antigua clave raíz `tailwind` en proyectos existentes, pero las nuevas configuraciones deben usar `css.tailwind`. `tyrus new --target web` pregunta si se debe activar esta opción y prepara la CLI standalone oficial de Tailwind CSS 4.3.5; activarla manualmente prepara la CLI antes del siguiente `tyrus build` o `tyrus dev`. El ejecutable se guarda en la caché del usuario y su SHA-256 se comprueba con el checksum de la versión antes de instalarlo. Si la preparación falla, Tyrus informa del error y vuelve a intentarlo después de cinco segundos hasta que tenga éxito o detengas el proceso con Ctrl+C. Los builds web ejecutan Tailwind para analizar los archivos `.tyr` y `index.html`, y luego combinan el resultado con la hoja de estilos de la aplicación. El CSS de los componentes sigue aislado por Tyrus mediante selectores `data-tyr`. Durante `tyrus dev`, los cambios en `app.js`, incluidas las clases Tailwind modificadas en archivos `.tyr`, recargan la página automáticamente; los cambios solo en `app.css` actualizan el enlace de la hoja de estilos sin recargar la página. Si no hay un enlace coincidente, Tyrus recarga la página. La página comprueba los cambios una vez por segundo y se detiene mientras su pestaña está oculta, volviendo a comprobar en cuanto la pestaña vuelve a ser visible.

```json
{
  "project": { "target": "web" },
  "css": { "tailwind": true }
}
```

## Variables de Entorno en el Navegador

Los bundles del navegador son archivos públicos. Una compilación web inserta como literales JavaScript solo las variables declaradas en `security.envFile` cuyos nombres comienzan con `TYRUS_PUBLIC_`; nunca coloques credenciales, claves de firma ni tokens privados bajo este prefijo. El entorno de compilación tiene prioridad sobre el valor del archivo env, salvo cuando está habilitado `security.envSealed`, igual que en el runtime nativo. Los valores se interpretan según el `@type` declarado y se validan antes de emitirse. Accede a ellos con `process.env.TYRUS_PUBLIC_API_URL`. El acceso a una variable privada o al objeto `process.env` completo detiene la compilación web para impedir que los valores privados se filtren silenciosamente al código del navegador. Trata cada valor `TYRUS_PUBLIC_*` como visible para quien descargue el bundle.

```env
# @type(string)
TYRUS_PUBLIC_API_URL=https://api.example.com
```

```tyrus
const apiUrl: string = process.env.TYRUS_PUBLIC_API_URL;
```

## Comportamiento del Lenguaje en el Navegador

Un proyecto web se escribe en JavaScript, sin programa nativo. El lenguaje se comporta como en los demás destinos: `match`, `defer`, `?`, `onfail`, la división entera, la copia de valores, las comparaciones y `await` en cualquier posición dan los mismos resultados, y un índice fuera de los límites o una división entera por cero detiene el programa con un error. Las diferencias son:

- Los enteros son exactos hasta 9007199254740991 (2^53 - 1) en valor absoluto. Los valores mayores de `i64`, `u64` e `i128` pierden precisión; guarda los identificadores grandes como `string`.
- El desbordamiento de un entero no detiene el programa: el resultado sigue creciendo más allá de los límites del tipo.
- `tyrus check` rechaza lo que una página no tiene. [`E3318`](../../language/errors.md) señala la importación de un módulo que se ejecuta de forma nativa, como `tyrus:fs`, y [`E3319`](../../language/errors.md) señala un valor o método sin equivalente en el navegador, como `decimal`.
- Una página tiene un solo tipo de número y ningún `char`. `typeof`, `is` y `print` sobre una unión cuyas variantes son el mismo valor en JavaScript, como `i32 | f64`, son `E3319`.
- Los decoradores de validación no se comprueban en la página; valida los formularios con [`createFieldValidator`](./forms.md) y mantén los validadores donde se reciben los datos.

## Propiedad reactiva

Un componente funcional es propietario del subárbol renderizado y lo descarta cuando se elimina la rama o la ruta. Un effect es propietario de sus suscripciones y de la limpieza de cada ejecución; un valor computed se descarta junto con el owner donde se creó. Un resource aborta la solicitud activa cuando se descarta ese owner. Los listeners DOM y helpers del navegador que documentan soporte para owners registran su disposer en el owner activo; llama directamente al disposer devuelto cuando el trabajo deba terminar antes. Los owners y disposers son idempotentes.

## Inspector de desarrollo

Cuando un proyecto web se ejecuta con `tyrus dev`, el navegador recibe un inspector reactivo disponible solo durante el desarrollo. Ábrelo con `Alt+Shift+Y` para inspeccionar signals, valores computed, effects activos, resources, owners, IDs de dependencias y la línea de tiempo reciente de eventos. Los filtros incluyen componente, ruta, tipo de nodo y búsqueda de texto. Los registros de signals y effects apuntan al archivo, línea y columna de Tyrus mediante source maps de desarrollo del bundle principal y los chunks lazy; la ubicación corresponde al statement emitido más cercano. El contenido de las cadenas y los valores de objetos se ocultan, la línea de tiempo en memoria se limita a 500 eventos y no se envían datos de depuración fuera del navegador. Selecciona **Open separate window** para mover el inspector a un panel de desarrollo a pantalla completa y dejar libre el área de la aplicación; el panel lee la instantánea de la ventana de la aplicación en el mismo origen.

## Metadatos de Build

`tyrus build` escribe `target/web/module-graph.json` y `dist/module-graph.json`. El manifiesto registra módulos Tyrus, imports estáticos resueltos, imports solo de tipo, el intervalo de cada módulo en el programa aplanado, símbolos exportados por el compilador y chunks de ruta con sus hojas de estilo con ámbito. Los exports de módulos importados usados como valores `component` de rutas se emiten en chunks JavaScript separados y se cargan en la primera renderización; los módulos compartidos y el runtime permanecen en `app.js`. Un estado de carga y un botón para reintentar gestionan la descarga. `Link` y `NavLink` aceptan `prefetch={true}` para cargar la ruta correspondiente al pasar el puntero o al recibir foco del teclado; está desactivado de forma predeterminada y comparte cargas en curso con la navegación. Los componentes inline y las rutas con `element` permanecen en el bundle inicial.

## Publicación

El manifiesto versión 3 permanece en `dist/module-graph.json`; `dynamicImports` relaciona la entrada `app.js` con los módulos de ruta, y `lazyChunks` registra cada chunk, export y hoja de estilos opcional. Los nombres de los chunks JavaScript y CSS incluyen huellas del contenido, por lo que un host estático puede almacenar esos archivos como inmutables; mantén `app.js`, `app.css` y el manifiesto sujetos a revalidación para que una nueva compilación pueda apuntar a los nombres actuales de los chunks. Las referencias generadas a la entrada y a los chunks son relativas, así que la salida puede ubicarse bajo un subdirectorio de URL cuando el host conserve la estructura `app.js` y `chunks/`. Tyrus no genera un service worker ni una caché sin conexión, y todavía no ofrece una configuración de ruta base.

## Builds de producción

`tyrus build --release` escribe JavaScript compacto en `dist/app.js` y en cada chunk de ruta; cuando la aplicación genera CSS, también se compacta `dist/app.css`. El build elimina comentarios JavaScript y espacios innecesarios, y conserva los límites de línea, las cadenas, las expresiones regulares y el contenido de los template literals. No renombra identificadores ni aplica tree shaking.
