```text
error[E3005]: unused `Promise<T>` may let asynchronous work outlive the program boundary
at /src/main.tyr:6:5
    fetchData();
    ^^^^^^^^^^^
help: await the promise, return it from the async function, or store it for an explicit later await
```
