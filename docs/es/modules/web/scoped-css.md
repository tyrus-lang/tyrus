---
title: CSS con Ámbito
description: Estilos con ámbito por componente sin configuración en Tyrus Web.
---

# CSS con Ámbito

Tyrus Web proporciona estilos con ámbito automático para componentes sin requerir extensiones de empaquetadores, módulos CSS o importaciones manuales.

## Convención de Archivos Hermanos

Para asociar estilos con ámbito a un componente, coloque un archivo `.css` en el mismo directorio y con el mismo nombre base que su componente `.tyr`:

```text
src/
  components/
    Header.tyr
    Header.css
    Counter.tyr
    Counter.css
```

No es necesario escribir `import "./Header.css"` en su componente ni `@import` en `style.css`. `tyrus build` detecta y vincula los estilos automáticamente.

## Aislamiento de Selectores

Durante la compilación, el compilador de Tyrus:
1. Marca los elementos producidos por el componente con un atributo estable derivado de la ruta normalizada del módulo relativa al proyecto, como `data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"`; así, los componentes con el mismo nombre base permanecen diferenciados.
2. Añade como prefijo a cada selector del archivo `.css` el selector del atributo del componente.

Por ejemplo, un selector escrito en `Header.css`:

```css
.nav-link:is(.primary, .active) {
    color: #4a90e2;
}

.brand {
    font-weight: 700;
}
```

Se transforma en:

```css
[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"] .nav-link:is(.primary, .active),
[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"].nav-link:is(.primary, .active) {
    color: #4a90e2;
}

[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"] .brand,
[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"].brand {
    font-weight: 700;
}
```

Las listas de selectores se dividen solo en las comas de nivel superior, por lo que las comas dentro de `:is()`, `:not()`, selectores de atributos, cadenas y comentarios se conservan. Las reglas de estilo anidadas admiten `&` para referirse al selector padre y anidamiento descendiente implícito cuando se omite `&`; las listas de selectores anidadas se expanden para cada selector padre. Las reglas de agrupación anidadas como `@media`, `@supports`, `@container`, `@layer` y `@starting-style` conservan el ámbito del padre. El anidamiento se limita a 64 niveles y 4.096 selectores expandidos por regla para limitar el trabajo de compilación. Las reglas de agrupación en la raíz de la hoja también reciben el ámbito de forma recursiva. Cada nombre de keyframe escrito como identificador simple recibe un prefijo derivado de la ruta del componente, y las referencias correspondientes en `animation` y `animation-name` de esa hoja se reescriben con el mismo nombre; los nombres entrecomillados o con escapes se rechazan. Las referencias de animación sin un keyframe local correspondiente permanecen sin cambios. Los comentarios CSS alrededor de una propiedad `animation` o `animation-name`, incluidos los comentarios con dos puntos, no interfieren con la reescritura de keyframes y se conservan en la hoja de estilos generada. Las at-rules de declaración se conservan. Se conservan los bloques equilibrados entre llaves en los valores de propiedades personalizadas, incluidos bloques anidados y punto y coma. Los selectores globales como `html`, `body` y `:root`, las importaciones, los namespaces, las declaraciones de charset, las at-rules desconocidas y las at-rules de declaración anidadas se rechazan con un error de compilación en lugar de reescribirse incorrectamente; mueve esas reglas al `style.css` global hasta que sean compatibles.

Estos atributos derivados de la ruta impiden que componentes con el mismo nombre base compartan el ámbito de los selectores. Así, los estilos definidos para `Header` no afectan clases coincidentes de otro componente.

## Selectores Anidados

Usa `&` para incluir el selector padre completo. Sin `&`, el selector anidado apunta a un descendiente. Tyrus expande estas reglas durante la compilación, por lo que la hoja de estilos emitida no depende del soporte nativo del navegador para CSS anidado:

```css
.card {
    color: #1f2937;

    &:hover {
        color: #111827;
    }

    .title {
        font-weight: 700;
    }

    @media (max-width: 40rem) {
        & .icon {
            display: none;
        }
    }
}
```

El compilador limita el anidamiento a 64 niveles y 4.096 selectores expandidos por regla. `@starting-style` se trata como una regla de agrupación y sus selectores reciben el ámbito del componente en la raíz de la hoja o dentro de una regla del componente. Las at-rules de declaración siguen sin ser compatibles dentro de reglas del componente; se conservan las at-rules de declaración en la raíz, como `@font-face`.

## Hoja de Estilos Unificada para Producción

Al compilar para producción (`tyrus build`), todos los estilos de componentes se combinan junto con el archivo raíz `style.css` en una única hoja optimizada `dist/app.css`.
