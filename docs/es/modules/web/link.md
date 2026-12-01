---
title: Link y NavLink
description: Enlaces de navegación declarativa para aplicaciones de página única (SPA).
---

# Link y NavLink

`Link` y `NavLink` representan elementos de ancla nativos e interceptan solo las navegaciones al mismo origen sin modificadores. Los clics modificados, las URL externas, las descargas, los destinos distintos del predeterminado y la navegación a fragmentos de la misma página conservan el comportamiento del navegador. El controlador `onClick` se ejecuta primero y puede impedir la navegación del enrutador con `preventDefault()`. Un destino `_blank` recibe `rel="noopener"` automáticamente y se elimina el token `opener` proporcionado.

<SignatureBlock label="Firma">Link(props: LinkProps, ...children: VNode[])
NavLink(props: NavLinkProps, ...children: VNode[])</SignatureBlock>

## Link

Utilice `<Link>` para la navegación estándar en el cliente. Los atributos nativos del ancla como `target`, `rel`, `download`, `id`, `title` y `aria-label` se reenvían al ancla renderizada:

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

`<NavLink>` detecta si el destino coincide con la ruta actual. De forma predeterminada, la ruta y sus rutas anidadas están activas; establece `exact={true}` para exigir una coincidencia exacta. El enlace activo recibe la clase CSS configurada (por defecto, `"active"`) y `aria-current="page"`, que se elimina cuando el enlace deja de estar activo.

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

## Propiedades

### LinkProps

| Propiedad | Tipo | Descripción |
|-----------|------|-------------|
| `to` | `string` | Ruta de destino (ej: `"/signal"`). |
| `class` | `string?` | Nombre de clase CSS opcional. |
| `className` | `string?` | Alias de `class`. |
| `target` | `string?` | Destino nativo del ancla; los destinos distintos de `_self` no se interceptan. |
| `rel` | `string?` | Atributo nativo de relación reenviado al ancla. |
| `download` | `(string | bool)?` | Atributo nativo de descarga; las descargas no se interceptan. |
| `id` | `string?` | Identificador nativo del ancla. |
| `title` | `string?` | Título nativo del ancla. |
| `aria-label` | `string?` | Nombre accesible del ancla. |
| `onClick` | `unknown?` | Controlador opcional; usa `preventDefault()` para cancelar la navegación del enrutador. |
| `prefetch` | `bool?` | Carga una ruta diferida coincidente al pasar el puntero o al recibir foco del teclado cuando es `true`; el valor predeterminado es `false`. |

### NavLinkProps

| Propiedad | Tipo | Descripción |
|-----------|------|-------------|
| `to` | `string` | Ruta de destino. |
| `class` | `string?` | Nombre de clase CSS base. |
| `className` | `string?` | Alias de `class`. |
| `activeClass` | `string?` | Clase CSS aplicada al estar activo (por defecto: `"active"`). |
| `exact` | `bool?` | Exige que la ruta actual coincida exactamente con `to`. |
| `target` | `string?` | Destino nativo del ancla; los destinos distintos de `_self` no se interceptan. |
| `rel` | `string?` | Atributo nativo de relación reenviado al ancla. |
| `download` | `(string | bool)?` | Atributo nativo de descarga; las descargas no se interceptan. |
| `id` | `string?` | Identificador nativo del ancla. |
| `title` | `string?` | Título nativo del ancla. |
| `aria-label` | `string?` | Nombre accesible del ancla. |
| `aria-current` | `string?` | Valor usado mientras está activo; por defecto es `"page"`. |
| `onClick` | `unknown?` | Controlador opcional; usa `preventDefault()` para cancelar la navegación del enrutador. |
| `prefetch` | `bool?` | Carga una ruta diferida coincidente al pasar el puntero o al recibir foco del teclado cuando es `true`; el valor predeterminado es `false`. |
