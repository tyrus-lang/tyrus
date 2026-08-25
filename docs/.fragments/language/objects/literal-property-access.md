```tyrus
interface Person {
    name: string;
    age: i32;
}

let person: Person = { name: "Ada", age: 36 };

console.log(person.name);
console.log(person["name"]);

person["age"] = 42;
```
