```tyrus
async function fetchConfig(): Promise<string> {
    return "config-data";
}

async function main(): Promise<void> {
    console.log("loading config...");
    const config: string = await fetchConfig();
    console.log(config); // "config-data"

    console.log("loading user...");
    const user: string = await fetchUser();
    console.log(user); // "Ada"
}
```
