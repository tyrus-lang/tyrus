```tyrus
import { DataTransfer, DragEvent } from "tyrus:web";

export const DraggableCard = () => {
    const start = (event: DragEvent): void => {
        let transfer: DataTransfer = event.dataTransfer;
        transfer.setData("text/plain", "card-1");
        transfer.effectAllowed = "move";
    };
    return (<article draggable="true" onDragStart={start}>Card</article>);
};
```
