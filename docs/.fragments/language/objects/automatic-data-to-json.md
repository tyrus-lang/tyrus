```tyrus
interface User { name: string; scores: i32[]; }

const user: User = { name: "Ada", scores: [10, 20] };
const json: string = user.toJson(); // "{\"name\": \"Ada\",\"scores\": [10,20]}"
const pretty: string = user.toJson({
    pretty: true,
}); // "{\n    \"name\": \"Ada\",\n    \"scores\": [\n        10,\n        20\n    ]\n}"
```
