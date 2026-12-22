```tyrus
enum InputEvent {
    Click { x: i32, y: i32 },
    KeyPress { key: string },
    Submit { formId: string },
}

const handleEvent = (event: InputEvent): void => {
    match (event) {
        InputEvent.Click { x, y } => {
            print(`Click at (${x}, ${y})`);
        }
        InputEvent.KeyPress { key } => {
            print(`Key: ${key}`);
        }
        InputEvent.Submit { formId } => {
            print(`Submit: ${formId}`);
        }
    }
};

handleEvent(InputEvent.Click { x: 10, y: 20 }); // Click at (10, 20)
handleEvent(InputEvent.KeyPress { key: "enter" }); // Key: enter
handleEvent(InputEvent.Submit { formId: "login" }); // Submit: login
```
