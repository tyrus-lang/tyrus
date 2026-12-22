---
title: Dynamic
description: Render components or HTML tags dynamically at runtime in tyrus:web.
---

# Dynamic

`<Dynamic>` renders a component or HTML element decided dynamically at runtime through a reactive signal, variable, or prop, without requiring repetitive conditional branches.

<SignatureBlock label="Signature">&lt;Dynamic component={componentOrTag} {...props}&gt;{children}&lt;/Dynamic&gt;</SignatureBlock>

## Usage with Components

Pass a component function to the `component` prop, or an expression that chooses one from a signal:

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

## Usage with HTML Tags

`<Dynamic>` also accepts string tag names, switching elements reactively:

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

## Forwarding Props and Children

Any additional props passed to `<Dynamic>` are automatically forwarded to the target component or tag:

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

## Interface Reference

See [`DynamicProps`](./types.md#dynamicprops) for interface details.
