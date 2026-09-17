```tyrus
import { confirm, input } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const projectName: string = input({ message: "Project name?" });
const install: boolean = confirm({ message: "Install dependencies?", default: true });

console.error(styleText("green", "created"));
console.log(projectName);
console.log(install);
```
