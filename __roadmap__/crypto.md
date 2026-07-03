IMPLEMENTATION PLAN: RSTS:CRYPTO MODULEThis document establishes the architecture, engine mapping, and public API surface for the native rsts:crypto module. The core philosophy is to provide high-performance, memory-safe cryptographic operations powered entirely by native Rust crates, removing common runtime bottlenecks and eliminating Node-Gyp compilation issues.1. UNDER-THE-HOOD ARCHITECTURE & RUST CRATES MAPPINGThe JavaScript/TypeScript API exposed by rsts:crypto maps directly to pure, audited Rust implementations:Submodule / FeatureTarget Rust CratePurposeargon2argon2Password hashing using the Argon2id profile with pepper support.jwtjsonwebtokenSymmetrical and asymmetrical token signing and verification.digestsha2 & md5Cryptographic hashing for integrity and fast checksums.cipheraes-gcm (or chacha20poly1305)Authenticated symmetric encryption for database records.randrand, uuid, ulidCSPRNG byte generation and time-ordered universal identifiers.hmachmac + sha2Keyed-hash message authentication for webhook signature validation.timingSafeEqualsubtleConstant-time comparison preventing remote side-channel attacks.2. API SPECIFICATION & EXPORT HIERARCHYThe module exposes utilities through a clean architectural boundary: direct functions for immediate primitives reside at the root level, while specific domains are isolated into dedicated namespaces.Module TopologyPlaintextrsts:crypto
├── timingSafeEqual (Root Export)
├── hmac (Root Export)
├── argon2
├── jwt
├── digest
├── cipher
└── rand
3. COMPONENT SYNTAX & CODE EXAMPLESRoot ExportsConstant-Time Equality (timingSafeEqual)Guarantees constant-time comparison across any two buffers to prevent timing-attack vector vulnerabilities.TypeScriptimport { timingSafeEqual } from "rsts:crypto";

const apiKeyReceived = Buffer.from(req.headers["x-api-key"]);
const apiKeyExpected = Buffer.from(process.env.API_KEY!);

// Prevent side-channel analysis during credential validation
const isValid = timingSafeEqual(apiKeyReceived, apiKeyExpected);

if (!isValid) {
    throw new Error("Unauthorized access request.");
}
Keyed-Hash Message Authentication (hmac)Essential for verifying incoming payloads originating from third-party webhook providers (e.g., Stripe, GitHub).TypeScriptimport { hmac } from "rsts:crypto";

const rawPayload = '{"event": "payment.success", "amount": 5000}';
const webhookSecret = process.env.STRIPE_WEBHOOK_SECRET!;

// Compute HMAC SHA256 signature
const computedSignature = hmac.sha256(rawPayload, webhookSecret);
SubmodulesPassword Hashing (argon2)Matches the standard configuration layout of the npm argon2 ecosystem while supporting a global application pepper via the secret option field.TypeScriptimport { argon2 } from "rsts:crypto";

const plainPassword = "user_secret_password";
const appPepper = Buffer.from(process.env.APP_GLOBAL_PEPPER!);

// 1. Standard Hashing (Defaults to Argon2id profile)
const passwordHash = await argon2.hash(plainPassword);

// 2. Advanced Custom Configuration with Pepper Injection
const fortifiedHash = await argon2.hash(plainPassword, {
    type: argon2.argon2id,
    secret: appPepper,
    memoryCost: 65536,  // 64 MB
    timeCost: 3,        // 3 iterations
    parallelism: 4      // 4 concurrent OS threads
});

// 3. Hash Verification Verification
const isMatch = await argon2.verify(fortifiedHash, plainPassword, {
    secret: appPepper
});
JSON Web Tokens (jwt)Ultra-fast token authentication running on the V8-to-Rust binding layer without intermediate JS allocations.TypeScriptimport { jwt } from "rsts:crypto";

const userSession = { userId: "usr_9982", role: "administrator" };
const secretKey = process.env.JWT_SIGNING_KEY!;

// Generate standard signed Bearer Token
const token = jwt.sign(userSession, secretKey, { expiresIn: "2h" });

// Decode and validate token integrity
const tokenPayload = jwt.verify(token, secretKey);
Data Digests (digest)Optimized processing loops for generating high-throughput message digests.TypeScriptimport { digest } from "rsts:crypto";

// Generate MD5 hash for Gravatar identification fallbacks
const emailHash = digest.md5("user.email@domain.com");

// Generate SHA256 hashes for binary file uploads or asset caching
const fileChecksum = digest.sha256(uploadedFileBuffer);
Symmetric Cryptography (cipher)Secure symmetric encryption using authenticated encryption with associated data (AEED) profiles for storing database values.TypeScriptimport { cipher } from "rsts:crypto";

const databaseSecretKey = process.env.DB_ENCRYPTION_KEY!; // Must be a secure 32-byte key
const sensitivePII = "user_government_id_string";

// Encrypt data before persistence layer write
const encryptedRecord = cipher.aes.encrypt(sensitivePII, databaseSecretKey);

// Decrypt data after persistence layer read
const decryptedRecord = cipher.aes.decrypt(encryptedRecord, databaseSecretKey);
Secure Generation (rand)Generates cryptographically strong pseudo-random data streams and structured primary keys.TypeScriptimport { rand } from "rsts:crypto";

// Generate unique time-ordered, database-index friendly identifiers
const primaryKeyId = rand.uuidv7(); 

// Generate standard secure opaque tokens (e.g., password resets)
const securityToken = rand.randomBytes(32).toString("hex");
4. ERROR HANDLING AND RESILIENCE STANDARDAll operations failing within the underlying Rust layer (such as corrupted ciphertexts during decryption or malformed base64 headers during JWT parsing) must map back into explicit, catchable TypeScript Errors containing standard codes:TypeScripttry {
    const brokenData = cipher.aes.decrypt(corruptedBuffer, secretKey);
} catch (error: any) {
    // Expected output structure:
    // error.code = "ERR_CRYPTO_DECRYPTION_FAILED"
    // error.message = "Decryption failed: Authenticated tag mismatch."
}
