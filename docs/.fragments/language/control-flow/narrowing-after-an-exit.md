```tyrus
const describe = (value: string | i32): string => {
  if (typeof value === "i32") {
    return `number ${value}`;
  }

  return value.toUpperCase();
};

const greet = (name: string?): string => {
  if (!name) {
    return "Hello!";
  }

  return `Hello, ${name}!`;
};
```
