```tyrus
export function main(): void {
    const port = 8080;
    if (true) {
        const fallbackPort = 3000;
        print(fallbackPort); // 3000
    }
    print(port); // 8080
}
```

