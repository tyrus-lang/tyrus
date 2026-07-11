use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn aggregates_parameter_and_object_validation_issues() {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("rsts-validation-aggregate-{suffix}"));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("rsts.json"),
        r#"{
  "project": {
    "name": "validation-aggregate-test",
    "version": "0.1.0",
    "authors": [],
    "description": "Validation aggregation integration test"
  },
  "dependencies": {}
}
"#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.rsts"),
        r#"interface SignupInput {
    @minLength(3)
    @startsWith("user-")
    username: string;

    @email()
    email: string;
}

const readUsername = (): string => "a";
const readEmail = (): string => "invalid";

const validateParameters = (@minLength(3) @startsWith("user-") username: string, @email() email: string): void => {
    console.log(username);
    console.log(email);
};

const collectIssues = (): readonly ValidationIssue[] => {
    try {
        validateParameters(readUsername(), readEmail());
    } catch (error: ValidationError) {
        return error.issues;
    }
    return [];
};

const main = (): void => {
    try {
        validateParameters(readUsername(), readEmail());
    } catch (error: ValidationError) {
        console.log("parameters:", error.issues.length);
    }

    try {
        const input: SignupInput = {
            username: readUsername(),
            email: readEmail(),
        };
        console.log(input.username);
    } catch (error: ValidationError) {
        console.log("object:", error.issues.length);
        console.log(error.issues[0].target);
        console.log(error.issues[1].target);
        console.log(error.issues[2].target);
    }

    const valid: SignupInput = {
        username: "user-valid",
        email: "valid@example.com",
    };
    try {
        const updated: SignupInput = {
            ...valid,
            username: readUsername(),
            email: readEmail(),
        };
        console.log(updated.username);
    } catch (error: ValidationError) {
        console.log("update:", error.issues.length);
    }

    const escaped: readonly ValidationIssue[] = collectIssues();
    console.log("escaped:", escaped.length);
};
"#,
    )
    .unwrap();

    let build = Command::new(env!("CARGO_BIN_EXE_rsts"))
        .arg("build")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let output = Command::new(root.join("target/validation-aggregate-test"))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "parameters: 3\nobject: 3\nusername\nusername\nemail\nupdate: 3\nescaped: 3\n"
    );
    assert!(output.stderr.is_empty());

    fs::remove_dir_all(root).unwrap();
}
