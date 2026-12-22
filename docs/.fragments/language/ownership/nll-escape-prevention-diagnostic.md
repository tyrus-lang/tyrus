```text
error[E0500]: cannot return reference to local variable `x`
at /src/main.tyr:3:13
    return &x;
            ^
help: a reference cannot outlive the value it points to; return the value itself instead
```
