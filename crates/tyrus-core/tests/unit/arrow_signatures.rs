use crate::ast::{ExprKind, Item, Program, Stmt, StmtKind, Type};

fn annotated(source: &str) -> Program {
    let (tokens, mut program) =
        crate::analysis::parse_for_analysis(source).unwrap_or_else(|_| panic!("source must parse"));
    let analysis = crate::analysis::analyze_parsed(
        source,
        tokens,
        program.clone(),
        crate::analysis::AnalyzeContext::default(),
    );
    super::annotate(&mut program, &analysis.arrow_signatures);
    program
}

fn main_body(program: &Program) -> &[Stmt] {
    program
        .items
        .iter()
        .find_map(|item| match item {
            Item::FnDecl { name, body, .. } if name == "main" => Some(body.as_slice()),
            _ => None,
        })
        .expect("the program has a main")
}

fn arrow_types(statement: &Stmt) -> (Vec<Type>, Type) {
    let StmtKind::VarDecl {
        value: Some(value), ..
    } = statement.kind()
    else {
        panic!("expected a binding");
    };
    let arrow = match value.kind() {
        ExprKind::MethodCall { args, .. } => &args[0],
        _ => value,
    };
    let ExprKind::ArrowFn {
        params, ret_type, ..
    } = arrow.kind()
    else {
        panic!("expected an arrow");
    };
    (
        params.iter().map(|param| param.ty.clone()).collect(),
        ret_type.clone(),
    )
}

#[test]
fn a_local_arrow_takes_its_inferred_return_type() {
    let program = annotated(
        "const main = (): void => {\n const twice = (text: string) => text + text;\n print(twice(\"a\"));\n};\n",
    );
    assert_eq!(
        arrow_types(&main_body(&program)[0]),
        (vec![Type::Str], Type::Str)
    );
}

#[test]
fn an_array_callback_takes_the_element_type() {
    let program = annotated(
        "const main = (): void => {\n const names: string[] = [\"a\"];\n const sizes = names.map((name) => name.length);\n print(sizes[0]);\n};\n",
    );
    assert_eq!(
        arrow_types(&main_body(&program)[1]),
        (vec![Type::Str], Type::Usize)
    );
}

#[test]
fn an_arrow_inside_an_arrow_is_annotated_too() {
    let program = annotated(
        "const main = (): void => {\n const outer = () => {\n  const inner = (n: i32) => n > 1;\n  return inner(2);\n };\n print(outer());\n};\n",
    );
    let StmtKind::VarDecl {
        value: Some(value), ..
    } = main_body(&program)[0].kind()
    else {
        panic!("expected a binding");
    };
    let ExprKind::ArrowFn { body, ret_type, .. } = value.kind() else {
        panic!("expected an arrow");
    };
    assert_eq!(ret_type, &Type::Bool);
    assert_eq!(arrow_types(&body[0]), (vec![Type::I32], Type::Bool));
}

#[test]
fn a_written_annotation_is_kept() {
    let program = annotated(
        "const main = (): void => {\n const widen = (n: i32): i64 => n as i64;\n print(widen(1));\n};\n",
    );
    assert_eq!(
        arrow_types(&main_body(&program)[0]),
        (vec![Type::I32], Type::I64)
    );
}
