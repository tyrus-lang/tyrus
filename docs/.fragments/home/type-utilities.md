```tyrus
type Handler = (i32) => string;
type Result = ReturnType<Handler>;  // string
type Args = Parameters<Handler>;    // [i32]

type Level = "low" | "medium" | "high";
type Safe = Exclude<Level, "low">;  // "medium" | "high"

interface User { name: string; age: i32; email: string }
type Patch = Partial<User>;
type PublicUser = Omit<User, "email">;
```
