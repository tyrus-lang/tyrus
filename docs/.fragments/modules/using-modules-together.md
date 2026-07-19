```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";
import { input, confirm } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const name: string = input({ message: "Project name?" });
const proceed: boolean = confirm({ message: `Create "${name}"?` });

if (proceed) {
    writeFileSync(`${name}/main.tyr`, `console.log("hello from ${name}");`, "utf8");
    console.log(styleText("green", `Created ${name}`)); // "\x1b[32mCreated project\x1b[0m"
}
```
