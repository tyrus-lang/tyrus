```tyrus
async function validate(value: i32): Promise<i32> {
    if (value < 0) {
        throw { message: "value must be non-negative", code: "ERR_VALUE_MUST_BE_NON_NEGATIVE" };
    }
    return value;
}

async function main(): Promise<void> {
    try {
        const result: i32 = await validate(-1);
    } catch (error: Error) {
        console.error(error.message); // "value must be non-negative"
    }
}
```
