### Numeric validators

#### `@min`

```tyrus
interface Example {
    @min(1)
    pageSize: i32;
}

const valid: Example = { pageSize: 5 };
const invalid: Example = { pageSize: 0 }; // [!code error]
```

```text
error: value must be greater than or equal to 1
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { pageSize: 0 }; // [!code error]
   |                            ^^^^^^^^ @min(1)
   |
   = note: validator-decorations-violation
```

#### `@max`

```tyrus
interface Example {
    @max(100)
    limit: i32;
}

const valid: Example = { limit: 50 };
const invalid: Example = { limit: 200 }; // [!code error]
```

```text
error: value must be less than or equal to 100
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { limit: 200 }; // [!code error]
   |                            ^^^^^ @max(100)
   |
   = note: validator-decorations-violation
```

#### `@range`

```tyrus
interface Example {
    @range(1, 50)
    offset: i32;
}

const valid: Example = { offset: 25 };
const invalid: Example = { offset: 60 }; // [!code error]
```

```text
error: value must be between 1 and 50
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { offset: 60 }; // [!code error]
   |                            ^^^^^^ @range(1, 50)
   |
   = note: validator-decorations-violation
```

#### `@positive`

```tyrus
interface Example {
    @positive()
    amount: f64;
}

const valid: Example = { amount: 5.0 };
const invalid: Example = { amount: -5.0 }; // [!code error]
```

```text
error: value must be positive
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { amount: -5.0 }; // [!code error]
   |                            ^^^^^^ @positive()
   |
   = note: validator-decorations-violation
```

#### `@negative`

```tyrus
interface Example {
    @negative()
    debt: f64;
}

const valid: Example = { debt: -10.0 };
const invalid: Example = { debt: 10.0 }; // [!code error]
```

```text
error: value must be negative
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { debt: 10.0 }; // [!code error]
   |                            ^^^^ @negative()
   |
   = note: validator-decorations-violation
```

#### `@nonNegative`

```tyrus
interface Example {
    @nonNegative()
    balance: f64;
}

const valid: Example = { balance: 0.0 };
const invalid: Example = { balance: -1.0 }; // [!code error]
```

```text
error: value must be non-negative
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { balance: -1.0 }; // [!code error]
   |                            ^^^^^^^ @nonNegative()
   |
   = note: validator-decorations-violation
```

#### `@nonPositive`

```tyrus
interface Example {
    @nonPositive()
    withdrawal: f64;
}

const valid: Example = { withdrawal: 0.0 };
const invalid: Example = { withdrawal: 5.0 }; // [!code error]
```

```text
error: value must be non-positive
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { withdrawal: 5.0 }; // [!code error]
   |                            ^^^^^^^^^^ @nonPositive()
   |
   = note: validator-decorations-violation
```

#### `@multipleOf`

```tyrus
interface Example {
    @multipleOf(5)
    quantity: i32;
}

const valid: Example = { quantity: 10 };
const invalid: Example = { quantity: 7 }; // [!code error]
```

```text
error: value must be a multiple of 5
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { quantity: 7 }; // [!code error]
   |                            ^^^^^^^^ @multipleOf(5)
   |
   = note: validator-decorations-violation
```

#### `@powerOfTwo`

```tyrus
interface Example {
    @powerOfTwo()
    bufferSize: i32;
}

const valid: Example = { bufferSize: 8 };
const invalid: Example = { bufferSize: 3 }; // [!code error]
```

```text
error: value must be a power of two
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { bufferSize: 3 }; // [!code error]
   |                            ^^^^^^^^^^ @powerOfTwo()
   |
   = note: validator-decorations-violation
```

#### `@integer`

```tyrus
interface Example {
    @integer()
    count: f64;
}

const valid: Example = { count: 42.0 };
const invalid: Example = { count: 3.14 }; // [!code error]
```

```text
error: value must be an integer
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { count: 3.14 }; // [!code error]
   |                            ^^^^^ @integer()
   |
   = note: validator-decorations-violation
```

#### `@safeInteger`

```tyrus
interface Example {
    @safeInteger()
    largeId: f64;
}

const valid: Example = { largeId: 9007199254740992 };
const invalid: Example = { largeId: 9007199254740993 }; // [!code error]
```

```text
error: value must be a safe integer
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { largeId: 9007199254740993 }; // [!code error]
   |                            ^^^^^^^ @safeInteger()
   |
   = note: validator-decorations-violation
```

#### `@port`

```tyrus
interface Example {
    @port()
    serverPort: i32;
}

const valid: Example = { serverPort: 8080 };
const invalid: Example = { serverPort: 80 }; // [!code error]
```

```text
error: value must be a registered port between 1024 and 49151
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { serverPort: 80 }; // [!code error]
   |                            ^^^^^^^^^^ @port()
   |
   = note: validator-decorations-violation
```

#### `@statusCode`

```tyrus
interface Example {
    @statusCode()
    responseCode: i32;
}

const valid: Example = { responseCode: 200 };
const invalid: Example = { responseCode: 99 }; // [!code error]
```

```text
error: value must be a valid HTTP status code between 100 and 599
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { responseCode: 99 }; // [!code error]
   |                            ^^^^^^^^^^^^ @statusCode()
   |
   = note: validator-decorations-violation
```

### String validators

#### `@minLength`

```tyrus
interface Example {
    @minLength(3)
    username: string;
}

const valid: Example = { username: "abc" };
const invalid: Example = { username: "ab" }; // [!code error]
```

```text
error: value must contain at least 3 characters
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { username: "ab" }; // [!code error]
   |                            ^^^^^^^^ @minLength(3)
   |
   = note: validator-decorations-violation
```

#### `@maxLength`

```tyrus
interface Example {
    @maxLength(50)
    displayName: string;
}

const valid: Example = { displayName: "A".repeat(10) };
const invalid: Example = { displayName: "A".repeat(51) }; // [!code error]
```

```text
error: value must contain at most 50 characters
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { displayName: "A".repeat(51) }; // [!code error]
   |                            ^^^^^^^^^^^ @maxLength(50)
   |
   = note: validator-decorations-violation
```

#### `@length`

```tyrus
interface Example {
    @length(8)
    code: string;
}

const valid: Example = { code: "12345678" };
const invalid: Example = { code: "1234567" }; // [!code error]
```

```text
error: value must have exactly 8 characters
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { code: "1234567" }; // [!code error]
   |                            ^^^^ @length(8)
   |
   = note: validator-decorations-violation
```

#### `@notEmpty`

```tyrus
interface Example {
    @notEmpty()
    firstName: string;
}

const valid: Example = { firstName: "John" };
const invalid: Example = { firstName: "" }; // [!code error]
```

```text
error: value must not be empty
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { firstName: "" }; // [!code error]
   |                            ^^^^^^^^^ @notEmpty()
   |
   = note: validator-decorations-violation
```

#### `@notBlank`

```tyrus
interface Example {
    @notBlank()
    bio: string;
}

const valid: Example = { bio: "Hello" };
const invalid: Example = { bio: "   " }; // [!code error]
```

```text
error: value must not be blank
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { bio: "   " }; // [!code error]
   |                            ^^^ @notBlank()
   |
   = note: validator-decorations-violation
```

#### `@isTrimmed`

```tyrus
interface Example {
    @isTrimmed()
    title: string;
}

const valid: Example = { title: "no spaces" };
const invalid: Example = { title: " spaces " }; // [!code error]
```

```text
error: value must already be trimmed
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { title: " spaces " }; // [!code error]
   |                            ^^^^^ @isTrimmed()
   |
   = note: validator-decorations-violation
```

#### `@isLowercase`

```tyrus
interface Example {
    @isLowercase()
    slug: string;
}

const valid: Example = { slug: "valid-slug" };
const invalid: Example = { slug: "Invalid-Slug" }; // [!code error]
```

```text
error: value must already be lowercase
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { slug: "Invalid-Slug" }; // [!code error]
   |                            ^^^^ @isLowercase()
   |
   = note: validator-decorations-violation
```

#### `@isUppercase`

```tyrus
interface Example {
    @isUppercase()
    countryCode: string;
}

const valid: Example = { countryCode: "BR" };
const invalid: Example = { countryCode: "br" }; // [!code error]
```

```text
error: value must already be uppercase
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { countryCode: "br" }; // [!code error]
   |                            ^^^^^^^^^^^ @isUppercase()
   |
   = note: validator-decorations-violation
```

#### `@startsWith`

```tyrus
interface Example {
    @startsWith("user_")
    userId: string;
}

const valid: Example = { userId: "user_abc" };
const invalid: Example = { userId: "abc_123" }; // [!code error]
```

```text
error: value must start with "user_"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { userId: "abc_123" }; // [!code error]
   |                            ^^^^^^ @startsWith("user_")
   |
   = note: validator-decorations-violation
```

#### `@endsWith`

```tyrus
interface Example {
    @endsWith(".md")
    fileName: string;
}

const valid: Example = { fileName: "readme.md" };
const invalid: Example = { fileName: "readme.txt" }; // [!code error]
```

```text
error: value must end with ".md"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { fileName: "readme.txt" }; // [!code error]
   |                            ^^^^^^^^ @endsWith(".md")
   |
   = note: validator-decorations-violation
```

#### `@includes`

```tyrus
interface Example {
    @includes("@")
    handle: string;
}

const valid: Example = { handle: "user@domain" };
const invalid: Example = { handle: "no-at-sign" }; // [!code error]
```

```text
error: value must include "@"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { handle: "no-at-sign" }; // [!code error]
   |                            ^^^^^^ @includes("@")
   |
   = note: validator-decorations-violation
```

#### `@regex`

```tyrus
interface Example {
    @regex(/^[a-z]+$/)
    alphaName: string;
}

const valid: Example = { alphaName: "hello" };
const invalid: Example = { alphaName: "user123" }; // [!code error]
```

```text
error: value must match /^[a-z]+$/
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { alphaName: "user123" }; // [!code error]
   |                            ^^^^^^^^^ @regex(/^[a-z]+$/)
   |
   = note: validator-decorations-violation
```

### Format validators

#### `@email`

```tyrus
interface Example {
    @email()
    contactEmail: string;
}

const valid: Example = { contactEmail: "user@example.com" };
const invalid: Example = { contactEmail: "not-an-email" }; // [!code error]
```

```text
error: value must be a valid e-mail address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { contactEmail: "not-an-email" }; // [!code error]
   |                            ^^^^^^^^^^^^ @email()
   |
   = note: validator-decorations-violation
```

#### `@url`

```tyrus
interface Example {
    @url()
    website: string;
}

const valid: Example = { website: "https://example.com" };
const invalid: Example = { website: "not-a-url" }; // [!code error]
```

```text
error: value must be a valid URL
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { website: "not-a-url" }; // [!code error]
   |                            ^^^^^^^ @url()
   |
   = note: validator-decorations-violation
```

#### `@uuid`

```tyrus
interface Example {
    @uuid()
    sessionId: string;
}

const valid: Example = { sessionId: "550e8400-e29b-41d4-a716-446655440000" };
const invalid: Example = { sessionId: "not-a-uuid" }; // [!code error]
```

```text
error: value must be a valid UUID
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { sessionId: "not-a-uuid" }; // [!code error]
   |                            ^^^^^^^^^ @uuid()
   |
   = note: validator-decorations-violation
```

#### `@ip`

```tyrus
interface Example {
    @ip()
    clientIp: string;
}

const valid: Example = { clientIp: "192.168.1.1" };
const invalid: Example = { clientIp: "999.999.999.999" }; // [!code error]
```

```text
error: value must be a valid IP address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { clientIp: "999.999.999.999" }; // [!code error]
   |                            ^^^^^^^^ @ip()
   |
   = note: validator-decorations-violation
```

#### `@ipv4`

```tyrus
interface Example {
    @ipv4()
    localhost: string;
}

const valid: Example = { localhost: "127.0.0.1" };
const invalid: Example = { localhost: "999.999.999.999" }; // [!code error]
```

```text
error: value must be a valid IPv4 address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { localhost: "999.999.999.999" }; // [!code error]
   |                            ^^^^^^^^^ @ipv4()
   |
   = note: validator-decorations-violation
```

#### `@ipv6`

```tyrus
interface Example {
    @ipv6()
    ipv6Host: string;
}

const valid: Example = { ipv6Host: "::1" };
const invalid: Example = { ipv6Host: "not-ipv6" }; // [!code error]
```

```text
error: value must be a valid IPv6 address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { ipv6Host: "not-ipv6" }; // [!code error]
   |                            ^^^^^^^^^ @ipv6()
   |
   = note: validator-decorations-violation
```

#### `@e164`

```tyrus
interface Example {
    @e164()
    phoneNumber: string;
}

const valid: Example = { phoneNumber: "+5511999999999" };
const invalid: Example = { phoneNumber: "1234567890" }; // [!code error]
```

```text
error: value must be a valid E.164 phone number
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { phoneNumber: "1234567890" }; // [!code error]
   |                            ^^^^^^^^^^^ @e164()
   |
   = note: validator-decorations-violation
```

#### `@cep`

```tyrus
interface Example {
    @cep()
    postalCode: string;
}

const valid: Example = { postalCode: "01310-100" };
const invalid: Example = { postalCode: "12345" }; // [!code error]
```

```text
error: value must be a valid Brazilian postal code
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { postalCode: "12345" }; // [!code error]
   |                            ^^^^^^^^^^^ @cep()
   |
   = note: validator-decorations-violation
```

#### `@cpf`

```tyrus
interface Example {
    @cpf()
    taxId: string;
}

const valid: Example = { taxId: "529.982.247-25" };
const invalid: Example = { taxId: "12345678901" }; // [!code error]
```

```text
error: value must be a valid Brazilian CPF
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { taxId: "12345678901" }; // [!code error]
   |                            ^^^^^^ @cpf()
   |
   = note: validator-decorations-violation
```

#### `@cnpj`

```tyrus
interface Example {
    @cnpj()
    companyTaxId: string;
}

const valid: Example = { companyTaxId: "11.444.777/0001-61" };
const invalid: Example = { companyTaxId: "12345678901234" }; // [!code error]
```

```text
error: value must be a valid Brazilian CNPJ
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { companyTaxId: "12345678901234" }; // [!code error]
   |                            ^^^^^^^^^^^^ @cnpj()
   |
   = note: validator-decorations-violation
```

### Array validators

#### `@minItems`

```tyrus
interface Example {
    @minItems(1)
    tags: string[];
}

const valid: Example = { tags: ["hello"] };
const invalid: Example = { tags: [] }; // [!code error]
```

```text
error: array must contain at least 1 items
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { tags: [] }; // [!code error]
   |                            ^^^^ @minItems(1)
   |
   = note: validator-decorations-violation
```

#### `@maxItems`

```tyrus
interface Example {
    @maxItems(10)
    selectedIds: i32[];
}

const valid: Example = { selectedIds: [1, 2, 3] };
const invalid: Example = { selectedIds: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] }; // [!code error]
```

```text
error: array must contain at most 10 items
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { selectedIds: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] }; // [!code error]
   |                            ^^^^^^^^^^^ @maxItems(10)
   |
   = note: validator-decorations-violation
```

#### `@lengthItems`

```tyrus
interface Example {
    @lengthItems(3)
    coordinates: f64[];
}

const valid: Example = { coordinates: [1.0, 2.0, 3.0] };
const invalid: Example = { coordinates: [1.0, 2.0] }; // [!code error]
```

```text
error: array must contain exactly 3 items
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { coordinates: [1.0, 2.0] }; // [!code error]
   |                            ^^^^^^^^^^^ @lengthItems(3)
   |
   = note: validator-decorations-violation
```

#### `@notEmptyItems`

```tyrus
interface Example {
    @notEmptyItems()
    members: string[];
}

const valid: Example = { members: ["user1"] };
const invalid: Example = { members: [] }; // [!code error]
```

```text
error: array must not be empty
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { members: [] }; // [!code error]
   |                            ^^^^^^^ @notEmptyItems()
   |
   = note: validator-decorations-violation
```

#### `@unique`

```tyrus
interface Example {
    @unique()
    permissions: string[];
}

const valid: Example = { permissions: ["read", "write"] };
const invalid: Example = { permissions: ["read", "write", "read"] }; // [!code error]
```

```text
error: array items must be unique
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { permissions: ["read", "write", "read"] }; // [!code error]
   |                            ^^^^^^^^^^^ @unique()
   |
   = note: validator-decorations-violation
```

### Equality and membership validators

#### `@equal`

```tyrus
interface Example {
    @equal("active")
    status: string;
}

const valid: Example = { status: "active" };
const invalid: Example = { status: "inactive" }; // [!code error]
```

```text
error: value must be equal to "active"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { status: "inactive" }; // [!code error]
   |                            ^^^^^^ @equal("active")
   |
   = note: validator-decorations-violation
```

#### `@notEqual`

```tyrus
interface Example {
    @notEqual("deleted")
    accountType: string;
}

const valid: Example = { accountType: "active" };
const invalid: Example = { accountType: "deleted" }; // [!code error]
```

```text
error: value must be different from "deleted"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { accountType: "deleted" }; // [!code error]
   |                            ^^^^^^^^^^^ @notEqual("deleted")
   |
   = note: validator-decorations-violation
```

#### `@in`

```tyrus
interface Example {
    @in(["red", "green", "blue"])
    color: string;
}

const valid: Example = { color: "blue" };
const invalid: Example = { color: "yellow" }; // [!code error]
```

```text
error: value must be one of ["red", "green", "blue"]
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { color: "yellow" }; // [!code error]
   |                            ^^^^^ @in(["red", "green", "blue"])
   |
   = note: validator-decorations-violation
```

#### `@notIn`

```tyrus
interface Example {
    @notIn(["admin", "superadmin"])
    role: string;
}

const valid: Example = { role: "user" };
const invalid: Example = { role: "admin" }; // [!code error]
```

```text
error: value must not be one of ["admin", "superadmin"]
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { role: "admin" }; // [!code error]
   |                            ^^^^ @notIn(["admin", "superadmin"])
   |
   = note: validator-decorations-violation
```

### Nullability and presence validators

#### `@notNull`

```tyrus
interface Example {
    @notNull()
    requiredField: string?;
}

const valid: Example = { requiredField: "hello" };
const invalid: Example = { requiredField: null }; // [!code error]
```

```text
error: value must not be null
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { requiredField: null }; // [!code error]
   |                            ^^^^^^^^^^^^ @notNull()
   |
   = note: validator-decorations-violation
```

#### `@required`

```tyrus
interface Example {
    @required()
    mandatoryParam: string;
}

const valid: Example = { mandatoryParam: "present" };
const invalid: Example = { /* missing mandatoryParam */ }; // [!code error]
```

```text
error: value is required
  --> src/main.tyr:11:12
   |
11 | const invalid: Example = { /* missing mandatoryParam */ }; // [!code error]
   |                            ^^^^^^^^^^^^^^^^^^^^^^^^^^^ @required()
   |
   = note: validator-decorations-violation
```

#### `@optional`

```tyrus
interface Example {
    @optional()
    nickName: string?;
}

const validWithValue: Example = { nickName: "Johnny" };
const validAbsent: Example = {};
```
