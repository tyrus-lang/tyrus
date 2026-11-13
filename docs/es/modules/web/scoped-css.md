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
1. Marca los elementos producidos por el componente con un atributo exclusivo `data-tyr="<Componente>"`.
2. Añade como prefijo a cada selector del archivo `.css` el selector del atributo del componente.

Por ejemplo, un selector escrito en `Header.css`:

```css
.nav-link {
    color: #4a90e2;
}

.brand {
    font-weight: 700;
}
```

Se transforma en:

```css
[data-tyr="Header"] .nav-link,
[data-tyr="Header"].nav-link {
    color: #4a90e2;
}

[data-tyr="Header"] .brand,
[data-tyr="Header"].brand {
    font-weight: 700;
}
```

Esto garantiza que las reglas de `Header` nunca afecten ni entren en conflicto con clases del mismo nombre en otros componentes.

## Hoja de Estilos Unificada para Producción

Al compilar para producción (`tyrus build`), todos los estilos de componentes se combinan junto con el archivo raíz `style.css` en una única hoja optimizada `dist/app.css`.
