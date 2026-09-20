```tyrus
import { FsError, readFileSync } from "tyrus:fs";

interface ConfigError extends Error {
    path: string;
}

function loadConfig(path: string): string throws ConfigError {
    const failure: ConfigError = { message: "config is missing", code: "ERR_CONFIG", path: path };
    throw failure;
}

function readSettings(): string throws Error {
    try {
        const text: string = readFileSync("settings.json");
        return text + loadConfig("app.json");
    } catch (error) {
        if (error is ConfigError) {
            console.error(`${error.code}: ${error.path}`);
            return "";
        }
        // What this handler does not recognize goes on, subtype and all.
        throw error;
    }
}

const main = (): void => {
    try {
        console.log(readSettings());
    } catch (error) {
        if (error is FsError) {
            console.error(`${error.code}: ${error.message}`);
        } else {
            console.error(error.message);
        }
    }
};
```
