---
title: Portal
description: Render children into an external DOM element or document body in tyrus:web.
---

# Portal

`<Portal>` mounts its child elements into a designated container in the DOM (such as `document.body` or a specific selector), allowing modal dialogs, tooltips, and toasts to escape parent overflow and z-index stacking contexts.

<SignatureBlock label="Signature">&lt;Portal mount={selector | element}&gt;{children}&lt;/Portal&gt;</SignatureBlock>

## Usage

By default, `<Portal>` appends its rendered children directly to `document.body`:

```tyrus
import { Portal, Show, signal, VNode } from "tyrus:web";

export const ModalDialog = (): VNode => {
    let [isOpen, setIsOpen] = signal<boolean>(false);

    return (
        <div>
            <button onClick={() => setIsOpen(true)}>Open Modal</button>
            <Show when={isOpen()}>
                <Portal>
                    <div class="modal-backdrop">
                        <div class="modal-card">
                            <h3>Overlay Dialog</h3>
                            <p>Rendered outside parent stacking context.</p>
                            <button onClick={() => setIsOpen(false)}>Close</button>
                        </div>
                    </div>
                </Portal>
            </Show>
        </div>
    );
};
```

## Custom Mount Target

Specify a custom container with the `mount` prop using a CSS selector or an element reference:

```tyrus
import { Portal, VNode } from "tyrus:web";

export const NotificationToast = (): VNode => {
    return (
        <Portal mount="#toast-container">
            <div class="toast">Operation completed successfully</div>
        </Portal>
    );
};
```

## Automatic Cleanup

When the component enclosing the `<Portal>` unmounts or conditional rendering hides it, the mounted container is automatically removed from the target DOM element.

## Interface Reference

See [`PortalProps`](./types.md#portalprops) for full interface details.
