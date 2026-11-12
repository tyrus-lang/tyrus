```tyrus
import { mount, signal, VNode } from "tyrus:web";

interface CounterProps {
    initialCount?: i32;
}

const Counter = (props: CounterProps): VNode => {
    const [count, setCount] = signal<i32>(props.initialCount ?? 0);

    return (
        <div class="card">
            <p>Count: {count}</p>
            <button onClick={() => setCount(count + 1)}>Increment</button>
        </div>
    );
};

mount("#app", <Counter initialCount={0} />);
```
