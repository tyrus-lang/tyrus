```tyrus
import { VNode, mount, signal } from "tyrus:web";

interface BadgeProps {
    label: string;
    count: i32;
}

const Badge = (props: BadgeProps): VNode => {
    const initial = props.count;
    return <span title={props.label}>{props.count} now, {initial} at first</span>;
};

const App = (): VNode => {
    let [count, setCount] = signal<i32>(0);
    const doubled = (): i32 => count * 2;
    return (
        <button onClick={() => setCount(count + 1)}>
            <Badge label="Clicks" count={count} /> twice: {doubled()}
        </button>
    );
};

const main = (): void => {
    mount("#app", <App />);
};
```
