```tyrus
interface SignupInput {
    @minLength(3)
    username: string;

    @email()
    email: string;
}

const readUsername = (): string => "a";
const readEmail = (): string => "invalid";

const buildSignup = (): SignupInput throws ValidationError => {
    return {
        username: readUsername(),
        email: readEmail(),
    };
};

const main = (): void => {
    try {
        const input: SignupInput = buildSignup();
        console.log(input.username); // "a"
    } catch (error: ValidationError) {
        match (error.issues.length === (1 as usize)) {
            when (true) => {
                const issue = error.issues[0];
                console.log(issue.target); // "username"
                console.log(issue.message); // "must be at least 3 characters"
            }
            _ => {
                for (const issue of error.issues) {
                    console.log(issue.target); // field name
                    console.log(issue.message); // validation message
                }
            }
        }
    }
};
```
