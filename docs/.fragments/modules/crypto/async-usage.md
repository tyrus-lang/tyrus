```tyrus
import { CryptoError, argon2, jwt, rand } from "tyrus:crypto";

interface SessionClaims {
    role: string;
}

// Password hashing
async function checkPassword(password: string): Promise<void> {
    const hash = await argon2.hash(password) onfail {
        printError(hash.code); // ERR_CRYPTO_ARGON2_*
        return;
    };
    const valid = await argon2.verify(hash, password) onfail {
        printError(valid.code); // ERR_CRYPTO_ARGON2_*
        return;
    };
    print(valid); // true
    match (argon2.needsRehash(hash)) {
        Ok(migrate) => { print(migrate); } // false
        Err(error) => { printError(error.code); } // ERR_CRYPTO_ARGON2_INVALID_HASH
    }
}

// JWT HMAC requires at least 32 bytes of secret material.
function readSession(): void {
    const key: string = "0123456789abcdef0123456789abcdef";
    const claims: SessionClaims = { role: "reader" };
    const token = jwt.sign(claims, key, { algorithm: "HS384", expiresIn: "1h", subject: "123" }) onfail {
        printError(token.code); // ERR_CRYPTO_*
        return;
    };
    match (jwt.verify<SessionClaims>(token, key, { algorithms: ["HS384"], subject: "123" })) {
        Ok(session) => { print(session.role); } // reader
        Err(error) => { printError(error.code); } // ERR_CRYPTO_*
    }
}

// Secure random
function randomKey(): void {
    match (rand.randomBytes(32)) {
        Ok(bytes) => { print(bytes.length); } // 32
        Err(error) => { printError(error.code); } // ERR_CRYPTO_*
    }
}

const main = async (): Promise<void> => {
    await checkPassword("my-password");
    readSession();
    randomKey();
};
```
