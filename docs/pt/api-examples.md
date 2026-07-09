---
outline: deep
---

# Exemplos de API de Runtime

Esta página demonstra o uso de algumas APIs de runtime fornecidas pelo VitePress.

A API principal `useData()` pode ser usada para acessar dados de site, tema e página da página atual. Ela funciona tanto em arquivos `.md` quanto em arquivos `.vue`:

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

### Dados do Tema
<pre>{{ theme }}</pre>

### Dados da Página
<pre>{{ page }}</pre>

### Frontmatter da Página
<pre>{{ frontmatter }}</pre>

## Mais

Veja a documentação da [lista completa de APIs de runtime](https://vitepress.dev/reference/runtime-api#usedata).
