```tyrus
interface ServerConfig {
    host: string;
    port: u16;
}

export function main(): void {
    const config: ServerConfig = { host: "127.0.0.1", port: 8080 };
    const numbers = [1, 2, 3];
    print(config.host); // 127.0.0.1
    print(numbers[0]); // 1
}
```

