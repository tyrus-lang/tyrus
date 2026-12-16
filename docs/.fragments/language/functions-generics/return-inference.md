```tyrus
const twice = (text: string) => text + text;

const main = (): void => {
    const half = (value: f64) => value / 2.0;
    print(twice("ab")); // abab
    print(half(3.0)); // 1.5
};
```
