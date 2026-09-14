```tyrus
import { FsError, readFileSync } from "tyrus:fs";

interface ConfigError extends Error {
    path: string;
}

function loadConfig(path: string): string throws ConfigError {
    const failure: ConfigError = { message: "config is missing", code: "ERR_CONFIG", path: path };
    throw failure;
}

const main = (): void => {
    try {
        const text: string = readFileSync("settings.json");
        console.log(text);
        console.log(loadConfig("app.json"));
    } catch (error) {
        if (error is ConfigError) {
            console.error(`${error.code}: ${error.path}`);
        } else if (error is FsError) {
            console.error(`${error.code}: ${error.message}`);
        } else {
            console.error(error.message);
        }
    }
};
```
