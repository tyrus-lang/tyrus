//! Capture analysis and generic type transformation helpers.

use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::ast::StmtKind;

pub(super) fn closure_captures(params: &[Param], body: &[Stmt]) -> HashSet<String> {
    fn expression(expr: &Expr, names: &mut HashSet<String>) {
        match expr.kind() {
            ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => {
                names.insert(name.clone());
            }
            ExprKind::FnCall { callee, args, .. } => {
                names.insert(callee.clone());
                for arg in args {
                    expression(arg, names);
                }
            }
            ExprKind::CallValue { callee, args, .. } => {
                expression(callee, names);
                for arg in args {
                    expression(arg, names);
                }
            }
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    expression(value, names);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                expression(base, names);
                for (_, value) in fields {
                    expression(value, names);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    expression(value, names);
                }
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                expression(object, names)
            }
            ExprKind::IndexAccess { object, index } => {
                expression(object, names);
                expression(index, names);
            }
            ExprKind::BinOp { left, right, .. } => {
                expression(left, names);
                expression(right, names);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    expression(term, names);
                }
            }
            ExprKind::Pipeline { left, right } => {
                expression(left, names);
                expression(right, names);
            }
            ExprKind::Not(value)
            | ExprKind::Neg(value)
            | ExprKind::BitNot(value)
            | ExprKind::Typeof(value)
            | ExprKind::Await(value)
            | ExprKind::Unwrap(value) => expression(value, names),
            ExprKind::TypeAssert { value, .. } => expression(value, names),
            ExprKind::ConstAssert(inner) => expression(inner, names),
            ExprKind::PrefixIncr(value)
            | ExprKind::PrefixDecr(value)
            | ExprKind::PostfixIncr(value)
            | ExprKind::PostfixDecr(value) => expression(value, names),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                expression(cond, names);
                expression(then_expr, names);
                expression(else_expr, names);
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(value, _) = part {
                        expression(value, names);
                    }
                }
            }
            ExprKind::MethodCall { object, args, .. }
            | ExprKind::OptionalMethodCall { object, args, .. } => {
                expression(object, names);
                for arg in args {
                    expression(arg, names);
                }
            }
            ExprKind::NewRegex { pattern, flags } => {
                expression(pattern, names);
                if let Some(flags) = flags {
                    expression(flags, names);
                }
            }
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    expression(initial, names);
                }
            }
            ExprKind::ArrowFn { .. } => {}
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                expression(cond, names);
                statements(then_block, names);
                if let Some(block) = else_block {
                    statements(block, names);
                }
            }
            ExprKind::In { key, object } => {
                expression(key, names);
                expression(object, names);
            }
            ExprKind::Range { start, end, .. } => {
                expression(start, names);
                expression(end, names);
            }
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::Topic => {}
            ExprKind::Spread(inner) => expression(inner, names),
        }
    }
    fn statements(body: &[Stmt], names: &mut HashSet<String>) {
        for statement in body {
            match statement.kind() {
                StmtKind::VarDecl { value, .. } => {
                    if let Some(value) = value {
                        expression(value, names);
                    }
                }
                StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value))
                | StmtKind::Expr(value) => expression(value, names),
                StmtKind::IndexAssign { name, index, value } => {
                    names.insert(name.clone());
                    expression(index, names);
                    expression(value, names);
                }
                StmtKind::FieldAssign { object, value, .. } => {
                    expression(object, names);
                    expression(value, names);
                }
                StmtKind::While { cond, body } => {
                    expression(cond, names);
                    statements(body, names);
                }
                StmtKind::DoWhile { body, cond } => {
                    statements(body, names);
                    expression(cond, names);
                }
                StmtKind::For {
                    init,
                    cond,
                    update,
                    body,
                } => {
                    statements(std::slice::from_ref(init), names);
                    expression(cond, names);
                    statements(std::slice::from_ref(update), names);
                    statements(body, names);
                }
                StmtKind::ForOf { iterable, body, .. } => {
                    expression(iterable, names);
                    statements(body, names);
                }
                StmtKind::ForIn { object, body, .. } => {
                    expression(object, names);
                    statements(body, names);
                }
                StmtKind::Return(None) => {}
                StmtKind::Break | StmtKind::Continue => {}
                StmtKind::ArrayDestructure {
                    bindings, value, ..
                }
                | StmtKind::ObjectDestructure {
                    bindings, value, ..
                } => {
                    for binding in bindings {
                        names.insert(binding.name.clone());
                    }
                    expression(value, names);
                }
                StmtKind::Switch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
                    expression(expr, names);
                    for case in cases {
                        expression(&case.value, names);
                        statements(&case.body, names);
                    }
                    if let Some(body) = default {
                        statements(body, names);
                    }
                }
                StmtKind::Match {
                    expr,
                    arms,
                    default,
                } => {
                    expression(expr, names);
                    for arm in arms {
                        statements(&arm.body, names);
                        if let Some(guard) = &arm.guard {
                            expression(guard, names);
                        }
                    }
                    if let Some(body) = default {
                        statements(body, names);
                    }
                }
                StmtKind::Throw(expr) => {
                    expression(expr, names);
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    statements(try_body, names);
                    statements(catch_body, names);
                    if let Some(body) = finally_body {
                        statements(body, names);
                    }
                }
            }
        }
    }
    let mut names = HashSet::new();
    statements(body, &mut names);
    for parameter in params {
        for name in parameter.pattern.binding_names() {
            names.remove(name);
        }
    }
    for statement in body {
        match statement.kind() {
            StmtKind::VarDecl { name, .. } => {
                names.remove(name);
            }
            StmtKind::ArrayDestructure { bindings, .. }
            | StmtKind::ObjectDestructure { bindings, .. } => {
                for binding in bindings {
                    names.remove(&binding.name);
                }
            }
            _ => {}
        }
    }
    names
}

pub(super) fn transparent_codegen_type(ty: &Type) -> &Type {
    match ty {
        Type::Infer => ty,
        Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner) => {
            transparent_codegen_type(inner)
        }
        _ => ty,
    }
}

/// Whether a type is one of the `tyrus:algorithm` native handle types.
pub(super) fn is_algorithm_value_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::BinaryHeap(_)
            | Type::BinomialHeap(_)
            | Type::UnionFind(_)
            | Type::Counter(_)
            | Type::Deque(_)
            | Type::FenwickTree
            | Type::SegmentTree
            | Type::SparseTable
            | Type::SegmentTreeLazy
            | Type::BitSet
            | Type::Trie
            | Type::BloomFilter
            | Type::SuffixTree
            | Type::Lca
            | Type::Hld
            | Type::Centroid
            | Type::LinkedList(_)
            | Type::DoubleLinkedList(_)
            | Type::AvlTree(_)
            | Type::RedBlackTree(_)
            | Type::SplayTree(_)
            | Type::Treap(_)
            | Type::SortedSet(_)
            | Type::SkipList(_)
            | Type::SortedMap(_, _)
            | Type::Graph(_, _)
    )
}

/// Public compile function called by main.rs
pub(super) fn substitute_type(ty: &Type, substitutions: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Generic(name) => substitutions
            .get(name)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        Type::Array(inner) => Type::Array(Box::new(substitute_type(inner, substitutions))),
        Type::Map(key, value) => Type::Map(
            Box::new(substitute_type(key, substitutions)),
            Box::new(substitute_type(value, substitutions)),
        ),
        Type::Set(value) => Type::Set(Box::new(substitute_type(value, substitutions))),
        Type::BinaryHeap(value) => {
            Type::BinaryHeap(Box::new(substitute_type(value, substitutions)))
        }
        Type::BinomialHeap(value) => {
            Type::BinomialHeap(Box::new(substitute_type(value, substitutions)))
        }
        Type::UnionFind(value) => Type::UnionFind(Box::new(substitute_type(value, substitutions))),
        Type::Counter(value) => Type::Counter(Box::new(substitute_type(value, substitutions))),
        Type::Deque(value) => Type::Deque(Box::new(substitute_type(value, substitutions))),
        Type::LinkedList(value) => {
            Type::LinkedList(Box::new(substitute_type(value, substitutions)))
        }
        Type::DoubleLinkedList(value) => {
            Type::DoubleLinkedList(Box::new(substitute_type(value, substitutions)))
        }
        Type::AvlTree(value) => Type::AvlTree(Box::new(substitute_type(value, substitutions))),
        Type::RedBlackTree(value) => {
            Type::RedBlackTree(Box::new(substitute_type(value, substitutions)))
        }
        Type::SplayTree(value) => Type::SplayTree(Box::new(substitute_type(value, substitutions))),
        Type::Treap(value) => Type::Treap(Box::new(substitute_type(value, substitutions))),
        Type::SortedSet(value) => Type::SortedSet(Box::new(substitute_type(value, substitutions))),
        Type::SkipList(value) => Type::SkipList(Box::new(substitute_type(value, substitutions))),
        Type::SortedMap(key, value) => Type::SortedMap(
            Box::new(substitute_type(key, substitutions)),
            Box::new(substitute_type(value, substitutions)),
        ),
        Type::Graph(node, weight) => Type::Graph(
            Box::new(substitute_type(node, substitutions)),
            Box::new(substitute_type(weight, substitutions)),
        ),
        Type::Tuple(elements) => Type::Tuple(
            elements
                .iter()
                .map(|element| substitute_type(element, substitutions))
                .collect(),
        ),
        Type::Ref(inner) => Type::Ref(Box::new(substitute_type(inner, substitutions))),
        Type::MutRef(inner) => Type::MutRef(Box::new(substitute_type(inner, substitutions))),
        Type::Optional(inner) => Type::Optional(Box::new(substitute_type(inner, substitutions))),
        Type::Function { params, ret } => Type::Function {
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        Type::GenericFunction {
            type_params,
            params,
            ret,
        } => Type::GenericFunction {
            type_params: type_params.clone(),
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        _ => ty.clone(),
    }
}

pub(super) fn infer_codegen_generics(
    expected: &Type,
    actual: &Type,
    substitutions: &mut HashMap<String, Type>,
) -> Result<(), String> {
    match (expected, actual) {
        (Type::Generic(name), actual) => match substitutions.get(name) {
            Some(existing) if existing != actual => Err(format!(
                "error: conflicting inferred types `{existing}` and `{actual}` for `{name}`"
            )),
            Some(_) => Ok(()),
            None => {
                substitutions.insert(name.clone(), actual.clone());
                Ok(())
            }
        },
        (Type::Array(expected), Type::Array(actual))
        | (Type::Ref(expected), Type::Ref(actual))
        | (Type::MutRef(expected), Type::MutRef(actual))
        | (Type::Optional(expected), Type::Optional(actual)) => {
            infer_codegen_generics(expected, actual, substitutions)
        }
        (Type::Tuple(expected), Type::Tuple(actual)) if expected.len() == actual.len() => expected
            .iter()
            .zip(actual)
            .try_for_each(|(expected, actual)| {
                infer_codegen_generics(expected, actual, substitutions)
            }),
        (
            Type::Function {
                params: expected_params,
                ret: expected_ret,
            },
            Type::Function {
                params: actual_params,
                ret: actual_ret,
            },
        ) => {
            for (expected, actual) in expected_params.iter().zip(actual_params) {
                infer_codegen_generics(expected, actual, substitutions)?;
            }
            infer_codegen_generics(expected_ret, actual_ret, substitutions)
        }
        _ => Ok(()),
    }
}

pub(super) fn mangle_type(ty: &Type) -> String {
    match ty {
        Type::Infer => "inferred".to_string(),
        Type::I8 => "i8".to_string(),
        Type::I16 => "i16".to_string(),
        Type::I32 => "i32".to_string(),
        Type::I64 => "i64".to_string(),
        Type::I128 => "i128".to_string(),
        Type::Isize => "isize".to_string(),
        Type::U8 => "u8".to_string(),
        Type::U16 => "u16".to_string(),
        Type::U32 => "u32".to_string(),
        Type::U64 => "u64".to_string(),
        Type::U128 => "u128".to_string(),
        Type::Usize => "usize".to_string(),
        Type::F32 => "f32".to_string(),
        Type::F64 => "f64".to_string(),
        Type::F128 => "f128".to_string(),
        Type::Bool => "bool".to_string(),
        Type::Char => "char".to_string(),
        Type::Regex => "regexp".to_string(),
        Type::Str => "string".to_string(),
        Type::Void => "void".to_string(),
        Type::Named(name) | Type::Generic(name) => name
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character
                } else {
                    '_'
                }
            })
            .collect(),
        Type::Array(inner) => format!("array_{}", mangle_type(inner)),
        Type::Map(key, value) => format!("map_{}_to_{}", mangle_type(key), mangle_type(value)),
        Type::Set(value) => format!("set_{}", mangle_type(value)),
        Type::BinaryHeap(value) => format!("binary_heap_{}", mangle_type(value)),
        Type::BinomialHeap(value) => format!("binomial_heap_{}", mangle_type(value)),
        Type::UnionFind(value) => format!("union_find_{}", mangle_type(value)),
        Type::Counter(value) => format!("counter_{}", mangle_type(value)),
        Type::Deque(value) => format!("deque_{}", mangle_type(value)),
        Type::FenwickTree => "fenwick_tree".to_string(),
        Type::SegmentTree => "segment_tree".to_string(),
        Type::SparseTable => "sparse_table".to_string(),
        Type::SegmentTreeLazy => "segment_tree_lazy".to_string(),
        Type::BitSet => "bit_set".to_string(),
        Type::Trie => "trie".to_string(),
        Type::BloomFilter => "bloom_filter".to_string(),
        Type::SuffixTree => "suffix_tree".to_string(),
        Type::Lca => "lca".to_string(),
        Type::Hld => "hld".to_string(),
        Type::Centroid => "centroid".to_string(),
        Type::LinkedList(value) => format!("linked_list_{}", mangle_type(value)),
        Type::DoubleLinkedList(value) => format!("double_linked_list_{}", mangle_type(value)),
        Type::AvlTree(value) => format!("avl_tree_{}", mangle_type(value)),
        Type::RedBlackTree(value) => format!("red_black_tree_{}", mangle_type(value)),
        Type::SplayTree(value) => format!("splay_tree_{}", mangle_type(value)),
        Type::Treap(value) => format!("treap_{}", mangle_type(value)),
        Type::SortedSet(value) => format!("sorted_set_{}", mangle_type(value)),
        Type::SkipList(value) => format!("skip_list_{}", mangle_type(value)),
        Type::SortedMap(key, value) => {
            format!("sorted_map_{}_{}", mangle_type(key), mangle_type(value))
        }
        Type::Graph(node, weight) => {
            format!("graph_{}_{}", mangle_type(node), mangle_type(weight))
        }
        Type::Range(element) => format!("range_{}", mangle_type(element)),
        Type::Tuple(elements) => format!(
            "tuple_{}",
            elements
                .iter()
                .map(mangle_type)
                .collect::<Vec<_>>()
                .join("_")
        ),
        Type::Readonly(inner) => format!("readonly_{}", mangle_type(inner)),
        Type::Ref(inner) => format!("ref_{}", mangle_type(inner)),
        Type::MutRef(inner) => format!("mut_ref_{}", mangle_type(inner)),
        Type::Optional(inner) => format!("optional_{}", mangle_type(inner)),
        Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => format!(
            "fn_{}_to_{}",
            params.iter().map(mangle_type).collect::<Vec<_>>().join("_"),
            mangle_type(ret)
        ),
        Type::Object(_) => "object".to_string(),
        Type::Union(variants) => format!(
            "union_{}",
            variants
                .iter()
                .map(mangle_type)
                .collect::<Vec<_>>()
                .join("_or_")
        ),
        Type::Unknown => "unknown".to_string(),
        Type::Never => "never".to_string(),
        Type::Lit(expr) => {
            let ut = match expr.as_ref().kind() {
                ExprKind::StrLit(_) => Type::Str,
                ExprKind::RegexLit { .. } => Type::Regex,
                ExprKind::IntLit(_) => Type::I32,
                ExprKind::UIntLit(_) => Type::U128,
                ExprKind::FloatLit(_) => Type::F64,
                ExprKind::BoolLit(_) => Type::Bool,
                _ => Type::Never,
            };
            format!("lit_{}", mangle_type(&ut))
        }
        Type::TypeQuery(expr) => format!("typeof_{}", expr_display(expr)),
        Type::Apply { name, args } => {
            let args = args.iter().map(mangle_type).collect::<Vec<_>>().join("_");
            format!("{name}_of_{args}")
        }
        Type::KeyOf(inner) => format!("keyof_{}", mangle_type(inner)),
        Type::Conditional { .. } => "conditional".to_string(),
        Type::InferVar(name) => format!("infer_{name}"),
    }
}

pub(super) fn field_storage_type(field: &Field) -> Type {
    if field.optional && !matches!(field.ty, Type::Optional(_)) {
        Type::Optional(Box::new(field.ty.clone()))
    } else {
        field.ty.clone()
    }
}

pub(super) fn is_integer_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::I128
            | Type::Isize
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::U128
            | Type::Usize
    )
}

pub(super) fn is_unsigned_int_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize
    )
}

pub(super) fn is_float_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::F32 | Type::F64 | Type::F128
    )
}

pub(super) fn numeric_constant_type(type_name: &str, field: &str) -> Option<Type> {
    if !matches!(field, "MIN" | "MAX") {
        return None;
    }
    match type_name {
        "i8" => Some(Type::I8),
        "i16" => Some(Type::I16),
        "i32" => Some(Type::I32),
        "i64" => Some(Type::I64),
        "i128" => Some(Type::I128),
        "u8" => Some(Type::U8),
        "u16" => Some(Type::U16),
        "u32" => Some(Type::U32),
        "u64" => Some(Type::U64),
        "u128" => Some(Type::U128),
        "f32" => Some(Type::F32),
        "f64" => Some(Type::F64),
        "f128" => Some(Type::F128),
        _ => None,
    }
}

pub(super) fn is_functional_array_method(method: &str) -> bool {
    matches!(
        method,
        "map"
            | "filter"
            | "some"
            | "every"
            | "find"
            | "findLast"
            | "findIndex"
            | "findLastIndex"
            | "forEach"
            | "reduce"
            | "reduceRight"
            | "sort"
            | "toSorted"
            | "flat"
            | "flatMap"
    )
}
