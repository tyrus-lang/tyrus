```tyrus
const main = (): void => {
    const greet = (name: string, greeting: string = "Hello"): string => `${greeting}, ${name}!`;

    print(greet("Ada")); // Hello, Ada!
    print(greet("Ada", "Welcome")); // Welcome, Ada!
};
```
