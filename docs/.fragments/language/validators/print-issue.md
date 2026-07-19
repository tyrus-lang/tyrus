```tyrus
const printIssue = (issue: ValidationIssue): void => {
    console.log(issue.validator); // "email"
    console.log(issue.message); // "invalid e-mail"
};

const printValidation = (error: ValidationError): void => {
    for (const issue of error.issues) {
        printIssue(issue);
    }
};
```
