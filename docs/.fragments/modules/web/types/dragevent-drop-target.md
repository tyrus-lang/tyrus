```tyrus
import { DataTransfer, DragEvent } from "tyrus:web";

export const DropZone = () => {
    const allowDrop = (event: DragEvent): void => {
        event.preventDefault();
        let transfer: DataTransfer = event.dataTransfer;
        transfer.dropEffect = "move";
    };
    const drop = (event: DragEvent): void => {
        event.preventDefault();
        const transfer: DataTransfer = event.dataTransfer;
        print(transfer.getData("text/plain"));
    };
    return (<section onDragOver={allowDrop} onDrop={drop}>Drop here</section>);
};
```
