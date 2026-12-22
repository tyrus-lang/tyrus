```tyrus
import { Show, VNode, mount, signal } from "tyrus:web";

const Counter = (): VNode => {
    const [count, setCount] = signal(0);
    return (
        <section>
            <button onClick={() => setCount(count + 1)}>Clicked {count} times</button>
            <Show when={count >= 10}><p>That is a lot of clicks</p></Show>
        </section>
    );
};

const main = (): void => {
    mount("#app", <Counter />);
};
```
