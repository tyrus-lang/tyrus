```tyrus
const role: string = "admin";

switch (role) {
    case "admin": {
        print("first");
    }
    case "admin": { // [!code error]
        print("duplicate");
    }
}
```
