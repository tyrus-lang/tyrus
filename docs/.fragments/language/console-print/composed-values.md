```tyrus
interface Tag {
    name: string;
    note?: string;
}

const tag: Tag = { name: "quote \" here" };

print(tag); // { name: "quote \" here" }
print([tag.name], [1.0, 2.5]); // ["quote \" here"] [1.0, 2.5]
```
