# Exemplos de Extensões de Markdown

Esta página demonstra algumas das extensões de markdown integradas fornecidas pelo VitePress.

## Realce de sintaxe

O VitePress oferece realce de sintaxe com [Shiki](https://github.com/shikijs/shiki), incluindo recursos adicionais, como destaque de linhas:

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

**Saída**

<!-- @include: ../.fragments/markdown-examples/syntax-highlighting-3.md -->

## Containers Customizados

**Entrada**

<!-- @include: ../.fragments/markdown-examples/custom-containers.md -->

**Saída**

::: info
Esta é uma caixa informativa.
:::

::: tip
Esta é uma dica.
:::

::: warning
Este é um aviso.
:::

::: danger
Este é um aviso grave.
:::

::: details
Este bloco exibe detalhes.
:::

## Mais

Veja a documentação da [lista completa de extensões de markdown](https://vitepress.dev/guide/markdown).

<ExampleLinkCard url="[https://titenq.com.br](https://titenq.com.br)">
  <template #title>Central de Projetos</template>
  <template #description>Central de ferramentas do desenvolvedor.</template>
</ExampleLinkCard>

<br>

# Contribuidores do Projeto

<VPTeamMembers :members="[
  {
    avatar: 'https://avatars.githubusercontent.com/u/29709832?s=400&u=d14f6fdc0b30bc3104c260d1117eba44d32c3601&v=4',
    name: 'TitenQ',
    title: 'Core Developer',
    links: [{ icon: 'github', link: 'https://github.com/titenq' }]
  }
]" />

<br>

# Simulador de diferenças do Git

<!-- @include: ../.fragments/markdown-examples/git-diff-simulator.md -->

<br>

# Carregamento de dados durante a compilação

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
