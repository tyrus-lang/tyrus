```tyrus
import { cipher, encodeUtf8, rand } from "tyrus:crypto";

try {
    const key: u8[] = rand.randomBytes(32);
    const aad: u8[] = encodeUtf8("record:42");
    const encrypted: u8[] = cipher.aes.encryptWithAad("sensitive data", key, aad);
    const decrypted: string = cipher.aes.decryptTextWithAad(encrypted, key, aad);
    console.log(decrypted);
} catch (error: Error) {
    console.error(error.message);
}
```
