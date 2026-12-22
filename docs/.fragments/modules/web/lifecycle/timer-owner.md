```tyrus
import { VNode, mount, setTimeout, signal } from "tyrus:web";

interface ColumnProps {
    onMoved: () => void;
}

const Column = (props: ColumnProps): VNode => {
    const onMoved = props.onMoved;
    return <button onClick={() => onMoved()}>Move</button>;
};

const Board = (): VNode => {
    let [message, setMessage] = signal<string>("");
    const onMoved = (): void => {
        setMessage("Moved");
        setTimeout(() => setMessage(""), 2000);
    };
    return <section><Column onMoved={onMoved} /><p>{message}</p></section>;
};

const main = (): void => {
    mount("#app", <Board />);
};
```
