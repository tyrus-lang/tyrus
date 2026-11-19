---
title: CSS com Escopo
description: Estilização com escopo por componente sem configuração no Tyrus Web.
---

# CSS com Escopo

O Tyrus Web oferece estilização com escopo automático para componentes sem exigir plugins de empacotadores, módulos CSS ou declarações manuais de importação.

## Convenção de Arquivos Irmãos

Para associar estilos a um componente com escopo, basta colocar um arquivo `.css` no mesmo diretório e com o mesmo nome base do seu componente `.tyr`:

```text
src/
  components/
    Header.tyr
    Header.css
    Counter.tyr
    Counter.css
```

Não é necessário escrever `import "./Header.css"` no seu componente nem `@import` no `style.css`. O comando `tyrus build` descobre e vincula os estilos automaticamente.

## Isolamento de Seletores

Durante a compilação, o compilador Tyrus:
1. Marca os elementos produzidos pelo componente com um atributo estável derivado do caminho normalizado do módulo relativo ao projeto, como `data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"`; assim, componentes com o mesmo nome base permanecem distintos.
2. Prefixa cada seletor presente no arquivo `.css` companheiro com o seletor do atributo do componente.

Por exemplo, um seletor escrito em `Header.css`:

```css
.nav-link:is(.primary, .active) {
    color: #4a90e2;
}

.brand {
    font-weight: 700;
}
```

É transformado em:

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

As listas de seletores são divididas somente nas vírgulas do nível superior, preservando as vírgulas em `:is()`, `:not()`, seletores de atributo, strings e comentários. Regras de agrupamento como `@media`, `@supports`, `@container` e `@layer` recebem escopo recursivamente. Cada nome de keyframe escrito como identificador simples recebe um prefixo derivado do caminho do componente, e as referências correspondentes em `animation` e `animation-name` nessa folha são reescritas para o mesmo nome; nomes entre aspas ou com escapes são rejeitados. Referências de animação sem keyframe local correspondente permanecem inalteradas. At-rules de declaração são preservadas. Seletores globais como `html`, `body` e `:root`, imports, namespaces, declarações de charset, at-rules desconhecidas, regras de estilo aninhadas e propriedades customizadas com valores entre chaves são rejeitados com erro de compilação em vez de serem reescritos incorretamente; mova essas regras para o `style.css` global até que tenham suporte.

Esses atributos derivados do caminho impedem que componentes com o mesmo nome base compartilhem o escopo dos seletores. Assim, os estilos definidos para `Header` não vazam para classes correspondentes de outro componente.

## Folha de Estilos Unificada para Produção

Ao compilar para produção (`tyrus build`), todos os estilos de componentes são agrupados junto com o `style.css` raiz em um arquivo único e otimizado `dist/app.css`.
