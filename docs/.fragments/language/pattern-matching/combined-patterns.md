```tyrus
type Input =
    | string
    | number
    | boolean;

const process = (input: Input): string => {
    match (input) {
        (s: string) if (s.length === 0) => {
            return "Empty string";
        }
        (s: string) => {
            return `String: ${s}`;
        }
        (n: number) if (n < 0) => {
            return "Negative number";
        }
        (n: number) if (n === 0) => {
            return "Zero";
        }
        (n: number) => {
            return `Positive number: ${n}`;
        }
        (true) => {
            return "Boolean true";
        }
        (false) => {
            return "Boolean false";
        }
    }
};

console.log(process("hello")); // "String: hello"
console.log(process("")); // "Empty string"
console.log(process(-5)); // "Negative number"
console.log(process(0)); // "Zero"
console.log(process(42)); // "Positive number: 42"
console.log(process(true)); // "Boolean true"
```
