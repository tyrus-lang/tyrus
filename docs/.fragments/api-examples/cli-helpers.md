```tyrus
import { confirm, input } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const projectName: string = input({ message: "Project name?" });
const install: boolean = confirm({ message: "Install dependencies?", default: true });

printError(styleText("green", "created"));
print(projectName);
print(install);
```
