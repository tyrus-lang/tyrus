---
title: Listas virtualizadas
description: Un `<VirtualFor>` renderiza solo la parte visible de una colección grande, más un margen configurable. Las filas deben tener una altura fija y positiva para que la geometría de los espaciadores siga siendo exacta durante el desplazamiento.
---

# Listas virtualizadas

Un `<VirtualFor>` renderiza solo la parte visible de una colección grande, más un margen configurable. Las filas deben tener una altura fija y positiva para que la geometría de los espaciadores siga siendo exacta durante el desplazamiento.

<SignatureBlock label="Firma">VirtualFor(props: VirtualForProps): VNode</SignatureBlock>

Usa `keyBy` para dar una identidad estable a cada fila. El valor debe ser una propiedad propia con una cadena única o un número finito. Las dimensiones no válidas, las claves ausentes o duplicadas y la falta de la función de renderizado se notifican como errores de runtime.

Esta primera versión admite filas de altura fija y un área visible de altura fija. Para contenido de altura variable, usa `<For>` o mide y normaliza las alturas antes de renderizar. El componente usa el contenedor de desplazamiento del navegador y no instala timers ni listeners globales.

Cuando la propia región de desplazamiento tiene el foco, las flechas arriba/abajo avanzan una fila, Page Up/Down avanza un área visible y Home/End salta al inicio o al final. Los eventos de teclado originados en controles dentro de una fila no se interceptan.

El ejemplo mantiene solo una ventana pequeña de 10.000 registros en el DOM. El callback recibe el índice original de la colección, también después del desplazamiento.

La altura virtual total se limita al rango de píxeles con signo de 32 bits (2.147.483.647 px); las colecciones mayores fallan explícitamente en lugar de producir posiciones incorrectas para los espaciadores.

```tyr
import { VirtualFor, VirtualForProps } from "tyrus:web";

type Row = { id: i32, label: string };
const rows: Row[] = [{ id: 0, label: "Record 0" }, { id: 1, label: "Record 1" }];

export const LargeList = () => (
    <VirtualFor each={rows} itemHeight={36} height={360} overscan={4} keyBy="id" aria-label="Records">
        {(row: Row, index: usize) => <div class="row">{index}: {row.label}</div>}
    </VirtualFor>
);
```

`VirtualForProps` describe las propiedades del componente. `itemHeight` y `height` son valores en píxeles. `overscan` agrega 3 filas antes y después del intervalo visible de forma predeterminada. `fallback` se renderiza para una colección vacía; `className` y `aria-label` se envían al contenedor de desplazamiento. Consulta la [referencia de VirtualForProps](./types/virtualforprops.md) para ver todas las propiedades.
