---
title: Dynamic
description: Render components or HTML tags dynamically at runtime in tyrus:web.
---

# Dynamic

`<Dynamic>` renders a component or HTML element decided dynamically at runtime through a reactive signal, variable, or prop, without requiring repetitive conditional branches.

<SignatureBlock label="Signature">&lt;Dynamic component={componentOrTag} {...props}&gt;{children}&lt;/Dynamic&gt;</SignatureBlock>

## Usage with Components

Pass a component function or a signal holding a component to the `component` prop:

```tyrus
import { Dynamic, signal, VNode } from "tyrus:web";

export const Overview = (): VNode => {
    return <section>Overview view content</section>;
};

export const Details = (): VNode => {
    return <section>Detailed metrics and logs</section>;
};

export const DynamicPanel = (): VNode => {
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

## Usage with HTML Tags

`<Dynamic>` also accepts string tag names, switching elements reactively:

```tyrus
import { Dynamic, signal, VNode } from "tyrus:web";

export const HeadingSwitcher = (): VNode => {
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

## Forwarding Props and Children

Any additional props passed to `<Dynamic>` are automatically forwarded to the target component or tag:

```tyrus
import { Dynamic, VNode } from "tyrus:web";

interface CustomButtonProps {
    label: string;
    onClick: () => void;
}

export const CustomButton = (props: CustomButtonProps): VNode => {
    return <button onClick={props.onClick}>{props.label}</button>;
};

export const View = (): VNode => {
    return (
        <Dynamic
            component={CustomButton}
            label="Click me"
            onClick={() => {}}
        />
    );
};
```

## Interface Reference

See [`DynamicProps`](./types.md#dynamicprops) for interface details.
