```tyrus
import { CryptoError, cipher, rand } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const main = (): void => {
    const aad: u8[] = utf8.encode("record:42");
    const key = rand.randomBytes(32) onfail {
        printError(key.code);
        return;
    };
    const encrypted = cipher.aes.encryptWithAad("sensitive data", key, aad) onfail {
        printError(encrypted.code);
        return;
    };
    match (cipher.aes.decryptTextWithAad(encrypted, key, aad)) {
        Ok(decrypted) => { print(decrypted); } // sensitive data
        Err(error) => { printError(error.code); }
    }
};
```
