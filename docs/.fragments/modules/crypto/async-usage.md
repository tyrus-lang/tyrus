```rsts
import { argon2, jwt, rand } from "rsts:crypto";

// Password hashing
const hash: string = await argon2.hash("my-password");
const valid: boolean = await argon2.verify(hash, "my-password");
const migrate: boolean = argon2.needsRehash(hash);

// JWT HS256 requires at least 32 bytes of secret material.
const key = "0123456789abcdef0123456789abcdef";
const token: string = jwt.sign('{"sub":"123"}', key);
const claims: string = jwt.verify(token, key);

// Secure random
const id: string = rand.uuidv7();
const bytes: u8[] = rand.randomBytes(32);
```
