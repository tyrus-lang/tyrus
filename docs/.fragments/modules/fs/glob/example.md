```tyrus
import { glob } from "tyrus:fs";

const files = glob("*.txt"); // ["a.txt", "b.txt"]
const pyFiles = glob("./src/**/*.ts");
```
