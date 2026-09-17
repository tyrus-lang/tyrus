```tyrus
import { jwt } from "tyrus:crypto";

interface SessionClaims {
    role: string;
}

const key: string = "0123456789abcdef0123456789abcdef";
const claims: SessionClaims = { role: "reader" };
const token: string = jwt.sign(claims, key, { algorithm: "HS384", expiresIn: "1h" });
const verified: SessionClaims = jwt.verify<SessionClaims>(token, key, { algorithms: ["HS384"] });
```
