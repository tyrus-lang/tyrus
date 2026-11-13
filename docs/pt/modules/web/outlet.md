---
title: Outlet
description: Renderize o conteúdo da rota filha correspondente em layouts persistentes.
---

# Outlet

`<Outlet />` define o ponto de inserção onde as rotas filhas são renderizadas dentro de um componente de layout pai.

<SignatureBlock label="Assinatura">Outlet(): VNode</SignatureBlock>

Ao construir layouts aninhados, `<Outlet />` permite que o layout envolvente (como cabeçalhos de dashboard ou barras laterais) permaneça montado enquanto as rotas filhas são atualizadas dinamicamente dentro do espaço reservado pelo outlet.

## Uso

```tyrus
import { Outlet } from "tyrus:web";
import { Sidebar } from "./Sidebar";

export const DashboardLayout = () => {
    return (
        <div class="dashboard-shell">
            <Sidebar />
            <div class="dashboard-content">
                <Outlet />
            </div>
        </div>
    );
};
```
