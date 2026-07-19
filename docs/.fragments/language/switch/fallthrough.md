```tyrus
switch (role) {
    case "admin": {
        console.log("privileged");
    }
    case "operator": {
        console.log("authenticated");
        break;
    }
    default: {
        console.log("anonymous");
    }
}
```
