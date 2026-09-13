//! End-to-end coverage for `app.docs()` in `tyrus:http`.

#![cfg(unix)]

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn a_router_serves_the_openapi_document_of_its_typed_routes() {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let name = format!("http-docs-{suffix}");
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
    "description": "API docs integration test"
  }},
  "dependencies": {{}}
}}
"#,
        ),
    )
    .unwrap();
    fs::write(
        root.join("src/main.tyr"),
        r#"import { createRouter, fetch, HttpClientResponse, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus } from "tyrus:http";

interface UserParams {
    id: string;
}

interface UserResponse {
    name: string;
    tags: string[];
}

async function main(): Promise<void> {
    const app: HttpRouter = createRouter();
    app.docs({ title: "Users API", version: "2.0.0" });
    app.get("/users/:id", {
        params: UserParams,
        response: { 200: UserResponse },
        handler: (request, reply): void => {
            reply.status(HttpStatus.Ok).send({ name: request.params.id, tags: [] });
        },
    });
    try {
        const server: HttpServer = app.start(0);
        const base: string = `http://127.0.0.1:${server.port()}`;
        const document: HttpClientResponse = await fetch(`${base}/docs/openapi.json`);
        console.log("document", document.status());
        const text: string = document.text();
        console.log("path", text.includes("\"/users/{id}\""));
        console.log("title", text.includes("\"Users API\""));
        console.log("schema", text.includes("\"UserResponse\""));
        document.close();
        const page: HttpClientResponse = await fetch(`${base}/docs`);
        console.log("page", page.status(), page.text().includes("swagger-ui-bundle.js"));
        page.close();
        await server.close();
    } catch (error: HttpError) {
        console.error(error.code);
    }
}
"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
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
    let output = Command::new(root.join("target").join(&name))
        .current_dir(&root)
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "run failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "document 200\npath true\ntitle true\nschema true\npage 200 true\n"
    );
}
