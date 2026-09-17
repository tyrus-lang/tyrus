```tyrus
const normalize = (value: string): string => value.trim().toLowerCase();
const slugify = (value: string): string => value.replace(" ", "-");

const slug = " TYRUS Docs "
    |> normalize(%)
    |> slugify(%);

console.log(slug);
```
