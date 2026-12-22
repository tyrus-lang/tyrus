use super::*;

fn foreign(name: &str, exported: Option<&str>) -> ForeignType {
    ForeignType {
        name: name.to_string(),
        module: "./shapes".to_string(),
        exported: exported.map(str::to_string),
        fields: None,
        enum_payloads: None,
    }
}

#[test]
fn readable_removes_only_the_names_the_compiler_made() {
    assert_eq!(readable("expected `Point`"), "expected `Point`");
    assert_eq!(
        readable("expected `__tyrus_module_3_Point[]`, found `__tyrus_module_12_Point`"),
        "expected `Point[]`, found `Point`"
    );
    assert_eq!(
        readable("found `__tyrus_native_type_UserInfo`"),
        "found `UserInfo`"
    );
}

#[test]
fn an_import_renames_only_when_the_local_name_differs() {
    let point = foreign("Point", Some("Point"));
    assert_eq!(
        point.import_as("Point").as_deref(),
        Some("import { Point } from \"./shapes\";")
    );
    assert_eq!(
        point.import_as("OtherPoint").as_deref(),
        Some("import { Point as OtherPoint } from \"./shapes\";")
    );
    assert_eq!(foreign("Point", None).import_as("Point"), None);
}

#[test]
fn homonyms_are_explained_and_a_single_type_is_not() {
    let types = HashMap::from_iter([(
        "__tyrus_module_3_Point".to_string(),
        foreign("Point", Some("Point")),
    )]);
    let help = homonym_help("expected `Point`, found `__tyrus_module_3_Point`", &types);
    assert_eq!(help.len(), 1, "{help:?}");
    assert!(
        help[0].contains("`import { Point as OtherPoint } from \"./shapes\";`"),
        "{help:?}"
    );
    assert!(homonym_help("expected `string`, found `__tyrus_module_3_Point`", &types).is_empty());
}

#[test]
fn names_are_counted_as_whole_words() {
    assert_eq!(count_names("Point, Points, MyPoint, Point", "Point"), 2);
}

#[test]
fn a_type_travels_by_identity_and_arrives_by_the_name_of_the_importer() {
    let mut owner = TypeNames::default();
    owner.insert("Point", "__tyrus_module_3_Point");
    let mut importer = TypeNames::default();
    importer.insert("Q", "__tyrus_module_3_Point");
    importer.insert("Point", "__tyrus_module_4_Point");
    let mut ty = Type::Array(Box::new(Type::Named("Point".to_string())));
    owner.publish(&mut ty);
    assert_eq!(ty.to_string(), "__tyrus_module_3_Point[]");
    importer.receive(&mut ty);
    assert_eq!(ty.to_string(), "Q[]");

    let mut stranger = Type::Named("__tyrus_module_3_Point".to_string());
    TypeNames::default().receive(&mut stranger);
    assert_eq!(stranger.to_string(), "__tyrus_module_3_Point");
}

#[test]
fn a_native_type_whose_name_the_module_took_keeps_its_own_spelling() {
    let mut names = TypeNames::default();
    names.insert("UserInfo", "__tyrus_module_3_UserInfo");
    let mut native = Type::Named("UserInfo".to_string());
    names.receive(&mut native);
    assert_eq!(native.to_string(), "__tyrus_native_type_UserInfo");
    names.publish(&mut native);
    assert_eq!(native.to_string(), "UserInfo");
}
