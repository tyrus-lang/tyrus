```tyrus
import { PointerEvent, signal } from "tyrus:web";

export const DragHandle = () => {
    let [x, setX] = signal<i32>(0);
    const start = (event: PointerEvent): void => {
        if (event.isPrimary) {
            event.currentTarget.setPointerCapture(event.pointerId);
        }
    };
    const move = (event: PointerEvent): void => {
        if (event.currentTarget.hasPointerCapture(event.pointerId)) {
            setX(event.clientX);
        }
    };
    return (<div class="handle" onPointerDown={start} onPointerMove={move}>{x}</div>);
};
```
