```tyr
const status: i32 = 404;

const message = (): string => {
    match (status) {
        400 | 404 => {
            return "client error";
        }
        500..=599 | 429 => {
            return "server error";
        }
        _ => {
            return "other";
        }
    }
};
```
