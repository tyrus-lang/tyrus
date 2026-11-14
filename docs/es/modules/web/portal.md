---
title: Portal
description: Renderice elementos secundarios en un elemento DOM externo o en body en tyrus:web.
---

# Portal

`<Portal>` renderiza sus elementos secundarios en un contenedor designado en el DOM (como `document.body` o un selector CSS específico), permitiendo que diálogos modales, tooltips y avisos escapen de las restricciones de overflow y apilamiento z-index del elemento contenedor padre.

<SignatureBlock label="Firma">&lt;Portal mount={selector | element}&gt;{children}&lt;/Portal&gt;</SignatureBlock>

## Usage

Por defecto, `<Portal>` inserta sus elementos secundarios directamente en `document.body`:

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

Especifique un contenedor de destino con la propiedad `mount` mediante un selector CSS o referencia de elemento:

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

Cuando el componente contenedor del `<Portal>` se desmonta o la renderización condicional se desactiva, el contenedor montado se elimina automáticamente del elemento DOM de destino.

## Interface Reference

Consulte [`PortalProps`](./types.md#portalprops) para conocer los detalles completos de la interfaz.
