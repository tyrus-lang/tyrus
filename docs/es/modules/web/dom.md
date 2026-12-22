---
title: DOM y Elementos
description: Consulte elementos, cambie clases, atributos y estilos, observe tamaño y visibilidad y abra diálogos en tyrus:web.
---

# DOM y Elementos

Estas funciones actúan sobre elementos encontrados por un selector CSS. Los componentes normalmente renderizan la página con JSX; use estos auxiliares para lo que JSX no expresa, como medir u observar un elemento.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `queryElement` | `(selector: string) => EventTarget?` | Encuentra el primer elemento que coincide, para medirlo, desplazarlo o usarlo como imagen de arrastre. Ausente cuando nada coincide. |
| `addClass` | `(selector: string, className: string) => void` | Agrega una clase CSS al elemento coincidente con el selector. |
| `removeClass` | `(selector: string, className: string) => void` | Elimina una clase CSS del elemento coincidente con el selector. |
| `toggleClass` | `(selector: string, className: string) => boolean` | Alterna una clase CSS en el elemento coincidente con el selector y devuelve su presencia. |
| `hasClass` | `(selector: string, className: string) => boolean` | Comprueba si el elemento coincidente con el selector contiene una clase determinada. |
| `createCssClassToggle` | `(selector: string, className: string, when: boolean) => void` | Alterna condicionalmente clase CSS en elemento DOM correspondiente segun booleano. |
| `getElementText` | `(selector: string) => string` | Devuelve el textContent del primer elemento coincidente con el selector. |
| `setElementText` | `(selector: string, text: string) => void` | Actualiza el textContent del primer elemento coincidente con el selector. |
| `getElementValue` | `(selector: string) => string` | Lee el valor actual de input o textarea del elemento coincidente con el selector. |
| `setElementValue` | `(selector: string, value: string) => void` | Actualiza el valor actual de input o textarea del elemento coincidente con el selector. |
| `getElementAttribute` | `(selector: string, name: string) => string?` | Lee el valor del atributo de un elemento coincidente con el selector. |
| `setElementAttribute` | `(selector: string, name: string, value: string) => void` | Establece el valor del atributo de un elemento coincidente con el selector. |
| `removeElementAttribute` | `(selector: string, name: string) => void` | Elimina el atributo de un elemento coincidente con el selector. |
| `hasElementAttribute` | `(selector: string, name: string) => boolean` | Comprueba si un elemento coincidente con el selector tiene el atributo especificado. |
| `setElementStyle` | `(selector: string, property: string, value: string) => void` | Modifica directamente la propiedad de estilo CSS en linea en el elemento. |
| `setElementStyles` | `(selector: string, stylesJson: string) => void` | Aplica multiples estilos CSS a la vez en el elemento mediante diccionario JSON. |
| `getElementStyle` | `(selector: string, property: string) => string` | Obtiene el valor computado de la propiedad de estilo CSS del elemento. |
| `setCssVariable` | `(name: string, value: string) => void` | Establece el valor de una variable CSS personalizada en la raíz del documento. |
| `getCssVariable` | `(name: string) => string` | Lee el valor computado de una variable CSS personalizada. |
| `setDocumentCssVariable` | `(name: string, value: string, selector?: string) => void` | Establece variable CSS personalizada dinamicamente en el elemento raiz o selector indicado. |
| `supportsCss` | `(property: string, value: string) => boolean` | Valida si el motor CSS soporta el par de propiedad y valor. |
| `supportsCssSelector` | `(selector: string) => boolean` | Valida si el motor CSS del navegador soporta nativamente el selector indicado. |
| `insertHtml` | `(selector: string, position: string, html: string) => void` | Inserta marcado HTML adyacente al elemento coincidente con el selector. |
| `removeElement` | `(selector: string) => void` | Elimina el elemento coincidente con el selector del arbol DOM. |
| `getElementRect` | `(selector: string) => DomRect` | Obtiene coordenadas geometricas y dimensiones del elemento via getBoundingClientRect. |
| `measureElement` | `(selector: string) => string` | Devuelve dimensiones del rectangulo delimitador del elemento como JSON. |
| `measureText` | `(text: string, font: string) => f64` | Mide el ancho del texto en pixeles mediante canvas. |
| `getElementScroll` | `(selector: string) => string` | Devuelve posiciones de desplazamiento del contenedor como JSON con coordenadas x e y. |
| `setElementScroll` | `(selector: string, x: i32, y: i32, behavior?: string) => void` | Desplaza un elemento contenedor especifico hasta las coordenadas indicadas. |
| `focus` | `(selector: string) => void` | Da foco al primer elemento que coincide con el selector CSS. |
| `blur` | `(selector: string) => void` | Quita el foco del primer elemento que coincide con el selector CSS. |
| `getSelectionText` | `() => string` | Devuelve el texto actualmente seleccionado en el documento. |
| `clearSelection` | `() => void` | Limpia la seleccion de texto activa en la ventana. |
| `createIntersectionObserver` | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observa la visibilidad de un elemento en el viewport. |
| `createIntersectionObserverRatio` | `(selector: string, onRatio: (ratio: f64) => void) => () => void` | Observa cambios en la tasa de interseccion del elemento llamando callback con visibilidad normalizada. |
| `createResizeObserver` | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observa los cambios dimensionales de un elemento en pantalla. |
| `createMutationObserver` | `(selector: string, callback: () => void) => () => void` | Observa mutaciones en el arbol DOM en el selector y devuelve limpieza. |
| `createDomMutationWatcher` | `(selector: string, onMutation: (mutatedCount: i32) => void) => () => void` | Observa mutaciones de hijos y atributos en el DOM del elemento notificando conteo de mutaciones. |
| `observeElementSize` | `(selector: string, onResize: (w: f64, h: f64) => void) => () => void` | Observa cambios de dimensiones de elemento mediante ResizeObserver con limpieza automatica. |
| `observeElementVisibility` | `(selector: string, onVisibility: (visible: boolean) => void) => () => void` | Observa interseccion del elemento con el viewport mediante IntersectionObserver con descarte. |
| `inViewport` | `(selector: string) => () => boolean` | Devuelve una senal reactiva indicando si el elemento es visible en el viewport. |
| `createHighlightSearch` | `(selector: string, term: string, highlightClass?: string) => () => void` | Resalta coincidencias de texto buscado dentro de elemento del DOM con limpieza automatica. |
| `createFontLoader` | `(fontFamily: string, fontUrl: string) => Promise<Result<boolean, WebError>>` | Carga y registra una fuente web; API no compatible, entrada no válida y errores de carga devuelven `WebError`. |
| `isFontAvailable` | `(fontFamily: string) => boolean` | Comprueba si la familia de fuentes especificada esta disponible y cargada en el documento. |
| `showModalDialog` | `(selector: string) => void` | Abre elemento nativo HTML5 dialog como dialogo modal con fondo oscurecido. |
| `closeModalDialog` | `(selector: string) => void` | Cierra elemento nativo HTML5 dialog. |
| `isModalDialogOpen` | `(selector: string) => boolean` | Comprueba si el elemento nativo HTML5 dialog esta actualmente abierto. |
| `animateElement` | `(selector: string, keyframesJson: string, optionsJson?: string) => () => void` | Ejecuta animaciones aceleradas por hardware con funcion de cancelacion. |
| `createKeyframeAnimation` | `(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void` | Controlador de reproduccion Web Animations API (WAAPI) con play, pause, reverse y cancel. |
| `captureElementScreenshot` | `(selector: string) => Promise<Result<string, WebError>>` | Renderiza un subárbol del DOM como data URL PNG o devuelve un error estructurado de selector, DOM, canvas, límite de dimensiones o renderizado; las capturas se limitan a 16.384 píxeles por lado y 64 megapíxeles. |
| `createLazyImage` | `(selector: string, placeholderUrl?: string) => () => void` | Carga imagenes bajo demanda cuando son visibles en el viewport con marcador difuminado. |
| `createSkeleton` | `(selector: string, animationType?: string) => () => void` | Inyecta animacion de carga de esqueleto (shimmer o pulse) en el elemento destino. |
| `createVirtualList` | `(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) => () => void` | Virtualiza listas extensas renderizando solo elementos de la ventana visible por scroll. |
| `createVirtualScrollWindow` | `(totalCount: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32) => string` | Calcula offsets e indices de corte para scroll virtual devolviendo inicio, fin y alturas en JSON. |
| `calculateVirtualWindow` | `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) => VirtualWindow` | Limita las entradas a enteros válidos, mantiene el rango visible dentro del número de elementos aunque scrollTop supere el contenido y limita las métricas en píxeles a i32::MAX. |
