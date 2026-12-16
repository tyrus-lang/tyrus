```tyrus
interface Named {
  name: string;
}

interface User {
  name: string;
  age: i32;
}

function nameOf<T extends Named>(value: T): string {
  return value.name;
}

const main = (): void => {
  const user: User = { name: "Ana", age: 30 };
  print(nameOf(user)); // Ana
};
```
