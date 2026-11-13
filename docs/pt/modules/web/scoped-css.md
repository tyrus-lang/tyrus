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
1. Marca os elementos produzidos pelo componente com um atributo exclusivo `data-tyr="<Componente>"`.
2. Prefixa cada seletor presente no arquivo `.css` companheiro com o seletor do atributo do componente.

Por exemplo, um seletor escrito em `Header.css`:

```css
.nav-link {
    color: #4a90e2;
}

.brand {
    font-weight: 700;
}
```

É transformado em:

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

Isso garante que os estilos definidos para `Header` nunca vazem ou entrem em conflito com classes de mesmo nome em outros componentes.

## Folha de Estilos Unificada para Produção

Ao compilar para produção (`tyrus build`), todos os estilos de componentes são agrupados junto com o `style.css` raiz em um arquivo único e otimizado `dist/app.css`.
