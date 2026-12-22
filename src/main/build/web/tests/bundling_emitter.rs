use super::*;

#[test]
fn web_emitter_preserves_try_catch_and_finally_bodies() {
    let source = r#"async function load(): Promise<void> {
    try {
        await fetchData();
        setLoading(false);
    } catch (error: Error) {
        setLoading(false);
        report(error.message);
    } finally {
        finish();
    }
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(emitter.output.contains("await fetchData()"));
    assert!(emitter.output.contains("setLoading(false);"));
    assert!(emitter.output.contains("} catch (error) {"));
    assert!(emitter.output.contains("report(error.message);"));
    assert!(emitter.output.contains("} finally {"));
    assert!(emitter.output.contains("finish();"));
}

#[test]
fn web_emitter_unwraps_result_onfail_values() {
    let source = r#"async function load(): Promise<void> {
    const data: string = await fetchData() onfail {
        report(data.message);
        return;
    };
    consume(data);
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(emitter.output.contains("const __tyrus_result_at_"));
    assert!(emitter.output.contains(".tag === 1"));
    assert!(emitter.output.contains("const data = __tyrus_result_at_"));
    assert!(emitter.output.contains(".error;"));
    assert!(emitter.output.contains("report(data.message);"));
    assert!(emitter.output.contains("const data = __tyrus_result_at_"));
    assert!(emitter.output.contains(".value;"));
    assert!(emitter.output.contains("consume(data);"));
}

#[test]
fn web_emitter_preserves_resource_status_property_access() {
    let source = r#"const [profile] = resource((signal: unknown): Promise<string> => loadProfile(signal));
print(profile.status);
print(profile.loading);
print(profile.error);
const props = { onClick: profile.cancel };"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(emitter.output.contains("profile.status"));
    assert!(emitter.output.contains("profile.loading"));
    assert!(emitter.output.contains("profile.error"));
    assert!(emitter.output.contains("onClick: profile.cancel"));
    assert!(!emitter.output.contains("profile().cancel"));
}

#[test]
fn web_emitter_inlines_only_explicit_public_environment_values() {
    let source = "print(process.env.TYRUS_PUBLIC_API_URL);";
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let public_env = vec![(
        "TYRUS_PUBLIC_API_URL".to_string(),
        Expr::synthetic(ExprKind::StrLit("https://api.example.test".to_string())),
    )];
    let public_env = public_env
        .into_iter()
        .map(|(name, value)| (name, emit_env_literal(&value).unwrap()))
        .collect();
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        public_env,
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(
        emitter
            .output
            .contains("print(\"https://api.example.test\")")
    );
    assert!(!emitter.output.contains("process.env"));
}

#[test]
fn web_bundle_rejects_private_environment_access() {
    let tokens =
        tyrus_core::lexer::lex("print(process.env.PRIVATE_TOKEN);").expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");

    let error = emit_web_bundle(&program, std::path::Path::new("target/test-web-env"), &[])
        .expect_err("private environment values must not enter browser bundles");
    assert!(error.contains("private `process.env` variables"));
}

#[test]
fn web_emitter_makes_every_signal_reading_jsx_child_reactive() {
    let source = r#"const textsFor = (code: string): Texts => {
    return { headline: code };
};
export const App = () => {
    let [locale, setLocale] = signal<string>("en");
    let [items, setItems] = signal<string[]>([]);
    return (<main>
        <h1>{textsFor(locale.toUpperCase()).headline}</h1>
        <p>{`lang ${locale}`}</p>
        <p>{items.length > 0 ? items.join(", ") : "empty"}</p>
        <p>{[locale, "x"].join("-")}</p>
        <p>{textsFor("static").headline}</p>
        <section>{<span>{locale}</span>}</section>
    </main>);
};"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    for reactive in [
        "() => (textsFor(locale().toUpperCase()).headline)",
        "() => (`lang ${locale()}`)",
        "() => (((items().length > 0) ? items().join(\", \") : \"empty\"))",
        "() => ([locale(), \"x\"].join(\"-\"))",
    ] {
        assert!(
            emitter.output.contains(reactive),
            "missing reactive slot `{reactive}` in:\n{}",
            emitter.output
        );
    }
    assert!(
        emitter
            .output
            .contains("h(\"p\", null, __tyrus_live(() => (textsFor(\"static\").headline)))"),
        "{}",
        emitter.output
    );
    assert!(
        !emitter.output.contains("() => (h(\"span\""),
        "{}",
        emitter.output
    );
}
