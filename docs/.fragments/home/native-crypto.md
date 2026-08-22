```tyrus
import { digest, argon2, rand } from "tyrus:crypto";

const hash: u8[] = digest.sha256("secret");
const password: string = await argon2.hash("correct horse battery staple");
const token: string = rand.uuidv7();
```
