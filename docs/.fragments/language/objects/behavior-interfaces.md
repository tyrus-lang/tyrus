```tyrus
interface UserMethods at User {
    isAdult(user: User): boolean {
        return user.age >= 18;
    }
}

const user: User = { id: 1, name: "Ada", active: true };
const adult: boolean = user.isAdult();
```

```tyrus
// model.tyr
import { User } from "./types";
export const ageText = (user: User): string => user.age.toString();
export interface UserMethods at User { ageText; }

// main.tyr
import { User, UserMethods } from "./model";
const user: User = { id: 1, name: "Ada", active: true };
const text: string = user.ageText();
```
