```rsts
import { argon2, jwt, rand } from "rsts:crypto";

// Password hashing
const hash: string = await argon2.hash("my-password");
const valid: boolean = await argon2.verify(hash, "my-password");

// JWT
const token: string = jwt.sign('{"sub":"123"}', "secret-key");
const claims: string = jwt.verify(token, "secret-key");

// Secure random
const id: string = rand.uuidv7();
const bytes: u8[] = rand.randomBytes(32);
```
