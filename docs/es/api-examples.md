---
outline: deep
---

# Ejemplos de API de Runtime

Esta página demuestra el uso de algunas APIs de runtime proporcionadas por VitePress.

La API principal `useData()` puede usarse para acceder a datos de site, theme y page de la página actual. Funciona tanto en archivos `.md` como en archivos `.vue`:

```md
<script setup>
import { useData } from 'vitepress'

const { theme, page, frontmatter } = useData()
</script>

## Results

### Theme Data
<pre>{{ theme }}</pre>

### Page Data
<pre>{{ page }}</pre>

### Page Frontmatter
<pre>{{ frontmatter }}</pre>
```

<script setup>
import { useData } from 'vitepress'

const { site, theme, page, frontmatter } = useData()
</script>

## Resultados

### Datos del Tema
<pre>{{ theme }}</pre>

### Datos de la Página
<pre>{{ page }}</pre>

### Frontmatter de la Página
<pre>{{ frontmatter }}</pre>

## Más

Consulta la documentación de la [lista completa de APIs de runtime](https://vitepress.dev/reference/runtime-api#usedata).
