```tyrus
function parsePort(text: string): Result<u16, string> {
    if (text === "") {
        return Err("no port given");
    }
    return Ok(8080);
}

function describe(text: string): void {
    const port = match parsePort(text) {
        Ok(value) => value,
        Err(error) => {
            print(error);
            return;
        }
    };
    const kind: string = match port {
        80 | 443 => "standard",
        other if (other > 1024) => `user port ${other}`,
        _ => "system port",
    };
    print(kind);
}

function main(): void {
    describe("8080"); // user port 8080
    describe(""); // no port given
}
```
