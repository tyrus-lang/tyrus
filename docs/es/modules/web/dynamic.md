---
title: Dynamic
description: Renderizado de componentes o etiquetas HTML dinamicamente en tiempo de ejecucion en tyrus:web.
---

# Dynamic

`<Dynamic>` renderiza un componente o elemento HTML decidido dinamicamente en tiempo de ejecucion mediante una senal reactiva, variable o propiedad, sin necesidad de ramificaciones condicionales repetitivas.

<SignatureBlock label="Firma">&lt;Dynamic component={componentOrTag} {...props}&gt;{children}&lt;/Dynamic&gt;</SignatureBlock>

## Uso con Componentes

Pase una funcion de componente o una senal que contenga un componente a la propiedad `component`:

```tyrus
import { Dynamic, signal } from "tyrus:web";

export const Overview = () => {
    return <section>Overview view content</section>;
};

export const Details = () => {
    return <section>Detailed metrics and logs</section>;
};

export const DynamicPanel = () => {
    let [activeTab, setActiveTab] = signal<unknown>(Overview);

    return (
        <div>
            <div class="tab-controls">
                <button onClick={() => setActiveTab(Overview)}>Overview</button>
                <button onClick={() => setActiveTab(Details)}>Details</button>
            </div>
            <Dynamic component={activeTab} />
        </div>
    );
};
```

## Uso con Etiquetas HTML

`<Dynamic>` tambien acepta nombres de etiquetas como string, alternando elementos de forma reactiva:

```tyrus
import { Dynamic, signal } from "tyrus:web";

export const HeadingSwitcher = () => {
    let [headingLevel, setHeadingLevel] = signal<string>("h1");

    return (
        <div>
            <Dynamic component={headingLevel} class="title">
                Dynamic Title Element
            </Dynamic>
            <button onClick={() => setHeadingLevel("h2")}>Set to H2</button>
        </div>
    );
};
```

## Reenvio de Propiedades e Hijos

Cualquier propiedad adicional pasada a `<Dynamic>` se reenvia automaticamente al componente o elemento de destino:

```tyrus
import { Dynamic } from "tyrus:web";

interface CustomButtonProps {
    label: string;
    onClick: () => void;
}

export const CustomButton = (props: CustomButtonProps) => {
    return <button onClick={props.onClick}>{props.label}</button>;
};

export const View = () => {
    return (
        <Dynamic
            component={CustomButton}
            label="Click me"
            onClick={() => {}}
        />
    );
};
```

## Referencia de Interfaz

Consulte [`DynamicProps`](./types.md#dynamicprops) para conocer los detalles de la interfaz.
