```tyrus
type Input = string | i32 | boolean;

const process = (input: Input): string => {
    match (input) {
        "" => {
            return "Empty string";
        }
        0 => {
            return "Zero";
        }
        true => {
            return "Boolean true";
        }
        (other) if (typeof other === "i32") => {
            return `Number: ${other}`;
        }
        (other) => {
            return `Something else: ${other}`;
        }
    }
};

print(process("")); // Empty string
print(process("hello")); // Something else: hello
print(process(0)); // Zero
print(process(42)); // Number: 42
print(process(true)); // Boolean true
print(process(false)); // Something else: false
```
