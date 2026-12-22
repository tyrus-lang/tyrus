```tyrus
import { fetch, FetchOptions, HttpClientResponse, HttpError } from "tyrus:http";

const load = async (url: string): Promise<Result<string, HttpError>> => {
    const response = (await fetch(url, { timeout: "5s" }))?;
    return Ok(response.text());
};

const main = async (): Promise<void> => {
    match (await load("https://api.example.invalid/users")) {
        Ok(text) => { print(text); }
        Err(error) => { printError(`${error.code}: ${error.message}`); }
    }
};
```
