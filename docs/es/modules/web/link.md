---
title: Link y NavLink
description: Enlaces de navegación declarativa para aplicaciones de página única (SPA).
---

# Link y NavLink

`Link` y `NavLink` renderizan enlaces de navegación que interceptan los clics del usuario y realizan la transición en el cliente sin recargar la página completa.

<SignatureBlock label="Firma">Link(props: LinkProps, ...children: VNode[]): VNode
NavLink(props: NavLinkProps, ...children: VNode[]): VNode</SignatureBlock>

## Link

Utilice `<Link>` para la navegación estándar en el cliente:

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

`<NavLink>` es un enlace de navegación especializado que detecta automáticamente si su destino coincide con la ruta activa en ese momento. Cuando está activo, añade automáticamente la clase CSS de estado activo (por defecto `"active"`).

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

## Propiedades

### LinkProps

| Propiedad | Tipo | Descripción |
|-----------|------|-------------|
| `to` | `string` | Ruta de destino (ej: `"/signal"`). |
| `class` | `string?` | Nombre de clase CSS opcional. |

### NavLinkProps

| Propiedad | Tipo | Descripción |
|-----------|------|-------------|
| `to` | `string` | Ruta de destino. |
| `class` | `string?` | Nombre de clase CSS base. |
| `activeClass` | `string?` | Clase CSS aplicada al estar activo (por defecto: `"active"`). |
