use super::*;
use tyrus_core::ast::Item;
use tyrus_core::parser::Parser;

fn renamed_body(source: &str) -> Vec<Stmt> {
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let (params, body) = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::FnDecl {
                name, params, body, ..
            } if name == "work" => Some((params.clone(), body.clone())),
            _ => None,
        })
        .expect("the source declares `work`");
    rename_async_shadowed_locals(&params, &body)
}

fn declared_names(body: &[Stmt], names: &mut Vec<String>) {
    for statement in body {
        match statement.kind() {
            StmtKind::VarDecl { name, .. } => names.push(name.clone()),
            StmtKind::ArrayDestructure { bindings, .. }
            | StmtKind::ObjectDestructure { bindings, .. } => {
                names.extend(bindings.iter().map(|binding| binding.name.clone()));
            }
            StmtKind::For { init, body, .. } => {
                declared_names(std::slice::from_ref(init), names);
                declared_names(body, names);
            }
            StmtKind::ForOf { name, body, .. } => {
                names.push(name.clone());
                declared_names(body, names);
            }
            StmtKind::While { body, .. } => declared_names(body, names),
            _ => {}
        }
    }
}

fn printed_names(body: &[Stmt], names: &mut Vec<String>) {
    for statement in body {
        match statement.kind() {
            StmtKind::Expr(expression) => {
                if let ExprKind::FnCall { callee, args, .. } = expression.kind()
                    && callee == "print"
                    && let Some(ExprKind::Ident(name)) = args.first().map(Expr::kind)
                {
                    names.push(name.clone());
                }
            }
            StmtKind::For { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::While { body, .. } => printed_names(body, names),
            _ => {}
        }
    }
}

#[test]
fn an_inner_declaration_gets_a_name_of_its_own_and_the_outer_one_keeps_its_own() {
    let body = renamed_body(
        r#"
        const work = async (): Promise<void> => {
            const word: string = "outer";
            for (let index = 0; index < 2; index += 1) {
                const word: string = "inner";
                print(word);
            }
            print(word);
        };
        "#,
    );
    let mut declared = Vec::new();
    declared_names(&body, &mut declared);
    assert_eq!(declared, ["word", "index", "word#shadow0"]);
    let mut printed = Vec::new();
    printed_names(&body, &mut printed);
    assert_eq!(printed, ["word#shadow0", "word"]);
}

#[test]
fn sibling_loops_declaring_the_same_name_do_not_share_it() {
    let body = renamed_body(
        r#"
        const work = async (): Promise<void> => {
            for (let index = 0; index < 2; index += 1) {
                print(index);
            }
            for (let index = 0; index < 3; index += 1) {
                print(index);
            }
        };
        "#,
    );
    let mut declared = Vec::new();
    declared_names(&body, &mut declared);
    assert_eq!(declared, ["index", "index#shadow0"]);
    let mut printed = Vec::new();
    printed_names(&body, &mut printed);
    assert_eq!(printed, ["index", "index#shadow0"]);
}

#[test]
fn a_parameter_counts_as_declared_and_a_closure_parameter_hides_the_renamed_binding() {
    let body = renamed_body(
        r#"
        const work = async (count: i32): Promise<void> => {
            for (let round = 0; round < 2; round += 1) {
                const count: i32 = 7;
                const show = (count: i32): void => {
                    print(count);
                };
                const read = (): void => {
                    print(count);
                };
                print(count);
            }
        };
        "#,
    );
    let mut declared = Vec::new();
    declared_names(&body, &mut declared);
    assert_eq!(declared, ["round", "count#shadow0", "show", "read"]);
    let StmtKind::For {
        body: loop_body, ..
    } = body[0].kind()
    else {
        panic!("the loop stays first");
    };
    let closure_print = |index: usize| {
        let StmtKind::VarDecl {
            value: Some(value), ..
        } = loop_body[index].kind()
        else {
            panic!("a closure declaration");
        };
        let ExprKind::ArrowFn { body, .. } = value.kind() else {
            panic!("an arrow function");
        };
        let mut printed = Vec::new();
        printed_names(body, &mut printed);
        printed
    };
    assert_eq!(closure_print(1), ["count"], "the closure's own parameter");
    assert_eq!(
        closure_print(2),
        ["count#shadow0"],
        "the captured inner binding"
    );
    let mut printed = Vec::new();
    printed_names(loop_body, &mut printed);
    assert_eq!(printed, ["count#shadow0"]);
}

#[test]
fn an_object_destructuring_binding_keeps_the_field_it_reads() {
    let body = renamed_body(
        r#"
        interface Pair { tags: string[]; }
        const work = async (pair: Pair, other: Pair): Promise<void> => {
            const { tags } = pair;
            for (let round = 0; round < 2; round += 1) {
                const { tags } = other;
                print(tags);
            }
            print(tags);
        };
        "#,
    );
    let mut declared = Vec::new();
    declared_names(&body, &mut declared);
    assert_eq!(declared, ["tags", "round", "tags#shadow0"]);
    assert_eq!(source_binding_name("tags#shadow0"), "tags");
    assert_eq!(source_binding_name("tags"), "tags");
    let mut printed = Vec::new();
    printed_names(&body, &mut printed);
    assert_eq!(printed, ["tags#shadow0", "tags"]);
}

#[test]
fn an_onfail_handler_reads_the_error_by_the_renamed_declaration() {
    let body = renamed_body(
        r#"
        const work = async (): Promise<void> => {
            for (let round = 0; round < 2; round += 1) {
                const closed = await first() onfail { print(closed); return; };
            }
            for (let other = 0; other < 2; other += 1) {
                const closed = await second() onfail { print(closed); return; };
            }
        };
        "#,
    );
    let handler_names = |statement: &Stmt| {
        let StmtKind::For { body, .. } = statement.kind() else {
            panic!("a loop");
        };
        let StmtKind::VarDecl {
            name,
            onfail: Some(onfail),
            ..
        } = body[0].kind()
        else {
            panic!("a declaration with `onfail`");
        };
        let tyrus_core::ast::OnFailHandler::Block(handler) = &onfail.handler else {
            panic!("a block handler");
        };
        let mut printed = Vec::new();
        printed_names(handler, &mut printed);
        (name.clone(), printed)
    };
    assert_eq!(
        handler_names(&body[0]),
        ("closed".to_string(), vec!["closed".to_string()])
    );
    assert_eq!(
        handler_names(&body[1]),
        (
            "closed#shadow0".to_string(),
            vec!["closed#shadow0".to_string()]
        )
    );
}
