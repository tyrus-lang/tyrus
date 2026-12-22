```tyrus
type Handler = (message: string) => void;

let handlers: Record<string, Handler[]> = {};

const on = (event: string, handler: Handler): void => {
    handlers[event] = [...(handlers[event] ?? []), handler];
};

const emit = (event: string, message: string): void => {
    for (const handler of handlers[event] ?? []) {
        handler(message);
    }
};

on("error", (message) => print(message));
on("error", (message) => print(message.toUpperCase()));
emit("error", "disk full"); // disk full, DISK FULL
```
