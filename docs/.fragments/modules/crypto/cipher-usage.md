```rsts
import { cipher } from "rsts:crypto";

const key = new u8[32];
const plaintext = "sensitive data";
const encrypted: u8[] = cipher.aes.encrypt(plaintext, key);
const decrypted: string = cipher.aes.decrypt(encrypted, key);
console.log(decrypted);
```
