```tyrus
interface ServerConfig {
    host: string;
    port: u16;
}

export function main(): void {
    const config: ServerConfig = { host: "127.0.0.1", port: 8080 };
    config.port = 9000; // [!code error]

    const numbers = [1, 2, 3];
    numbers[0] = 99; // [!code error]
}
```

