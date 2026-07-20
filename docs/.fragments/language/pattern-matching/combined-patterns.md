```tyrus
type Input =
    | string
    | number
    | boolean;

const process = (input: Input): string => {
    match (input) {
        when (s: string) if (s.length === 0) => {
            return "Empty string";
        }
        when (s: string) => {
            return `String: ${s}`;
        }
        when (n: number) if (n < 0) => {
            return "Negative number";
        }
        when (n: number) if (n === 0) => {
            return "Zero";
        }
        when (n: number) => {
            return `Positive number: ${n}`;
        }
        when (true) => {
            return "Boolean true";
        }
        when (false) => {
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
