use super::*;

#[test]
fn imported_models_make_inferred_db_error_fields_available() {
    let model_program = crate::parser::Parser::from_source(
        "@model(\"users\") export interface User { name: string; }",
    )
    .expect("model source should lex")
    .parse_program()
    .expect("model source should parse");
    let Item::InterfaceDecl {
        db_model: Some(model),
        ..
    } = &model_program.items[0]
    else {
        panic!("expected a database Model declaration");
    };
    let mut imported_models = HashMap::default();
    imported_models.insert("User".to_string(), model.clone());
    let consumer_program =
        crate::parser::Parser::from_source("import { User } from \"#/models/users\";")
            .expect("consumer source should lex")
            .parse_program()
            .expect("consumer source should parse");
    let mut interfaces = HashMap::default();

    register_implicit_db_error_fields(&consumer_program, &imported_models, &mut interfaces);

    let fields = interfaces
        .get("DbError")
        .expect("DbError fields should be available");
    assert!(fields.iter().any(|field| field.name == "code"));
    assert!(fields.iter().any(|field| field.name == "message"));
}

#[test]
fn importing_db_registers_inferred_db_error_fields_without_model_imports() {
    let program = crate::parser::Parser::from_source("import { db } from \"tyrus:db\";")
        .expect("consumer source should lex")
        .parse_program()
        .expect("consumer source should parse");
    let mut interfaces = HashMap::default();

    register_implicit_db_error_fields(&program, &HashMap::default(), &mut interfaces);

    let fields = interfaces
        .get("DbError")
        .expect("DbError fields should be available");
    assert_eq!(fields.len(), 2);
}

#[test]
fn imported_models_make_implicit_instant_available_to_type_checking() {
    let model_program = crate::parser::Parser::from_source(
        "@model(\"users\") export interface User { name: string; }",
    )
    .expect("model source should lex")
    .parse_program()
    .expect("model source should parse");
    let Item::InterfaceDecl {
        db_model: Some(model),
        ..
    } = &model_program.items[0]
    else {
        panic!("expected a database Model declaration");
    };
    let mut imported_models = HashMap::default();
    imported_models.insert("User".to_string(), model.clone());
    let consumer_program = crate::parser::Parser::from_source("const ready = true;")
        .expect("consumer source should lex")
        .parse_program()
        .expect("consumer source should parse");
    let mut types = HashMap::default();
    let mut interfaces = HashMap::default();
    let mut reachable_interfaces = HashMap::default();

    register_implicit_timestamp_types(
        &consumer_program,
        &imported_models,
        &mut types,
        &mut interfaces,
        &mut reachable_interfaces,
    );

    assert_eq!(
        types.get("Instant"),
        Some(&Type::Named("Instant".to_string()))
    );
    assert!(interfaces.contains_key("Instant"));
    assert!(reachable_interfaces.contains_key("Instant"));
}

#[test]
fn sqlite_models_receive_an_implicit_readonly_i64_id() {
    let mut program = crate::parser::Parser::from_source(
        "@model(\"users\") export interface User { name: string; }",
    )
    .expect("model source should lex")
    .parse_program()
    .expect("model source should parse");
    crate::db::apply_backend_model_defaults(
        &mut program,
        Some(&crate::db::DatabaseBackend::Sqlite),
    );

    let Item::InterfaceDecl {
        fields,
        db_model: Some(model),
        ..
    } = &program.items[0]
    else {
        panic!("expected a database Model declaration");
    };
    let id = fields
        .iter()
        .find(|field| field.name == "id")
        .expect("SQL backend should synthesize the id property");
    assert_eq!(id.ty, Type::I64);
    assert!(id.readonly);
    let id_metadata = model
        .fields
        .iter()
        .find(|field| field.field == "id")
        .expect("SQL backend should synthesize ID metadata");
    assert!(id_metadata.id);
    assert_eq!(id_metadata.column, "id");
}

#[test]
fn server_sql_models_receive_the_default_implicit_i64_id() {
    for backend in [
        crate::db::DatabaseBackend::Mysql,
        crate::db::DatabaseBackend::Postgresql,
    ] {
        let mut program = crate::parser::Parser::from_source(
            "@model(\"users\") export interface User { name: string; }",
        )
        .expect("model source should lex")
        .parse_program()
        .expect("model source should parse");
        crate::db::apply_backend_model_defaults(&mut program, Some(&backend));

        let Item::InterfaceDecl {
            fields,
            db_model: Some(model),
            ..
        } = &program.items[0]
        else {
            panic!("expected a database Model declaration");
        };
        let id = fields
            .iter()
            .find(|field| field.name == "id")
            .expect("server SQL backend should synthesize id");
        assert_eq!(id.ty, Type::I64);
        assert!(id.readonly);
        let id_metadata = model
            .fields
            .iter()
            .find(|field| field.field == "id")
            .expect("server SQL backend should synthesize ID metadata");
        assert!(id_metadata.id);
        assert!(id_metadata.id_strategy.is_none());
    }
}

#[test]
fn mongodb_model_results_include_an_implicit_readonly_object_id() {
    let result = crate::db::mongo_model_result_type(&[Field {
        name: "email".to_string(),
        ty: Type::Str,
        readonly: false,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }]);
    let Type::Object(fields) = result else {
        panic!("MongoDB Model result should be an object type");
    };
    let id = fields
        .iter()
        .find(|field| field.name == "_id")
        .expect("MongoDB Model result should include _id");
    assert_eq!(id.ty, Type::Named("ObjectId".to_string()));
    assert!(id.readonly);
}
