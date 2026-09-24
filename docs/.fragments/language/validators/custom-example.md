```typescript
validator function usernameWithoutSpaces(value: string): boolean {
    return !value.includes(" ");
}

interface UserInput {
    @usernameWithoutSpaces("Username cannot contain spaces")
    username: string;
}

const readUsername = (): string => "Ada Lovelace";

const main = (): void => {
    try {
        const username: string = readUsername();
        const user: UserInput = { username };
        print(user.username);
    } catch (error: ValidationError) {
        print(error.issues[0].validator);
        print(error.issues[0].message);
    }
};
```
