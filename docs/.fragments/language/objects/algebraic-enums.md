```tyrus
enum Command {
    Quit,
    Move(i32, i32),
    ChangeColor { r: u8, g: u8, b: u8 },
}

const describe = (command: Command): i32 => {
    match (command) {
        Command.Quit => { return 0; }
        Command.Move(x, y) => { return x + y; }
        Command.ChangeColor { r, g, b } => { return r as i32 + g as i32 + b as i32; }
    }
};
```
