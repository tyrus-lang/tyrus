//! Native end-to-end coverage for `tyrus:crypto` operations.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

/// Tells this binary's scratch projects apart. A name built only from a
/// timestamp collided whenever two tests reached it inside the same tick, and
/// since `Drop` removes the whole directory, the loser's binary was gone by the
/// time it tried to run: `NotFound` from a build that had just succeeded. The
/// process id and this counter make the name unique by construction, and the
/// timestamp stays to keep a directory left behind by a crashed run, under a
/// process id the system later reused, from being adopted as if it were ours.
static PROJECT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct CryptoProject {
    root: PathBuf,
    name: String,
}

impl CryptoProject {
    fn new(source: &str) -> Self {
        let suffix = format!(
            "{}-{}-{}",
            std::process::id(),
            PROJECT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let name = format!("crypto-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{
    "name": "{name}",
    "version": "0.1.0",
    "authors": [],
    "description": "Crypto runtime integration test"
  }},
  "security": {{
    "envFile": ".env",
    "envSealed": false
  }},
  "dependencies": {{}}
}}
"#
            ),
        )
        .unwrap();
        fs::write(root.join(".env"), "").unwrap();
        fs::write(root.join("src/main.tyr"), source).unwrap();
        Self { root, name }
    }

    fn build(&self, release: bool) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tyrus"));
        command.arg("build");
        if release {
            command.arg("--release");
        }
        command.current_dir(&self.root).output().unwrap()
    }

    fn run(&self) -> Output {
        Command::new(self.root.join("target").join(&self.name))
            .output()
            .unwrap()
    }
}

impl Drop for CryptoProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn synchronous_primitives_survive_native_codegen_and_runtime() {
    let project = CryptoProject::new(
        r#"import { cipher, digest, hmac, jwt, rand, timingSafeEqual } from "tyrus:crypto";
import { EncodingError, utf8 } from "tyrus:encoding";

function check(value: boolean): void {
    console.log(value);
    console.log("assert:", true);
}

function exerciseRepeatedCleanup(input: u8[]): void throws Error {
    for (let index: i32 = 0; index < 1024; index++) {
        const repeatedDigest: u8[] = digest.sha256(input);
        const repeatedMac: u8[] = hmac.sha256(input, input);
        timingSafeEqual(repeatedDigest, repeatedMac);
    }
}

function runChecks(): void throws Error {
    const text: string = "cryptographic ✓";
    const encoded: u8[] = utf8.encode(text);
    try {
        const decoded: string = utf8.decode(encoded);
        check(timingSafeEqual(decoded, text));
    } catch (error: EncodingError) {
        console.error(error.code);
    }

    const sha256: u8[] = digest.sha256(text);
    const sha384: u8[] = digest.sha384(encoded);
    const sha512: u8[] = digest.sha512(text);
    const md5: u8[] = digest.md5(text);
    check(sha256.length === 32);
    check(sha384.length === 48);
    check(sha512.length === 64);
    check(md5.length === 16);
    exerciseRepeatedCleanup(sha256);

    const key: u8[] = [
        0, 1, 2, 3, 4, 5, 6, 7,
        8, 9, 10, 11, 12, 13, 14, 15,
        16, 17, 18, 19, 20, 21, 22, 23,
        24, 25, 26, 27, 28, 29, 30, 31,
    ];
    const mac256: u8[] = hmac.sha256(text, key);
    check(mac256.length === 32);
    const mac384: u8[] = hmac.sha384(encoded, key);
    const mac512: u8[] = hmac.sha512(text, key);
    check(mac384.length === 48);
    check(mac512.length === 64);
    const sameMac: u8[] = hmac.sha256(text, key);
    const differentMac: u8[] = hmac.sha256("different", key);
    check(timingSafeEqual(mac256, sameMac));
    check(!timingSafeEqual(mac256, differentMac));
    const shortA: u8[] = [1];
    const shortB: u8[] = [1, 2];
    check(!timingSafeEqual(shortA, shortB));

    const stream: DigestStream = digest.create("sha256");
    stream.update("crypto");
    const streamSuffix: u8[] = utf8.encode(" stream");
    stream.update(streamSuffix);
    const streamed: u8[] = stream.digest();
    check(streamed.length === 32);
    stream.reset();
    stream.update("crypto stream");
    const streamedAgain: u8[] = stream.digest();
    check(timingSafeEqual(streamed, streamedAgain));
    stream.dispose();

    const encrypted: u8[] = cipher.aes.encrypt(text, key);
    const decrypted: string = cipher.aes.decryptText(encrypted, key);
    check(timingSafeEqual(decrypted, text));
    const binary: u8[] = [0, 127, 128, 255];
    const encryptedBinary: u8[] = cipher.aes.encrypt(binary, key);
    const decryptedBinary: u8[] = cipher.aes.decryptBytes(encryptedBinary, key);
    check(timingSafeEqual(decryptedBinary, binary));
    const aad: u8[] = utf8.encode("record:42");
    const protectedEnvelope: u8[] = cipher.aes.encryptWithAad(text, key, aad);
    const decryptedWithAad: string = cipher.aes.decryptTextWithAad(protectedEnvelope, key, aad);
    check(timingSafeEqual(decryptedWithAad, text));
    try {
        const wrongAad: u8[] = utf8.encode("record:43");
        cipher.aes.decryptTextWithAad(protectedEnvelope, key, wrongAad);
    } catch (error: Error) {
        check(timingSafeEqual(error.message, "ERR_CRYPTO_DECRYPTION_FAILED"));
    }

    const randomBytes: u8[] = rand.randomBytes(32);
    check(randomBytes.length === 32);
    const integer: i64 = rand.randomInt(-5, 5);
    check(integer >= -5 && integer <= 5);
    const fraction: f64 = rand.randomFloat();
    check(fraction >= 0.0 && fraction < 1.0);
    const uuidv4: string = rand.uuidv4();
    const uuidv7: string = rand.uuidv7();
    check(uuidv4.length === 36);
    check(uuidv7.length === 36);
    const firstUlid: string = rand.ulid();
    const secondUlid: string = rand.ulid();
    check(firstUlid.length === 26);
    check(!timingSafeEqual(firstUlid, secondUlid));

    const jwtKey: string = "0123456789abcdef0123456789abcdef";
    const token: string = jwt.sign({ role: "reader" }, jwtKey, { noTimestamp: true });
    const claims: RuntimeClaims = jwt.verify<RuntimeClaims>(token, jwtKey);
    check(timingSafeEqual(claims.role, "reader"));
    try {
        const wrongClaims: NumericRuntimeClaims = jwt.verify<NumericRuntimeClaims>(token, jwtKey);
        console.log(wrongClaims.count);
    } catch (error: Error) {
        check(timingSafeEqual(error.message, "ERR_CRYPTO_JWT_INVALID_CLAIMS"));
    }
}

interface RuntimeClaims {
    role: string;
}

interface NumericRuntimeClaims {
    count: i32;
}

function main(): void {
    try {
        runChecks();
    } catch (error: Error) {
        console.log(error.message);
    }
}
"#,
    );

    for release in [false, true] {
        let build = project.build(release);
        assert!(
            build.status.success(),
            "{} build failed:\nstdout:\n{}\nstderr:\n{}",
            if release { "release" } else { "debug" },
            String::from_utf8_lossy(&build.stdout),
            String::from_utf8_lossy(&build.stderr)
        );
        let output = project.run();
        assert!(
            output.status.success(),
            "{} program failed:\nstdout:\n{}\nstderr:\n{}",
            if release { "release" } else { "debug" },
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 52, "unexpected stdout:\n{stdout}");
        assert!(
            stdout
                .lines()
                .all(|line| line == "true" || line == "assert: true"),
            "unexpected stdout:\n{stdout}"
        );
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn argon2_options_and_pepper_survive_native_async_execution() {
    let project = CryptoProject::new(
        r#"import { argon2 } from "tyrus:crypto";

async function main(): Promise<void> {
    const pepper: u8[] = [7, 11, 13, 17, 19, 23, 29, 31];
    const hash: string = await argon2.hash("correct horse battery staple", {
        memoryCost: 19456,
        parallelism: 1,
        secret: pepper,
        timeCost: 2,
        type: argon2.argon2id,
    });
    console.log(hash.startsWith("$argon2id$v=19$"));
    console.log("assert:", true);
    const valid: boolean = await argon2.verify(hash, "correct horse battery staple", { secret: pepper });
    console.log(valid);
    console.log("assert:", true);
    const wrong: boolean = await argon2.verify(hash, "wrong password", { secret: pepper });
    console.log(wrong);
    console.log("assert:", false);
    try {
        const migrate: boolean = argon2.needsRehash(hash);
        console.log(migrate);
        console.log("assert:", true);
    } catch (error: Error) {
        console.log(error.message);
    }
    try {
        await argon2.verify(hash, "correct horse battery staple");
    } catch (error: Error) {
        console.log(error.message);
        console.log("assert:", "ERR_CRYPTO_ARGON2_PEPPER_REQUIRED");
    }
}
"#,
    );

    let build = project.build(false);
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let output = project.run();
    assert!(
        output.status.success(),
        "program failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "true\nassert: true\ntrue\nassert: true\nfalse\nassert: false\ntrue\nassert: true\nERR_CRYPTO_ARGON2_PEPPER_REQUIRED\nassert: ERR_CRYPTO_ARGON2_PEPPER_REQUIRED\n"
    );
    assert!(output.stderr.is_empty());
}
