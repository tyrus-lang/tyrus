//! Resolution of the generic type system, shared by the type checker and the
//! code generator: generic type application (`Box<i32>`), `keyof T`, and
//! interface inheritance (`interface B extends A`) are lowered to concrete
//! structural types. Conditional types and `infer` are handled in a later phase.

use crate::ast::{Expr, Field, Item, Program, Type, TypeParam};
use std::collections::HashMap;

/// The built-in utility type names, resolved by the mapped-type/conditional
/// phases rather than here. Left untouched (not flagged as unknown) so those
/// phases can lower them.
pub const UTILITY_NAMES: &[&str] = &[
    "Partial",
    "Required",
    "Readonly",
    "Pick",
    "Omit",
    "Record",
    "Exclude",
    "Extract",
    "ReturnType",
    "Parameters",
];

/// A diagnostic produced while resolving a type. `subject` feeds the analysis
/// layer's token-based range resolution (the AST has no spans).
#[derive(Debug, Clone)]
pub struct ResolveDiag {
    pub code: &'static str,
    pub message: String,
    pub subject: Option<String>,
}

struct InterfaceDef {
    type_params: Vec<TypeParam>,
    extends: Vec<Type>,
    fields: Vec<Field>,
}

struct AliasDef {
    type_params: Vec<TypeParam>,
    body: Type,
}

/// The generic type definitions of a program, used to resolve applications.
#[derive(Default)]
pub struct GenericDefs {
    interfaces: HashMap<String, InterfaceDef>,
    aliases: HashMap<String, AliasDef>,
}

impl GenericDefs {
    /// Collects every interface and type alias (generic or not) in `program`.
    pub fn collect(program: &Program) -> Self {
        let mut defs = GenericDefs::default();
        for item in &program.items {
            match item {
                Item::InterfaceDecl {
                    name,
                    type_params,
                    extends,
                    fields,
                    ..
                } => {
                    defs.interfaces.insert(
                        name.clone(),
                        InterfaceDef {
                            type_params: type_params.clone(),
                            extends: extends.clone(),
                            fields: fields.clone(),
                        },
                    );
                }
                Item::TypeAlias {
                    name,
                    type_params,
                    ty,
                    ..
                } => {
                    defs.aliases.insert(
                        name.clone(),
                        AliasDef {
                            type_params: type_params.clone(),
                            body: ty.clone(),
                        },
                    );
                }
                _ => {}
            }
        }
        defs
    }

    /// Whether `name` is a known generic interface or alias.
    pub fn is_defined(&self, name: &str) -> bool {
        self.interfaces.contains_key(name) || self.aliases.contains_key(name)
    }

    /// The number of type parameters a defined type expects, if known.
    fn arity(&self, name: &str) -> Option<usize> {
        self.interfaces
            .get(name)
            .map(|def| def.type_params.len())
            .or_else(|| self.aliases.get(name).map(|def| def.type_params.len()))
    }

    /// Fully resolves generic applications, `keyof`, and inherited interface
    /// fields in `ty`, collecting any diagnostics. Idempotent on already-resolved
    /// types. Conditional types and `infer` are returned unchanged.
    pub fn resolve(&self, ty: &Type, diags: &mut Vec<ResolveDiag>) -> Type {
        self.resolve_depth(ty, diags, 0)
    }

    fn resolve_depth(&self, ty: &Type, diags: &mut Vec<ResolveDiag>, depth: usize) -> Type {
        if depth > 64 {
            diags.push(ResolveDiag {
                code: "type-recursion-limit",
                message: "type resolution exceeded the recursion limit".to_string(),
                subject: None,
            });
            return Type::Unknown;
        }
        let recur =
            |t: &Type, diags: &mut Vec<ResolveDiag>| self.resolve_depth(t, diags, depth + 1);
        match ty {
            Type::Apply { name, args } => {
                let args: Vec<Type> = args.iter().map(|arg| recur(arg, diags)).collect();
                self.resolve_apply(name, args, diags, depth)
            }
            Type::KeyOf(inner) => {
                let inner = recur(inner, diags);
                self.resolve_keyof(&inner, diags)
            }
            Type::Array(inner) => Type::Array(Box::new(recur(inner, diags))),
            Type::Readonly(inner) => Type::Readonly(Box::new(recur(inner, diags))),
            Type::Ref(inner) => Type::Ref(Box::new(recur(inner, diags))),
            Type::MutRef(inner) => Type::MutRef(Box::new(recur(inner, diags))),
            Type::Optional(inner) => Type::Optional(Box::new(recur(inner, diags))),
            Type::Tuple(elements) => {
                Type::Tuple(elements.iter().map(|e| recur(e, diags)).collect())
            }
            Type::Union(variants) => {
                Type::Union(variants.iter().map(|v| recur(v, diags)).collect())
            }
            Type::Function { params, ret } => Type::Function {
                params: params.iter().map(|p| recur(p, diags)).collect(),
                ret: Box::new(recur(ret, diags)),
            },
            Type::Object(fields) => Type::Object(
                fields
                    .iter()
                    .map(|field| Field {
                        ty: recur(&field.ty, diags),
                        ..field.clone()
                    })
                    .collect(),
            ),
            // A bare name that names a generic type used without arguments.
            Type::Named(name) => {
                if let Some(arity) = self.arity(name) {
                    if arity > 0 {
                        diags.push(ResolveDiag {
                            code: "generic-missing-arguments",
                            message: format!("type `{name}` expects {arity} type argument(s)"),
                            subject: Some(name.clone()),
                        });
                    }
                }
                ty.clone()
            }
            _ => ty.clone(),
        }
    }

    fn resolve_apply(
        &self,
        name: &str,
        args: Vec<Type>,
        diags: &mut Vec<ResolveDiag>,
        depth: usize,
    ) -> Type {
        // Built-in utilities are lowered by later phases.
        if UTILITY_NAMES.contains(&name) {
            return Type::Apply {
                name: name.to_string(),
                args,
            };
        }
        let Some(expected) = self.arity(name) else {
            diags.push(ResolveDiag {
                code: "generic-unknown-type",
                message: format!("cannot find generic type `{name}`"),
                subject: Some(name.to_string()),
            });
            return Type::Unknown;
        };
        if args.len() != expected {
            diags.push(ResolveDiag {
                code: "generic-arity",
                message: format!(
                    "type `{name}` expects {expected} type argument(s), but {} were provided",
                    args.len()
                ),
                subject: Some(name.to_string()),
            });
            return Type::Unknown;
        }
        if let Some(def) = self.aliases.get(name) {
            let map = bind(&def.type_params, &args);
            let body = substitute(&def.body, &map);
            return self.resolve_depth(&body, diags, depth + 1);
        }
        if let Some(def) = self.interfaces.get(name) {
            let map = bind(&def.type_params, &args);
            let mut fields = Vec::new();
            self.collect_fields_of(def, &map, &mut fields, diags, depth);
            return Type::Object(fields);
        }
        Type::Unknown
    }

    fn resolve_keyof(&self, inner: &Type, diags: &mut Vec<ResolveDiag>) -> Type {
        let fields = match inner {
            Type::Object(fields) => Some(fields.clone()),
            Type::Named(name) => self.interface_fields(name, diags),
            _ => None,
        };
        let Some(fields) = fields else {
            diags.push(ResolveDiag {
                code: "keyof-non-object",
                message: format!("`keyof` requires an object type, found `{inner}`"),
                subject: None,
            });
            return Type::Never;
        };
        if fields.is_empty() {
            return Type::Never;
        }
        let variants = fields
            .iter()
            .map(|field| Type::Lit(Box::new(Expr::StrLit(field.name.clone()))))
            .collect();
        Type::Union(variants)
    }

    /// The inheritance-merged fields of a named interface (own fields plus every
    /// supertype's), or `None` if `name` is not a (non-generic) interface.
    pub fn interface_fields(&self, name: &str, diags: &mut Vec<ResolveDiag>) -> Option<Vec<Field>> {
        let def = self.interfaces.get(name)?;
        // A generic interface cannot be referenced by name without arguments.
        if !def.type_params.is_empty() {
            return None;
        }
        let mut fields = Vec::new();
        self.collect_fields_of(def, &HashMap::new(), &mut fields, diags, 0);
        Some(fields)
    }

    /// Appends `def`'s fields (substituted with `map`) and its supertypes' fields
    /// into `out`, detecting conflicts. Supertypes are resolved recursively.
    fn collect_fields_of(
        &self,
        def: &InterfaceDef,
        map: &HashMap<String, Type>,
        out: &mut Vec<Field>,
        diags: &mut Vec<ResolveDiag>,
        depth: usize,
    ) {
        if depth > 64 {
            diags.push(ResolveDiag {
                code: "interface-inheritance-cycle",
                message: "interface inheritance forms a cycle".to_string(),
                subject: None,
            });
            return;
        }
        for supertype in &def.extends {
            let resolved = self.resolve_depth(&substitute(supertype, map), diags, depth + 1);
            let super_fields = match &resolved {
                Type::Object(fields) => fields.clone(),
                Type::Named(name) => self.interface_fields(name, diags).unwrap_or_default(),
                _ => {
                    diags.push(ResolveDiag {
                        code: "interface-extends-non-interface",
                        message: format!(
                            "an interface can only extend interfaces, found `{resolved}`"
                        ),
                        subject: None,
                    });
                    Vec::new()
                }
            };
            for field in super_fields {
                merge_field(out, field, diags);
            }
        }
        for field in &def.fields {
            merge_field(
                out,
                Field {
                    ty: substitute(&field.ty, map),
                    ..field.clone()
                },
                diags,
            );
        }
    }
}

/// Binds type parameters to arguments positionally.
fn bind(type_params: &[TypeParam], args: &[Type]) -> HashMap<String, Type> {
    type_params
        .iter()
        .zip(args)
        .map(|(param, arg)| (param.name.clone(), arg.clone()))
        .collect()
}

/// Adds `field` to `out`, or reports a conflict when an incompatible field with
/// the same name already exists. A later (own) field overrides an inherited one
/// with an identical type.
fn merge_field(out: &mut Vec<Field>, field: Field, diags: &mut Vec<ResolveDiag>) {
    if let Some(existing) = out.iter_mut().find(|f| f.name == field.name) {
        if existing.ty != field.ty {
            diags.push(ResolveDiag {
                code: "interface-field-conflict",
                message: format!(
                    "field `{}` has conflicting types `{}` and `{}` across inheritance",
                    field.name, existing.ty, field.ty
                ),
                subject: Some(field.name.clone()),
            });
        }
        *existing = field;
    } else {
        out.push(field);
    }
}

/// Substitutes generic parameters (`Type::Generic(name)`) with their bound types.
pub fn substitute(ty: &Type, map: &HashMap<String, Type>) -> Type {
    if map.is_empty() {
        return ty.clone();
    }
    match ty {
        Type::Generic(name) => map.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Type::Array(inner) => Type::Array(Box::new(substitute(inner, map))),
        Type::Readonly(inner) => Type::Readonly(Box::new(substitute(inner, map))),
        Type::Ref(inner) => Type::Ref(Box::new(substitute(inner, map))),
        Type::MutRef(inner) => Type::MutRef(Box::new(substitute(inner, map))),
        Type::Optional(inner) => Type::Optional(Box::new(substitute(inner, map))),
        Type::KeyOf(inner) => Type::KeyOf(Box::new(substitute(inner, map))),
        Type::Tuple(elements) => Type::Tuple(elements.iter().map(|e| substitute(e, map)).collect()),
        Type::Union(variants) => Type::Union(variants.iter().map(|v| substitute(v, map)).collect()),
        Type::Apply { name, args } => Type::Apply {
            name: name.clone(),
            args: args.iter().map(|a| substitute(a, map)).collect(),
        },
        Type::Function { params, ret } => Type::Function {
            params: params.iter().map(|p| substitute(p, map)).collect(),
            ret: Box::new(substitute(ret, map)),
        },
        Type::Object(fields) => Type::Object(
            fields
                .iter()
                .map(|field| Field {
                    ty: substitute(&field.ty, map),
                    ..field.clone()
                })
                .collect(),
        ),
        Type::Conditional {
            check,
            bound,
            then,
            otherwise,
        } => Type::Conditional {
            check: Box::new(substitute(check, map)),
            bound: Box::new(substitute(bound, map)),
            then: Box::new(substitute(then, map)),
            otherwise: Box::new(substitute(otherwise, map)),
        },
        _ => ty.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;
    use crate::parser::Parser;

    fn defs(source: &str) -> (GenericDefs, Program) {
        let program = Parser::new(lex(source).unwrap()).parse_program().unwrap();
        (GenericDefs::collect(&program), program)
    }

    fn resolve_ok(defs: &GenericDefs, ty: &Type) -> Type {
        let mut diags = Vec::new();
        let resolved = defs.resolve(ty, &mut diags);
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        resolved
    }

    #[test]
    fn substitutes_generic_parameters() {
        let map = [("T".to_string(), Type::I32)].into_iter().collect();
        let ty = Type::Array(Box::new(Type::Generic("T".into())));
        assert_eq!(substitute(&ty, &map), Type::Array(Box::new(Type::I32)));
    }

    #[test]
    fn resolves_generic_alias_and_interface_application() {
        let (defs, _) = defs("type Pair<A, B> = [A, B];\ninterface Box<T> { value: T; }");
        // Pair<i32, string> -> [i32, string]
        let pair = Type::Apply {
            name: "Pair".into(),
            args: vec![Type::I32, Type::Str],
        };
        assert_eq!(
            resolve_ok(&defs, &pair),
            Type::Tuple(vec![Type::I32, Type::Str])
        );
        // Box<string> -> { value: string }
        let boxed = Type::Apply {
            name: "Box".into(),
            args: vec![Type::Str],
        };
        let Type::Object(fields) = resolve_ok(&defs, &boxed) else {
            panic!("expected object");
        };
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].name, "value");
        assert_eq!(fields[0].ty, Type::Str);
    }

    #[test]
    fn resolves_keyof_to_a_literal_union() {
        let (defs, _) = defs("interface User { name: string; age: i32; }");
        let keys = resolve_ok(&defs, &Type::KeyOf(Box::new(Type::Named("User".into()))));
        let Type::Union(variants) = keys else {
            panic!("expected union");
        };
        let names: Vec<String> = variants
            .iter()
            .map(|v| match v {
                Type::Lit(expr) => match expr.as_ref() {
                    Expr::StrLit(s) => s.clone(),
                    _ => panic!("expected string literal"),
                },
                _ => panic!("expected literal type"),
            })
            .collect();
        assert_eq!(names, ["name", "age"]);
    }

    #[test]
    fn merges_interface_inheritance() {
        let (defs, _) = defs(
            "interface User { name: string; }\n\
             interface Timestamps { createdAt: i64; }\n\
             interface Admin extends User, Timestamps { role: string; }",
        );
        let mut diags = Vec::new();
        let fields = defs.interface_fields("Admin", &mut diags).unwrap();
        assert!(diags.is_empty(), "unexpected: {diags:?}");
        let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["name", "createdAt", "role"]);
    }

    #[test]
    fn reports_arity_unknown_and_conflict() {
        let (defs, _) = defs(
            "interface Box<T> { value: T; }\n\
             interface A { x: i32; }\n\
             interface B { x: string; }\n\
             interface C extends A, B {}",
        );
        // Wrong arity.
        let mut diags = Vec::new();
        defs.resolve(
            &Type::Apply {
                name: "Box".into(),
                args: vec![Type::I32, Type::Str],
            },
            &mut diags,
        );
        assert!(diags.iter().any(|d| d.code == "generic-arity"));
        // Unknown generic.
        let mut diags = Vec::new();
        defs.resolve(
            &Type::Apply {
                name: "Nope".into(),
                args: vec![Type::I32],
            },
            &mut diags,
        );
        assert!(diags.iter().any(|d| d.code == "generic-unknown-type"));
        // Field conflict across inheritance (A.x: i32 vs B.x: string).
        let mut diags = Vec::new();
        defs.interface_fields("C", &mut diags);
        assert!(diags.iter().any(|d| d.code == "interface-field-conflict"));
    }
}
