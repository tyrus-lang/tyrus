# Ejemplos de Extensiones de Markdown

Esta página demuestra algunas de las extensiones de markdown integradas proporcionadas por VitePress.

## Syntax Highlighting

VitePress proporciona Syntax Highlighting con [Shiki](https://github.com/shikijs/shiki), incluyendo recursos adicionales como resaltado de líneas:

**Entrada**

````md
```js{4}
export default {
  data () {
    return {
      msg: 'Highlighted!'
    }
  }
}
```
````

**Salida**

```js{4}
export default {
  data () {
    return {
      msg: 'Highlighted!'
    }
  }
}
```

## Containers Personalizados

**Entrada**

```md
::: info
This is an info box.
:::

::: tip
This is a tip.
:::

::: warning
This is a warning.
:::

::: danger
This is a dangerous warning.
:::

::: details
This is a details block.
:::
```

**Salida**

::: info
This is an info box.
:::

::: tip
This is a tip.
:::

::: warning
This is a warning.
:::

::: danger
This is a dangerous warning.
:::

::: details
This is a details block.
:::

## Más

Consulta la documentación de la [lista completa de extensiones de markdown](https://vitepress.dev/guide/markdown).

<ExampleLinkCard url="[https://titenq.com.br](https://titenq.com.br)">
  <template #title>Centro de proyectos</template>
  <template #description>Centro de herramientas para desarrolladores.</template>
</ExampleLinkCard>

<br>

# Colaboradores del proyecto

<VPTeamMembers :members="[
  {
    avatar: 'https://avatars.githubusercontent.com/u/29709832?s=400&u=d14f6fdc0b30bc3104c260d1117eba44d32c3601&v=4',
    name: 'TitenQ',
    title: 'Core Developer',
    links: [{ icon: 'github', link: 'https://github.com/titenq' }]
  }
]" />

<br>

# Git Diff Simulator

```tyrus
function v1() {
  console.log("old version") // [!code --]
  console.log("new version") // [!code ++]
}
```

<br>

# Build-Time Data Loading

<script setup> 
  import { data } from '../.vitepress/project.data.ts'

  const json = JSON.stringify(data.packageJson.scripts, null, 2)
</script>

<pre>
  <code>
  {{ json }}
  </code>
</pre>

<br>

# Focus, Error, and Warning

```text
[!code focus]
[!code error]
[!code warning]

const token = "12345"; // [!code error]
const url = "http://localhost:3000"; // [!code warning]

const token = "12345"; // [!code error]
const focus = true; // [!code focus]
const url = "http://localhost:3000"; // [!code warning]
```

```tyrus
const token = "12345"; // [!code error]
const url = "http://localhost:3000"; // [!code warning]
```

```tyrus
const token = "12345"; // [!code error]
const focus = true; // [!code focus]
const url = "http://localhost:3000"; // [!code warning]
```

<br>

# Badges

<br>

<Badge type="tip" text="Tip" />
<Badge type="info" text="Info" />
<Badge type="danger" text="Deprecated" />
<Badge type="warning" text="Alert" />
