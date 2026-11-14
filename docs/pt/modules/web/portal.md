---
title: Portal
description: Renderize elementos filhos em um elemento DOM externo ou no body no tyrus:web.
---

# Portal

`<Portal>` renderiza seus elementos filhos em um contêiner designado no DOM (como `document.body` ou um seletor CSS específico), permitindo que diálogos modais, tooltips e avisos escapem de limitações de overflow e empilhamento z-index do elemento pai.

<SignatureBlock label="Assinatura">&lt;Portal mount={selector | element}&gt;{children}&lt;/Portal&gt;</SignatureBlock>

## Usage

Por padrão, o `<Portal>` insere seus filhos diretamente no `document.body`:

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

Especifique um contêiner de destino com a propriedade `mount` utilizando um seletor CSS ou referência de elemento:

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

Quando o componente que envolve o `<Portal>` for desmontado ou a renderização condicional for desativada, o contêiner montado é automaticamente removido do elemento DOM de destino.

## Interface Reference

Consulte [`PortalProps`](./types.md#portalprops) para os detalhes completos da interface.
