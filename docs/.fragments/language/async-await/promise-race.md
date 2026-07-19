```tyrus
async function fastService(): Promise<string> {
    return "fast-result";
}

async function slowService(): Promise<string> {
    return "slow-result";
}

async function main(): Promise<void> {
    const winner: string = await Promise.race<string>([
        fastService(),
        slowService(),
    ]);
    console.log(winner); // "fast-result"
}
```
