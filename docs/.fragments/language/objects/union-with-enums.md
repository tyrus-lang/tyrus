```tyrus
enum EventKind {
    Click,
    KeyPress,
    Submit,
}

type Event =
    | { kind: EventKind.Click; x: i32; y: i32 }
    | { kind: EventKind.KeyPress; key: string }
    | { kind: EventKind.Submit; formId: string };

const handleEvent = (event: Event): void => {
    match (event) {
        when ({ kind: EventKind.Click, x, y }) => {
            console.log(`Click at (${x}, ${y})`); // "Click at (10, 20)"
        }
        when ({ kind: EventKind.KeyPress, key }) => {
            console.log(`Key: ${key}`); // "Key: enter"
        }
        when ({ kind: EventKind.Submit, formId }) => {
            console.log(`Submit: ${formId}`); // "Submit: login"
        }
    }
};
```
