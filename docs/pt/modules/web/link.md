---
title: Link e NavLink
description: Âncoras de navegação declarativa para aplicações de página única (SPA).
---

# Link e NavLink

`Link` e `NavLink` renderizam elementos âncora nativos e interceptam somente navegações para a mesma origem sem modificadores. Cliques modificados, URLs externas, downloads, destinos diferentes do padrão e navegação para fragmentos da mesma página mantêm o comportamento do navegador. O handler `onClick` é executado primeiro e pode impedir a navegação do roteador com `preventDefault()`. Um destino `_blank` recebe `rel="noopener"` automaticamente, e o token `opener` fornecido é removido.

<SignatureBlock label="Assinatura">Link(props: LinkProps, ...children: VNode[])
NavLink(props: NavLinkProps, ...children: VNode[])</SignatureBlock>

## Link

Use `<Link>` para navegação padrão no cliente. Atributos nativos de âncora como `target`, `rel`, `download`, `id`, `title` e `aria-label` são encaminhados para a âncora renderizada:

```tyrus
import { Link } from "tyrus:web";

export const Footer = () => {
    return (
        <footer>
            <Link to="/privacy">Privacy Policy</Link>
            <Link to="/terms">Terms of Service</Link>
            <Link to="https://tyruslang.org/docs/" target="_blank" rel="noopener">Documentation</Link>
        </footer>
    );
};
```

## NavLink

`<NavLink>` detecta se o destino corresponde à rota atual. Por padrão, o caminho e suas rotas aninhadas ficam ativos; defina `exact={true}` para exigir uma correspondência exata. O link ativo recebe a classe CSS configurada (o padrão é `"active"`) e `aria-current="page"`, removido quando o link deixa de estar ativo.

```tyrus
import { NavLink } from "tyrus:web";

export const Navigation = () => {
    return (
        <nav class="nav-bar">
            <NavLink to="/" class="nav-item" exact={true}>Home</NavLink>
            <NavLink to="/signal" class="nav-item">Signals</NavLink>
            <NavLink to="/wasm" class="nav-item" activeClass="selected">WebAssembly</NavLink>
        </nav>
    );
};
```

## Propriedades

### LinkProps

| Propriedade | Tipo | Descrição |
|-------------|------|-----------|
| `to` | `string` | Caminho de destino (ex: `"/signal"`). |
| `class` | `string?` | Nome de classe CSS opcional. |
| `className` | `string?` | Alias de `class`. |
| `target` | `string?` | Destino nativo da âncora; destinos diferentes de `_self` não são interceptados. |
| `rel` | `string?` | Atributo nativo de relação encaminhado para a âncora. |
| `download` | `(string | bool)?` | Atributo nativo de download; downloads não são interceptados. |
| `id` | `string?` | Identificador nativo da âncora. |
| `title` | `string?` | Título nativo da âncora. |
| `aria-label` | `string?` | Nome acessível da âncora. |
| `onClick` | `unknown?` | Handler opcional; use `preventDefault()` para cancelar a navegação do roteador. |
| `prefetch` | `bool?` | Carrega uma rota sob demanda correspondente ao passar o ponteiro ou ao receber foco pelo teclado quando `true`; o padrão é `false`. |

### NavLinkProps

| Propriedade | Tipo | Descrição |
|-------------|------|-----------|
| `to` | `string` | Caminho de destino. |
| `class` | `string?` | Nome de classe CSS base. |
| `className` | `string?` | Alias de `class`. |
| `activeClass` | `string?` | Classe CSS aplicada quando ativo (padrão: `"active"`). |
| `exact` | `bool?` | Exige que a rota atual corresponda exatamente a `to`. |
| `target` | `string?` | Destino nativo da âncora; destinos diferentes de `_self` não são interceptados. |
| `rel` | `string?` | Atributo nativo de relação encaminhado para a âncora. |
| `download` | `(string | bool)?` | Atributo nativo de download; downloads não são interceptados. |
| `id` | `string?` | Identificador nativo da âncora. |
| `title` | `string?` | Título nativo da âncora. |
| `aria-label` | `string?` | Nome acessível da âncora. |
| `aria-current` | `string?` | Valor usado enquanto ativa; o padrão é `"page"`. |
| `onClick` | `unknown?` | Handler opcional; use `preventDefault()` para cancelar a navegação do roteador. |
| `prefetch` | `bool?` | Carrega uma rota sob demanda correspondente ao passar o ponteiro ou ao receber foco pelo teclado quando `true`; o padrão é `false`. |
