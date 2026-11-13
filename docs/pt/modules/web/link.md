---
title: Link e NavLink
description: Âncoras de navegação declarativa para aplicações de página única (SPA).
---

# Link e NavLink

`Link` e `NavLink` renderizam âncoras de navegação que interceptam cliques do usuário e realizam o roteamento instantâneo no cliente sem recarregar a página.

<SignatureBlock label="Assinatura">Link(props: LinkProps, ...children: VNode[]): VNode
NavLink(props: NavLinkProps, ...children: VNode[]): VNode</SignatureBlock>

## Link

Use `<Link>` para navegação padrão no cliente:

```tyrus
import { Link } from "tyrus:web";

export const Footer = () => {
    return (
        <footer>
            <Link to="/privacy">Privacy Policy</Link>
            <Link to="/terms">Terms of Service</Link>
        </footer>
    );
};
```

## NavLink

`<NavLink>` é um link de navegação especializado que detecta automaticamente se o seu destino corresponde à rota ativa no momento. Quando ativo, ele adiciona automaticamente a classe CSS de estado ativo (por padrão `"active"`).

```tyrus
import { NavLink } from "tyrus:web";

export const Navigation = () => {
    return (
        <nav class="nav-bar">
            <NavLink to="/" class="nav-item">Home</NavLink>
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

### NavLinkProps

| Propriedade | Tipo | Descrição |
|-------------|------|-----------|
| `to` | `string` | Caminho de destino. |
| `class` | `string?` | Nome de classe CSS base. |
| `activeClass` | `string?` | Classe CSS aplicada quando ativo (padrão: `"active"`). |
