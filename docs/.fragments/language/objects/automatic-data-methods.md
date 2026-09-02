### `copy()`

```tyrus
interface User { name: string; }

const user: User = { name: "Ada" };
const copied: User = user.copy();
console.log(copied); // { name: "Ada" }
```

### `equals()`

```tyrus
interface User { name: string; }

const first: User = { name: "Ada" };
const second: User = { name: "Ada" };
const same: boolean = first.equals(second); // true
```

### `toString()`

```tyrus
interface User { name: string; nickname?: string; }

const user: User = { name: "Ada" };
const text: string = user.toString(); // "{ name: \"Ada\", nickname: None }"
```
