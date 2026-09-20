```tyrus
import { utf8 } from "tyrus:encoding";

const bytes: u8[] = utf8.encode("hello 🌍");
const malformed: u8[] = [255];

print(utf8.decode(bytes)); // hello 🌍
print(utf8.decodeLossy(malformed)); // �
```
