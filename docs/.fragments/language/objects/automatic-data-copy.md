```tyrus
interface User { name: string; }

const user: User = { name: "Ada" };
const copied: User = user.copy();
console.log(copied); // { name: "Ada" }
```
