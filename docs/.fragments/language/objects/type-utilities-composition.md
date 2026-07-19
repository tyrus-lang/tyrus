```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
    role: "admin" | "user" | "guest";
}

// Pick only the fields you need for an API response
type UserSummary = Pick<User, "id" | "name">;

// Make all fields optional for updates
type UserUpdate = Partial<User>;

// Extract only the string fields
type StringFields = Extract<User[keyof User], string>;

// Create a record of handlers for each role
type RoleHandlers = Record<User["role"], () => void>;
```
