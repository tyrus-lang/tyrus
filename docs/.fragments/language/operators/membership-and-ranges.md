```tyrus
const permissions: string[] = ["admin", "editor", "dev"];
console.log("admin" in permissions); // true
console.log("guest" not in permissions); // true

const status: i32 = 204;
console.log(status in 200..299); // true
console.log(status not in 400..=599); // true

const httpOk = 200..299;
console.log(httpOk.contains(204)); // true
```
