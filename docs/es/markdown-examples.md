# Ejemplos de Extensiones de Markdown

Esta página demuestra algunas de las extensiones de markdown integradas proporcionadas por VitePress.

## Resaltado de sintaxis

VitePress ofrece resaltado de sintaxis con [Shiki](https://github.com/shikijs/shiki), incluidos recursos adicionales como el resaltado de líneas:

**Entrada**

<!-- @include: ../.fragments/markdown-examples/syntax-highlighting.md -->
export default {
  data () {
    return {
      msg: 'Highlighted!'
    }
  }
}
<!-- @include: ../.fragments/markdown-examples/syntax-highlighting-2.md -->

**Salida**

<!-- @include: ../.fragments/markdown-examples/syntax-highlighting-3.md -->

## Contenedores personalizados

**Entrada**

<!-- @include: ../.fragments/markdown-examples/custom-containers.md -->

**Salida**

::: info
Este es un cuadro informativo.
:::

::: tip
Este es un consejo.
:::

::: warning
Esta es una advertencia.
:::

::: danger
Esta es una advertencia grave.
:::

::: details
Este bloque muestra detalles.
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

# Simulador de diferencias de Git

<!-- @include: ../.fragments/markdown-examples/git-diff-simulator.md -->

<br>

# Carga de datos durante la compilación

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

<!-- @include: ../.fragments/markdown-examples/focus-error-and-warning.md -->

<!-- @include: ../.fragments/markdown-examples/focus-error-and-warning-2.md -->

<!-- @include: ../.fragments/markdown-examples/focus-error-and-warning-3.md -->

<br>

# Badges

<br>

<Badge type="tip" text="Tip" />
<Badge type="info" text="Info" />
<Badge type="danger" text="Deprecated" />
<Badge type="warning" text="Alert" />
