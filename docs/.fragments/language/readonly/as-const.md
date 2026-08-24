```tyrus
export function main(): void {
    const ports = [3000, 3001] as const;
    console.log(ports[0]);
    console.log(ports.length);
}
```
