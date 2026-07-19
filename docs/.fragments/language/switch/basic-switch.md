```tyrus
const role: string = "admin";

switch (role) {
    case "admin": {
        console.log("full access");
        break;
    }
    case "operator": {
        console.log("limited access");
        break;
    }
    default: {
        console.log("read-only access");
    }
}
```
