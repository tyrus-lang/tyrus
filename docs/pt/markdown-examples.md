# Exemplos de Extensões de Markdown

Esta página demonstra algumas das extensões de markdown integradas fornecidas pelo VitePress.

## Syntax Highlighting

O VitePress fornece Syntax Highlighting com [Shiki](https://github.com/shikijs/shiki), incluindo recursos adicionais como destaque de linha:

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

**Saída**

```js{4}
export default {
  data () {
    return {
      msg: 'Highlighted!'
    }
  }
}
```

## Containers Customizados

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

**Saída**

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

# Git Diff Simulator

```rsts
function v1() {
  console.log("old version") // [!code --]
  console.log("new version") // [!code ++]
}
```
