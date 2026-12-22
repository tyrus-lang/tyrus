```tyrus
import { MouseEvent, signal } from "tyrus:web";

export const Column = () => {
    let [inside, setInside] = signal<boolean>(false);
    const leave = (event: MouseEvent): void => {
        if (!event.currentTarget.contains(event.relatedTarget)) {
            setInside(false);
        }
    };
    return (<section onMouseEnter={() => setInside(true)} onMouseLeave={leave}>{inside ? "inside" : "outside"}</section>);
};
```
