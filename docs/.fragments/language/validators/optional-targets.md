```tyrus
interface Contact {
    @email()
    email?: string;
}

const acceptAge = (@min(18) age?: i32): void => {
    console.log(age ?? -1); // -1
};

const main = (): void => {
    const empty: Contact = {};
    console.log(empty.email ?? "no e-mail"); // "no e-mail"
    try {
        acceptAge();
    } catch (error: ValidationError) {
        console.log(error.issues[0].validator); // "min"
    }
};
```
