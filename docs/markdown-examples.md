# Markdown Extension Examples

This page demonstrates some of the built-in markdown extensions provided by VitePress.

## Syntax Highlighting

VitePress provides Syntax Highlighting powered by [Shiki](https://github.com/shikijs/shiki), with additional features like line-highlighting:

**Input**

<!-- @include: ./.fragments/markdown-examples/syntax-highlighting.md -->
export default {
  data () {
    return {
      msg: 'Highlighted!'
    }
  }
}
<!-- @include: ./.fragments/markdown-examples/syntax-highlighting-2.md -->

**Output**

<!-- @include: ./.fragments/markdown-examples/syntax-highlighting-3.md -->

## Custom Containers

**Input**

<!-- @include: ./.fragments/markdown-examples/custom-containers.md -->

**Output**

::: info
This is an info box.
:::

::: tip
This is a tip.
:::

::: warning
This is a warning.
:::

::: danger ALERT
This is a dangerous warning.
:::

::: details
This is a details block.
:::

## More

Check out the documentation for the [full list of markdown extensions](https://vitepress.dev/guide/markdown).

<ExampleLinkCard url="[https://titenq.com.br](https://titenq.com.br)">
  <template #title>Project Hub</template>
  <template #description>Developer Tools Hub.</template>
</ExampleLinkCard>

<br>

# Project Contributors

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

<!-- @include: ./.fragments/markdown-examples/git-diff-simulator.md -->

<br>

# Build-Time Data Loading

<script setup> 
  import { data } from './.vitepress/project.data.ts'

  const json = JSON.stringify(data.packageJson.scripts, null, 2)
</script>

<pre>
  <code>
  {{ json }}
  </code>
</pre>

<br>

# Focus, Error, and Warning

<!-- @include: ./.fragments/markdown-examples/focus-error-and-warning.md -->

<!-- @include: ./.fragments/markdown-examples/focus-error-and-warning-2.md -->

<!-- @include: ./.fragments/markdown-examples/focus-error-and-warning-3.md -->

<br>

# Badges

<br>

<Badge type="tip" text="Tip" />
<Badge type="info" text="Info" />
<Badge type="danger" text="Deprecated" />
<Badge type="warning" text="Alert" />
