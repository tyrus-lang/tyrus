---
title: Interacción, Gestos y Animación
description: Maneje atajos, clics fuera, hover, arrastre, swipe, zoom y trampas de foco, y anime valores en tyrus:web.
---

# Interacción, Gestos y Animación

Estas funciones asocian comportamiento a elementos encontrados por un selector CSS. Cada una devuelve una función de descarte cuando instala listeners; los listeners instalados dentro de un componente se eliminan con él.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `onShortcut` | `(keyCombo: string, handler: () => void) => () => void` | Registra un atajo de teclado global con limpieza automática. |
| `createHotkeys` | `(combo: string, handler: () => void) => () => void` | Registra combinacion de atajo de teclado global con funcion de limpieza. |
| `onClickOutside` | `(selector: string, handler: () => void) => () => void` | Escucha clics fuera del elemento coincidente devolviendo funcion de limpieza. |
| `createClickAwayListener` | `(targetSelector: string, onClickAway: () => void) => () => void` | Ejecuta el callback al hacer clic fuera del objetivo y respeta las rutas compuestas de eventos en Shadow DOM abierto. |
| `onHover` | `(selector: string, onEnter: () => void, onLeave: () => void) => () => void` | Escucha eventos de entrada y salida del raton en el elemento coincidente. |
| `createHoverCard` | `(targetSelector: string, cardSelector: string, delayMs?: i32) => () => void` | Controla visibilidad de tarjeta emergente al pasar el cursor con retraso configurable. |
| `createLongPress` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta gesto de pulsacion prolongada en el elemento objetivo. |
| `createLongPressListener` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta una pulsación sostenida del mouse o táctil; el movimiento, la liberación, la cancelación táctil, la cancelación del puntero, la eliminación del owner o la función devuelta cancelan el trabajo pendiente. Se admite un retraso de `0`. |
| `createDraggable` | `(selector: string, onDrag: (x: f64, y: f64) => void) => () => void` | Vincula oyentes de arrastre con puntero y emite deltas relativos. |
| `createSortableList` | `(containerSelector: string, onReorder: (from: i32, to: i32) => void) => () => void` | Reordenacion de lista mediante arrastrar y soltar con callback de nuevos indices y limpieza. |
| `createSwipe` | `(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void` | Detecta gestos de deslizamiento tactil emitiendo direccion izquierda, derecha, arriba o abajo. |
| `createPinchZoom` | `(selector: string, onScale: (scale: f64) => void) => () => void` | Detecta gestos de pellizco multitactil e informa el factor de escala relativo. |
| `createPanZoom` | `(containerSelector: string, optionsJson?: string) => () => void` | Lienzo interactivo de desplazamiento y zoom con arrastre de cursor y rueda del raton. |
| `createWheelZoom` | `(selector: string, onZoom: (factor: f64) => void) => () => void` | Captura eventos de desplazamiento de rueda del raton calculando factor de zoom suavizado. |
| `createFloating` | `(refSelector: string, floatSelector: string, placement?: string) => void` | Posiciona menu desplegable o tooltip flotante con deteccion de colisiones. |
| `createFocusTrap` | `(selector: string) => () => void` | Restringe navegacion por Tab dentro de contenedor modal con restauracion automatica. |
| `createFocusTrapContainer` | `(containerSelector: string) => () => void` | Mueve el foco al contenedor, recorre los elementos enfocables actuales con Tab y Shift+Tab, hace enfocable temporalmente un contenedor vacío, restaura el foco anterior al descartarlo y elimina su listener con el owner. |
| `trapFocusWithin` | `(selector: string) => () => void` | Atrapa navegacion de foco de teclado estrictamente dentro de un contenedor modal. |
| `announce` | `(message: string) => void` | Inyecta un mensaje accesible en una región viva ARIA. |
| `createA11yAnnouncer` | `() => (message: string, politeness?: string) => void` | Crea region live de accesibilidad para lectores de pantalla con actualizaciones dinamicas. |
| `createSpring` | `(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]` | Crea un muelle fisico reactivo que rastrea un valor numerico objetivo. |
| `createTween` | `(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]` | Crea una senal de interpolacion numerica suave con transicion configurable. |
| `createRipple` | `(selector: string, color?: string) => () => void` | Dispara animacion de ondulacion visual dinamica en el punto exacto de contacto. |
| `createClickRipple` | `(selector: string) => () => void` | Vincula animacion de onda ripple al elemento interactivo en respuesta al clic. |
| `createTilt` | `(selector: string, maxAngle?: f64) => () => void` | Aplica efeito de inclinacion 3D interactivo en el raton con restablecimiento suave. |
| `createInteractionTelemetry` | `(componentName: string, onSample: (metricJson: string) => void) => () => void` | Recopila telemetria de interaccion de usuarios reales y latencia de clics. |
