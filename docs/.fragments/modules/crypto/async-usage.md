```tyrus
import { argon2, jwt, rand } from "tyrus:crypto";

interface SessionClaims {
    role: string;
}

// Password hashing
const hash: string = await argon2.hash("my-password");
const valid: boolean = await argon2.verify(hash, "my-password");
try {
    const migrate: boolean = argon2.needsRehash(hash);
    console.log(migrate);
} catch (error: Error) {
    console.error(error.message);
}

// JWT HMAC requires at least 32 bytes of secret material.
try {
    const key: string = "0123456789abcdef0123456789abcdef";
    const inputClaims: SessionClaims = { role: "reader" };
    const token: string = jwt.sign(inputClaims, key, { algorithm: "HS384", expiresIn: "1h", subject: "123" });
    const claims: SessionClaims = jwt.verify<SessionClaims>(token, key, { algorithms: ["HS384"], subject: "123" });
    console.log(claims.role);
} catch (error: Error) {
    console.error(error.message);
}

// Secure random
const id: string = rand.uuidv7();
try {
    const bytes: u8[] = rand.randomBytes(32);
    console.log(bytes.length);
} catch (error: Error) {
    console.error(error.message);
}
```
