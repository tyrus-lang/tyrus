---
title: Dynamic
description: Renderização de componentes ou tags HTML dinamicamente em tempo de execução no tyrus:web.
---

# Dynamic

O `<Dynamic>` renderiza um componente ou elemento HTML decidido dinamicamente em tempo de execução por meio de um sinal reativo, variável ou propriedade, sem a necessidade de cadeias de condicionais repetitivas.

<SignatureBlock label="Assinatura">&lt;Dynamic component={componentOrTag} {...props}&gt;{children}&lt;/Dynamic&gt;</SignatureBlock>

## Uso com Componentes

Passe uma função de componente para a propriedade `component`, ou uma expressão que escolhe uma a partir de um sinal:

```tyrus
import { Dynamic, signal } from "tyrus:web";

export const Overview = () => {
    return <section>Overview view content</section>;
};

export const Details = () => {
    return <section>Detailed metrics and logs</section>;
};

export const DynamicPanel = () => {
    let [activeTab, setActiveTab] = signal<string>("overview");

    return (
        <div>
            <div class="tab-controls">
                <button onClick={() => setActiveTab("overview")}>Overview</button>
                <button onClick={() => setActiveTab("details")}>Details</button>
            </div>
            <Dynamic component={activeTab === "overview" ? Overview : Details} />
        </div>
    );
};
```

## Uso com Tags HTML

O `<Dynamic>` também aceita nomes de tags em string, alternando elementos de forma reativa:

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

## Encaminhamento de Propriedades e Filhos

Quaisquer propriedades adicionais passadas para `<Dynamic>` são automaticamente encaminhadas para o componente ou elemento alvo:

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

## Referência de Interface

Consulte [`DynamicProps`](./types.md#dynamicprops) para detalhes da interface.
