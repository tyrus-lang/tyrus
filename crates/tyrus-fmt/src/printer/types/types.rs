use super::*;

impl Printer {
    pub(super) fn print_type(&mut self, ty: &Type) {
        match ty {
            Type::Infer => {}
            Type::I8 => self.push("i8"),
            Type::I16 => self.push("i16"),
            Type::I32 => self.push("i32"),
            Type::I64 => self.push("i64"),
            Type::I128 => self.push("i128"),
            Type::Isize => self.push("isize"),
            Type::U8 => self.push("u8"),
            Type::U16 => self.push("u16"),
            Type::U32 => self.push("u32"),
            Type::U64 => self.push("u64"),
            Type::U128 => self.push("u128"),
            Type::Usize => self.push("usize"),
            Type::F32 => self.push("f32"),
            Type::F64 => self.push("f64"),
            Type::F128 => self.push("f128"),
            Type::Decimal => self.push("decimal"),
            Type::Bool => self.push("boolean"),
            Type::Char => self.push("char"),
            Type::Regex => self.push("Regex"),
            Type::Str => self.push("string"),
            Type::Void => self.push("void"),
            Type::Named(name) | Type::Generic(name) => self.push(name),
            Type::Array(element) => {
                self.print_type_operand(element, reads_past_a_suffix);
                self.push("[]");
            }
            Type::Tuple(elements) => {
                self.push("[");
                for (index, element) in elements.iter().enumerate() {
                    if index > 0 {
                        self.push(", ");
                    }
                    self.print_type(element);
                }
                self.push("]");
            }
            Type::Readonly(inner) => {
                self.push("readonly ");
                self.print_type(inner);
            }
            Type::Ref(t) => {
                self.push("&");
                self.print_type(t);
            }
            Type::MutRef(t) => {
                self.push("&mut ");
                self.print_type(t);
            }
            Type::Optional(t) => {
                self.print_type_operand(t, reads_past_a_suffix);
                self.push("?");
            }
            Type::Result { success, error } => {
                self.push("Result<");
                self.print_type(success);
                self.push(", ");
                self.print_type(error);
                self.push(">");
            }
            Type::Throws { function, effects } => {
                self.print_type(function);
                self.push(" throws ");
                for (index, effect) in effects.iter().enumerate() {
                    if index > 0 {
                        self.push(" | ");
                    }
                    self.print_type(effect);
                }
            }
            Type::Function { params, ret } => {
                self.push("(");
                let mut first = true;
                for param in params {
                    if !first {
                        self.push(", ");
                    }
                    first = false;
                    self.print_type(param);
                }
                self.push(") => ");
                self.print_type(ret);
            }
            Type::Object(fields) => {
                self.push("{ ");
                let mut first = true;
                for field in fields {
                    if !first {
                        self.push("; ");
                    }
                    first = false;
                    for decorator in &field.decorators {
                        self.print_decorator(decorator);
                        self.push(" ");
                    }
                    self.push(&field.name);
                    if field.optional {
                        self.push("?");
                    }
                    self.push(": ");
                    self.print_type(&field.ty);
                }
                self.push(" }");
            }
            Type::Union(variants) => {
                let mut first = true;
                for variant in variants {
                    if !first {
                        self.push(" | ");
                    }
                    first = false;
                    self.print_type_operand(variant, reads_to_the_end);
                }
            }
            Type::GenericFunction {
                type_params,
                params,
                ret,
            } => {
                self.print_type_params_list(type_params);
                self.push("(");
                let mut first = true;
                for param in params {
                    if !first {
                        self.push(", ");
                    }
                    first = false;
                    self.print_type(param);
                }
                self.push(") => ");
                self.print_type(ret);
            }
            Type::Unknown => self.push("unknown"),
            Type::Never => self.push("never"),
            Type::Lit(expr) => self.push(&lit_display(expr)),
            Type::TypeQuery(expr) => {
                self.push("typeof ");
                self.print_expr(expr);
            }
            Type::Apply { name, args } => {
                self.push(name);
                self.push("<");
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        self.push(", ");
                    }
                    self.print_type(arg);
                }
                self.push(">");
            }
            Type::KeyOf(inner) => {
                self.push("keyof ");
                self.print_type(inner);
            }
            Type::Conditional {
                check,
                bound,
                then,
                otherwise,
            } => {
                self.print_type_operand(check, reads_to_the_end);
                self.push(" extends ");
                self.print_type_operand(bound, |bound| matches!(bound, Type::Optional(_)));
                self.push(" ? ");
                self.print_type(then);
                self.push(" : ");
                self.print_type(otherwise);
            }
            Type::InferVar(name) => {
                self.push("infer ");
                self.push(name);
            }
            Type::Map(key, value) => {
                self.push("Record<");
                self.print_type(key);
                self.push(", ");
                self.print_type(value);
                self.push(">");
            }
            Type::Set(value) => {
                self.push("Set<");
                self.print_type(value);
                self.push(">");
            }
            Type::BinaryHeap(value) => {
                self.push("BinaryHeap<");
                self.print_type(value);
                self.push(">");
            }
            Type::BinomialHeap(value) => {
                self.push("BinomialHeap<");
                self.print_type(value);
                self.push(">");
            }
            Type::UnionFind(value) => {
                self.push("UnionFind<");
                self.print_type(value);
                self.push(">");
            }
            Type::Counter(value) => {
                self.push("Counter<");
                self.print_type(value);
                self.push(">");
            }
            Type::Deque(value) => {
                self.push("Deque<");
                self.print_type(value);
                self.push(">");
            }
            Type::FenwickTree => {
                self.push("FenwickTree");
            }
            Type::BubbleSort => {
                self.push("BubbleSort");
            }
            Type::SegmentTree => {
                self.push("SegmentTree");
            }
            Type::SparseTable => {
                self.push("SparseTable");
            }
            Type::SegmentTreeLazy => {
                self.push("SegmentTreeLazy");
            }
            Type::BitSet => {
                self.push("BitSet");
            }
            Type::Trie => {
                self.push("Trie");
            }
            Type::SuffixTree => {
                self.push("SuffixTree");
            }
            Type::Lca => {
                self.push("Lca");
            }
            Type::Hld => {
                self.push("Hld");
            }
            Type::Centroid => {
                self.push("Centroid");
            }
            Type::BloomFilter => {
                self.push("BloomFilter");
            }
            Type::LinkedList(value) => {
                self.push("LinkedList<");
                self.print_type(value);
                self.push(">");
            }
            Type::DoubleLinkedList(value) => {
                self.push("DoubleLinkedList<");
                self.print_type(value);
                self.push(">");
            }
            Type::AvlTree(value) => {
                self.push("AvlTree<");
                self.print_type(value);
                self.push(">");
            }
            Type::RedBlackTree(value) => {
                self.push("RedBlackTree<");
                self.print_type(value);
                self.push(">");
            }
            Type::SplayTree(value) => {
                self.push("SplayTree<");
                self.print_type(value);
                self.push(">");
            }
            Type::Treap(value) => {
                self.push("Treap<");
                self.print_type(value);
                self.push(">");
            }
            Type::SortedSet(value) => {
                self.push("SortedSet<");
                self.print_type(value);
                self.push(">");
            }
            Type::SkipList(value) => {
                self.push("SkipList<");
                self.print_type(value);
                self.push(">");
            }
            Type::SortedMap(key, value) => {
                self.push("SortedMap<");
                self.print_type(key);
                self.push(", ");
                self.print_type(value);
                self.push(">");
            }
            Type::Graph(node, weight) => {
                self.push("Graph<");
                self.print_type(node);
                self.push(", ");
                self.print_type(weight);
                self.push(">");
            }
            Type::Range(element) => {
                self.push("Range<");
                self.print_type(element);
                self.push(">");
            }
        }
    }

    fn print_type_operand(&mut self, ty: &Type, needs_group: fn(&Type) -> bool) {
        let grouped = needs_group(ty);
        if grouped {
            self.push("(");
        }
        self.print_type(ty);
        if grouped {
            self.push(")");
        }
    }

    /// The result type of a function written with `=>`, where a function type
    /// would take that arrow as its own.
    pub(super) fn print_arrow_result(&mut self, ty: &Type) {
        if !matches!(ty, Type::Infer) {
            self.push(": ");
            self.print_type_operand(ty, |ty| {
                matches!(
                    ty,
                    Type::Function { .. } | Type::GenericFunction { .. } | Type::Throws { .. }
                )
            });
        }
    }
}

/// A type whose last part goes on reading what is written after it.
fn reads_to_the_end(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Function { .. }
            | Type::GenericFunction { .. }
            | Type::Throws { .. }
            | Type::Conditional { .. }
            | Type::Readonly(_)
            | Type::Ref(_)
            | Type::MutRef(_)
            | Type::KeyOf(_)
    )
}

/// A type that a `[]` or a `?` right after it would only apply to the end of.
fn reads_past_a_suffix(ty: &Type) -> bool {
    reads_to_the_end(ty) || matches!(ty, Type::Union(_))
}
