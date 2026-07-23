### Numeric validators

```tyrus
interface NumericFilters {
    @min(1)
    pageSize: i32;

    @max(100)
    limit: i32;

    @range(1, 50)
    offset: i32;

    @positive()
    amount: f64;

    @negative()
    debt: f64;

    @nonNegative()
    balance: f64;

    @nonPositive()
    withdrawal: f64;

    @multipleOf(5)
    quantity: i32;

    @powerOfTwo()
    bufferSize: i32;

    @integer()
    count: f64;

    @safeInteger()
    largeId: f64;

    @port()
    serverPort: i32;

    @statusCode()
    responseCode: i32;
}

const filter: NumericFilters = {
    pageSize: 0, // [!code error]
    limit: 200, // [!code error]
    offset: 60, // [!code error]
    amount: -5.0, // [!code error]
    debt: 10.0, // [!code error]
    balance: -1.0, // [!code error]
    withdrawal: 5.0, // [!code error]
    quantity: 7, // [!code error]
    bufferSize: 3, // [!code error]
    count: 3.14, // [!code error]
    largeId: 9007199254740993, // [!code error]
    serverPort: 80, // [!code error]
    responseCode: 99, // [!code error]
};
```

```text
error: value must be greater than or equal to 1
  --> src/main.tyr:30:5
   |
30 |     pageSize: 0,
   |     ^^^^^^^^ @min(1)
   |
   = note: validator-decorations-violation

error: value must be less than or equal to 100
  --> src/main.tyr:31:5
   |
31 |     limit: 200,
   |     ^^^^^ @max(100)
   |
   = note: validator-decorations-violation

error: value must be between 1 and 50
  --> src/main.tyr:32:5
   |
32 |     offset: 60,
   |     ^^^^^^ @range(1, 50)
   |
   = note: validator-decorations-violation

error: value must be positive
  --> src/main.tyr:33:5
   |
33 |     amount: -5.0,
   |     ^^^^^^ @positive()
   |
   = note: validator-decorations-violation

error: value must be negative
  --> src/main.tyr:34:5
   |
34 |     debt: 10.0,
   |     ^^^^ @negative()
   |
   = note: validator-decorations-violation

error: value must be non-negative
  --> src/main.tyr:35:5
   |
35 |     balance: -1.0,
   |     ^^^^^^^ @nonNegative()
   |
   = note: validator-decorations-violation

error: value must be non-positive
  --> src/main.tyr:36:5
   |
36 |     withdrawal: 5.0,
   |     ^^^^^^^^^^ @nonPositive()
   |
   = note: validator-decorations-violation

error: value must be a multiple of 5
  --> src/main.tyr:37:5
   |
37 |     quantity: 7,
   |     ^^^^^^^^ @multipleOf(5)
   |
   = note: validator-decorations-violation

error: value must be a power of two
  --> src/main.tyr:38:5
   |
38 |     bufferSize: 3,
   |     ^^^^^^^^^^ @powerOfTwo()
   |
   = note: validator-decorations-violation

error: value must be an integer
  --> src/main.tyr:39:5
   |
39 |     count: 3.14,
   |     ^^^^^ @integer()
   |
   = note: validator-decorations-violation

error: value must be a safe integer
  --> src/main.tyr:40:5
   |
40 |     largeId: 9007199254740993,
   |     ^^^^^^^ @safeInteger()
   |
   = note: validator-decorations-violation

error: value must be a registered port between 1024 and 49151
  --> src/main.tyr:41:5
   |
41 |     serverPort: 80,
   |     ^^^^^^^^^^ @port()
   |
   = note: validator-decorations-violation

error: value must be a valid HTTP status code between 100 and 599
  --> src/main.tyr:42:5
   |
42 |     responseCode: 99,
   |     ^^^^^^^^^^^^ @statusCode()
   |
   = note: validator-decorations-violation
```

### String validators

```tyrus
interface StringFilters {
    @minLength(3)
    username: string;

    @maxLength(50)
    displayName: string;

    @length(8)
    code: string;

    @notEmpty()
    firstName: string;

    @notBlank()
    bio: string;

    @isTrimmed()
    title: string;

    @isLowercase()
    slug: string;

    @isUppercase()
    countryCode: string;

    @startsWith("user_")
    userId: string;

    @endsWith(".md")
    fileName: string;

    @includes("@")
    handle: string;

    @regex(/^[a-z]+$/)
    alphaName: string;
}

const input: StringFilters = {
    username: "ab", // [!code error]
    displayName: "A".repeat(51), // [!code error]
    code: "1234567", // [!code error]
    firstName: "", // [!code error]
    bio: "   ", // [!code error]
    title: " spaces ", // [!code error]
    slug: "Invalid-Slug", // [!code error]
    countryCode: "br", // [!code error]
    userId: "abc_123", // [!code error]
    fileName: "readme.txt", // [!code error]
    handle: "no-at-sign", // [!code error]
    alphaName: "user123", // [!code error]
};
```

```text
error: value must contain at least 3 characters
  --> src/main.tyr:48:5
   |
48 |     username: "ab",
   |     ^^^^^^^^ @minLength(3)
   |
   = note: validator-decorations-violation

error: value must contain at most 50 characters
  --> src/main.tyr:49:5
   |
49 |     displayName: "A".repeat(51),
   |     ^^^^^^^^^^^ @maxLength(50)
   |
   = note: validator-decorations-violation

error: value must have exactly 8 characters
  --> src/main.tyr:50:5
   |
50 |     code: "1234567",
   |     ^^^^ @length(8)
   |
   = note: validator-decorations-violation

error: value must not be empty
  --> src/main.tyr:51:5
   |
51 |     firstName: "",
   |     ^^^^^^^^^ @notEmpty()
   |
   = note: validator-decorations-violation

error: value must not be blank
  --> src/main.tyr:52:5
   |
52 |     bio: "   ",
   |     ^^^ @notBlank()
   |
   = note: validator-decorations-violation

error: value must already be trimmed
  --> src/main.tyr:53:5
   |
53 |     title: " spaces ",
   |     ^^^^^ @isTrimmed()
   |
   = note: validator-decorations-violation

error: value must already be lowercase
  --> src/main.tyr:54:5
   |
54 |     slug: "Invalid-Slug",
   |     ^^^^ @isLowercase()
   |
   = note: validator-decorations-violation

error: value must already be uppercase
  --> src/main.tyr:55:5
   |
55 |     countryCode: "br",
   |     ^^^^^^^^^^^ @isUppercase()
   |
   = note: validator-decorations-violation

error: value must start with "user_"
  --> src/main.tyr:56:5
   |
56 |     userId: "abc_123",
   |     ^^^^^^ @startsWith("user_")
   |
   = note: validator-decorations-violation

error: value must end with ".md"
  --> src/main.tyr:57:5
   |
57 |     fileName: "readme.txt",
   |     ^^^^^^^^ @endsWith(".md")
   |
   = note: validator-decorations-violation

error: value must include "@"
  --> src/main.tyr:58:5
   |
58 |     handle: "no-at-sign",
   |     ^^^^^^ @includes("@")
   |
   = note: validator-decorations-violation

error: value must match /^[a-z]+$/
  --> src/main.tyr:59:5
   |
59 |     alphaName: "user123",
   |     ^^^^^^^^^ @regex(/^[a-z]+$/)
   |
   = note: validator-decorations-violation
```

### Format validators

```tyrus
interface FormatValidation {
    @email()
    contactEmail: string;

    @url()
    website: string;

    @uuid()
    sessionId: string;

    @ip()
    clientIp: string;

    @ipv4()
    localhost: string;

    @ipv6()
    ipv6Host: string;

    @e164()
    phoneNumber: string;

    @cep()
    postalCode: string;

    @cpf()
    taxId: string;

    @cnpj()
    companyTaxId: string;
}

const data: FormatValidation = {
    contactEmail: "not-an-email", // [!code error]
    website: "not-a-url", // [!code error]
    sessionId: "not-a-uuid", // [!code error]
    clientIp: "999.999.999.999", // [!code error]
    localhost: "999.999.999.999", // [!code error]
    ipv6Host: "not-ipv6", // [!code error]
    phoneNumber: "1234567890", // [!code error]
    postalCode: "12345", // [!code error]
    taxId: "12345678901", // [!code error]
    companyTaxId: "12345678901234", // [!code error]
};
```

```text
error: value must be a valid e-mail address
  --> src/main.tyr:42:5
   |
42 |     contactEmail: "not-an-email",
   |     ^^^^^^^^^^^^ @email()
   |
   = note: validator-decorations-violation

error: value must be a valid URL
  --> src/main.tyr:43:5
   |
43 |     website: "not-a-url",
   |     ^^^^^^^ @url()
   |
   = note: validator-decorations-violation

error: value must be a valid UUID
  --> src/main.tyr:44:5
   |
44 |     sessionId: "not-a-uuid",
   |     ^^^^^^^^^ @uuid()
   |
   = note: validator-decorations-violation

error: value must be a valid IP address
  --> src/main.tyr:45:5
   |
45 |     clientIp: "999.999.999.999",
   |     ^^^^^^^^ @ip()
   |
   = note: validator-decorations-violation

error: value must be a valid IPv4 address
  --> src/main.tyr:46:5
   |
46 |     localhost: "999.999.999.999",
   |     ^^^^^^^^^ @ipv4()
   |
   = note: validator-decorations-violation

error: value must be a valid IPv6 address
  --> src/main.tyr:47:5
   |
47 |     ipv6Host: "not-ipv6",
   |     ^^^^^^^^^ @ipv6()
   |
   = note: validator-decorations-violation

error: value must be a valid E.164 phone number
  --> src/main.tyr:48:5
   |
48 |     phoneNumber: "1234567890",
   |     ^^^^^^^^^^^ @e164()
   |
   = note: validator-decorations-violation

error: value must be a valid Brazilian postal code
  --> src/main.tyr:49:5
   |
49 |     postalCode: "12345",
   |     ^^^^^^^^^^^ @cep()
   |
   = note: validator-decorations-violation

error: value must be a valid Brazilian CPF
  --> src/main.tyr:50:5
   |
50 |     taxId: "12345678901",
   |     ^^^^^^ @cpf()
   |
   = note: validator-decorations-violation

error: value must be a valid Brazilian CNPJ
  --> src/main.tyr:51:5
   |
51 |     companyTaxId: "12345678901234",
   |     ^^^^^^^^^^^^ @cnpj()
   |
   = note: validator-decorations-violation
```

### Array validators

```tyrus
interface ArrayValidation {
    @minItems(1)
    tags: string[];

    @maxItems(10)
    selectedIds: i32[];

    @lengthItems(3)
    coordinates: f64[];

    @notEmptyItems()
    members: string[];

    @unique()
    permissions: string[];
}

const list: ArrayValidation = {
    tags: [], // [!code error]
    selectedIds: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], // [!code error]
    coordinates: [1.0, 2.0], // [!code error]
    members: [], // [!code error]
    permissions: ["read", "write", "read"], // [!code error]
};
```

```text
error: array must contain at least 1 items
  --> src/main.tyr:34:5
   |
34 |     tags: [],
   |     ^^^^ @minItems(1)
   |
   = note: validator-decorations-violation

error: array must contain at most 10 items
  --> src/main.tyr:35:5
   |
35 |     selectedIds: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
   |     ^^^^^^^^^^^ @maxItems(10)
   |
   = note: validator-decorations-violation

error: array must contain exactly 3 items
  --> src/main.tyr:36:5
   |
36 |     coordinates: [1.0, 2.0],
   |     ^^^^^^^^^^^ @lengthItems(3)
   |
   = note: validator-decorations-violation

error: array must not be empty
  --> src/main.tyr:37:5
   |
37 |     members: [],
   |     ^^^^^^^ @notEmptyItems()
   |
   = note: validator-decorations-violation

error: array items must be unique
  --> src/main.tyr:38:5
   |
38 |     permissions: ["read", "write", "read"],
   |     ^^^^^^^^^^^ @unique()
   |
   = note: validator-decorations-violation
```

### Equality and membership validators

```tyrus
interface EqualityValidation {
    @equal("active")
    status: string;

    @notEqual("deleted")
    accountType: string;

    @in(["red", "green", "blue"])
    color: string;

    @notIn(["admin", "superadmin"])
    role: string;
}

const form: EqualityValidation = {
    status: "inactive", // [!code error]
    accountType: "deleted", // [!code error]
    color: "yellow", // [!code error]
    role: "admin", // [!code error]
};
```

```text
error: value must be equal to "active"
  --> src/main.tyr:24:5
   |
24 |     status: "inactive",
   |     ^^^^^^ @equal("active")
   |
   = note: validator-decorations-violation

error: value must be different from "deleted"
  --> src/main.tyr:25:5
   |
25 |     accountType: "deleted",
   |     ^^^^^^^^^^^ @notEqual("deleted")
   |
   = note: validator-decorations-violation

error: value must be one of ["red", "green", "blue"]
  --> src/main.tyr:26:5
   |
26 |     color: "yellow",
   |     ^^^^^ @in(["red", "green", "blue"])
   |
   = note: validator-decorations-violation

error: value must not be one of ["admin", "superadmin"]
  --> src/main.tyr:27:5
   |
27 |     role: "admin",
   |     ^^^^ @notIn(["admin", "superadmin"])
   |
   = note: validator-decorations-violation
```

### Nullability and presence validators

```tyrus
interface NullabilityValidation {
    @notNull()
    requiredField: string?;

    @required()
    mandatoryParam: string;
}

const entry: NullabilityValidation = {
    requiredField: null, // [!code error]
};
```

```text
error: value must not be null
  --> src/main.tyr:10:5
   |
10 |     requiredField: null,
   |     ^^^^^^^^^^^^ @notNull()
   |
   = note: validator-decorations-violation

error: value is required
  --> src/main.tyr:10:5
   |
10 |     mandatoryParam: null,
   |     ^^^^^^^^^^^^^^ @required()
   |
   = note: validator-decorations-violation
```
