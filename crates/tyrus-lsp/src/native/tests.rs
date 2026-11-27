use super::*;

#[test]
fn every_math_constant_is_visible_to_the_editor() {
    let indexed: Vec<String> = native_exports()
        .into_iter()
        .map(|export| export.name)
        .collect();
    for constant in tyrus_core::module_loader::math_constant_names() {
        assert_eq!(
            native_import_type("tyrus:math", constant),
            Some(Type::F64),
            "`{constant}` has no type for the editor"
        );
        assert!(
            native_import_detail("tyrus:math", constant).is_some(),
            "`{constant}` has no hover detail"
        );
        assert!(
            native_import_example("tyrus:math", constant, "value").is_some(),
            "`{constant}` has no usage example"
        );
        assert!(
            indexed.iter().any(|name| name == constant),
            "`{constant}` is missing from the completion index"
        );
    }
}

#[test]
fn process_exec_exposes_its_result_contract_to_the_editor() {
    assert_eq!(
        native_import_type("tyrus:process", "exec"),
        Some(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
            ],
            ret: Box::new(Type::Result {
                success: Box::new(Type::Named("ChildProcess".to_string())),
                error: Box::new(Type::Named("ProcessError".to_string())),
            }),
        })
    );
    assert_eq!(
        native_import_detail("tyrus:process", "exec"),
        Some("(command: string, args?: string[]) => Result<ChildProcess, ProcessError>")
    );
}
