use super::*;

impl TypeChecker {
    pub(super) fn validate_native_promise_name_conflicts(&mut self, program: &Program) {
        for import in &program.imports {
            for specifier in &import.specifiers {
                if specifier.local == "Promise" {
                    self.error_on_declaration(
                        "E3049",
                        "`Promise<T>` is a native async result type and cannot be imported or aliased by user code".to_string(),
                        Some("Promise"),
                    );
                }
                let from_task =
                    |name: &str| import.source == "tyrus:task" && specifier.imported == name;
                if specifier.local == "JoinHandle" && !from_task("JoinHandle") {
                    self.error_on_declaration(
                        "E3042",
                        "`JoinHandle<T>` is a native task handle type returned by `spawn`; import it only from `tyrus:task` and without an alias".to_string(),
                        Some("JoinHandle"),
                    );
                }
                if matches!(specifier.local.as_str(), "Sender" | "Receiver")
                    && !from_task(&specifier.local)
                {
                    self.error_on_declaration(
                        "E3040",
                        format!(
                            "`{0}<T>` is a native channel endpoint type returned by `channel`; import it only from `tyrus:task` and without an alias",
                            specifier.local
                        ),
                        Some(&specifier.local),
                    );
                }
                if specifier.local == "Mutex"
                    && !(import.source == "tyrus:task" && specifier.imported == "Mutex")
                {
                    self.error_on_declaration(
                        "E3044",
                        "`Mutex<T>` is a native mutual-exclusion type and cannot be imported or aliased by user code".to_string(),
                        Some("Mutex"),
                    );
                }
                if specifier.local == "MutexGuard" {
                    self.error_on_declaration(
                        "E3044",
                        "`MutexGuard<T>` is a native lock guard type returned by `Mutex<T>.lock()`/`.tryLock()` and cannot be imported or aliased by user code".to_string(),
                        Some("MutexGuard"),
                    );
                }
                if specifier.local == "RwLock"
                    && !(import.source == "tyrus:task" && specifier.imported == "RwLock")
                {
                    self.error_on_declaration(
                        "E3046",
                        "`RwLock<T>` is a native reader-writer lock type and cannot be imported or aliased by user code".to_string(),
                        Some("RwLock"),
                    );
                }
                if matches!(specifier.local.as_str(), "RwReadGuard" | "RwWriteGuard") {
                    self.error_on_declaration(
                        "E3046",
                        format!(
                            "`{}<T>` is a native lock guard type returned by `RwLock<T>.read()`/`.write()`/`.tryRead()`/`.tryWrite()` and cannot be imported or aliased by user code",
                            specifier.local
                        ),
                        Some(&specifier.local),
                    );
                }
                if specifier.local == "Semaphore"
                    && !(import.source == "tyrus:task" && specifier.imported == "Semaphore")
                {
                    self.error_on_declaration(
                        "E3047",
                        "`Semaphore` is a native concurrency limiter type and cannot be imported or aliased by user code".to_string(),
                        Some("Semaphore"),
                    );
                }
                if specifier.local == "SemaphorePermit" {
                    self.error_on_declaration(
                        "E3047",
                        "`SemaphorePermit` is a native permit type returned by `Semaphore.acquire()`/`.tryAcquire()` and cannot be imported or aliased by user code".to_string(),
                        Some("SemaphorePermit"),
                    );
                }
                if matches!(specifier.local.as_str(), "Error" | "AggregateError") {
                    self.error_on_declaration(
                        "E3009",
                        format!(
                            "`{}` is a native asynchronous error type and cannot be imported or aliased by user code",
                            specifier.local
                        ),
                        Some(&specifier.local),
                    );
                }
            }
        }
        for item in &program.items {
            self.item_span = Some(item.span());
            let name = match item {
                Item::InterfaceDecl { name, .. }
                | Item::TypeAlias { name, .. }
                | Item::EnumDecl { name, .. }
                | Item::FnDecl { name, .. } => Some(name),
                Item::Stmt(Stmt {
                    kind: StmtKind::VarDecl { name, .. },
                    ..
                }) => Some(name),
                _ => None,
            };
            if name.is_some_and(|name| name == "Promise") {
                self.error_on_declaration(
                    "E3049",
                    "`Promise<T>` is a native async result type and cannot be redeclared by user code".to_string(),
                    Some("Promise"),
                );
            }
            if name.is_some_and(|name| name == "JoinHandle") {
                self.error_on_declaration(
                    "E3042",
                    "`JoinHandle<T>` is a native task handle type returned by `spawn` and cannot be redeclared by user code".to_string(),
                    Some("JoinHandle"),
                );
            }
            if let Some(name @ ("Sender" | "Receiver")) = name.map(String::as_str) {
                self.error_on_declaration(
                    "E3040",
                    format!(
                        "`{name}<T>` is a native channel endpoint type returned by `channel` and cannot be redeclared by user code"
                    ),
                    Some(name),
                );
            }
            if name.is_some_and(|name| name == "Mutex") {
                self.error_on_declaration(
                    "E3044",
                    "`Mutex<T>` is a native mutual-exclusion type and cannot be redeclared by user code".to_string(),
                    Some("Mutex"),
                );
            }
            if name.is_some_and(|name| name == "MutexGuard") {
                self.error_on_declaration(
                    "E3044",
                    "`MutexGuard<T>` is a native lock guard type returned by `Mutex<T>.lock()`/`.tryLock()` and cannot be redeclared by user code".to_string(),
                    Some("MutexGuard"),
                );
            }
            if name.is_some_and(|name| name == "RwLock") {
                self.error_on_declaration(
                    "E3046",
                    "`RwLock<T>` is a native reader-writer lock type and cannot be redeclared by user code".to_string(),
                    Some("RwLock"),
                );
            }
            if let Some(name @ ("RwReadGuard" | "RwWriteGuard")) = name.map(String::as_str) {
                self.error_on_declaration(
                    "E3046",
                    format!(
                        "`{name}<T>` is a native lock guard type returned by `RwLock<T>.read()`/`.write()`/`.tryRead()`/`.tryWrite()` and cannot be redeclared by user code"
                    ),
                    Some(name),
                );
            }
            if name.is_some_and(|name| name == "Semaphore") {
                self.error_on_declaration(
                    "E3047",
                    "`Semaphore` is a native concurrency limiter type and cannot be redeclared by user code".to_string(),
                    Some("Semaphore"),
                );
            }
            if name.is_some_and(|name| name == "SemaphorePermit") {
                self.error_on_declaration(
                    "E3047",
                    "`SemaphorePermit` is a native permit type returned by `Semaphore.acquire()`/`.tryAcquire()` and cannot be redeclared by user code".to_string(),
                    Some("SemaphorePermit"),
                );
            }
            if let Some(name @ ("Error" | "AggregateError")) = name.map(String::as_str) {
                self.error_on_declaration(
                    "E3009",
                    format!(
                        "`{name}` is a native asynchronous error type and cannot be redeclared by user code"
                    ),
                    Some(name),
                );
            }
        }
    }

    pub(super) fn check_async_codegen_boundaries(
        &mut self,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) {
        if let Some(payload) = promise_payload(ret_type) {
            let payload = self.resolve_type_annotation(payload);
            if !self.async_codegen_payload_supported(&payload) {
                self.error(
                    "E3007",
                    format!(
                        "async return payload `{payload}` does not have ownership-safe cleanup yet"
                    ),
                    Some(&payload.to_string()),
                );
            }
        }
        for param in params {
            let name = param
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("parameter");
            let ty = self.resolve_type_annotation(&param.ty);
            let supported_form = match &param.pattern {
                ParamPattern::Name(_) if param.rest => {
                    matches!(&ty, Type::Array(element) if element.is_copy() || self.async_owned_value_supported(element))
                }
                ParamPattern::Name(_) => {
                    !param.optional
                        || param.default_value.is_some()
                        || ty.is_copy()
                        || async_http_reply_handle(&ty)
                        || self.async_owned_value_supported(&ty)
                }
                ParamPattern::Array(_) => {
                    matches!(&ty, Type::Array(element) if element.is_copy() || self.async_owned_value_supported(element))
                }
                ParamPattern::Object(_) => self.async_frame_object(&ty),
            };
            if !supported_form {
                self.error_at_with_subject(
                    "E3086",
                    format!(
                        "async parameter `{name}` requires owned argument-frame lowering that is not implemented yet"
                    ),
                    param.span,
                    name.to_string(),
                );
            } else if !ty.is_copy()
                && !async_promise_handle(&ty)
                && !async_http_reply_handle(&ty)
                && !self.async_owned_value_supported(&ty)
            {
                self.error_at_with_subject(
                    "E3087",
                    format!(
                        "async parameter `{name}` of type `{ty}` does not have ownership-safe frame cleanup yet"
                    ),
                    param.span,
                    name.to_string(),
                );
            }
        }
        for statement in body {
            if let Some(span) = first_await_in_onfail_handler(statement) {
                self.error_at_with_help(
                    "E3002",
                    "this `await` inside an `onfail` handler requires continuation lowering that is not implemented yet"
                        .to_string(),
                    span,
                    vec!["keep the handler synchronous, and return the error so the caller can run the asynchronous recovery".to_string()],
                );
                continue;
            }
            if async_statement_await_is_lowerable(statement) {
                continue;
            }
            if self.async_for_of_await_is_lowerable(statement) {
                continue;
            }
            if self.async_nested_copy_await_is_lowerable(statement) {
                continue;
            }
            if self.async_loop_condition_await_is_lowerable(statement) {
                continue;
            }
            if let Some(span) = async_loop_guard_before_await(statement) {
                self.error_at(
                    "E3010",
                    "this `await` runs after a short-circuiting guard, so the loop condition cannot be lowered as a single suspension"
                        .to_string(),
                    span,
                );
                continue;
            }
            if let Some(span) = first_unlowerable_await_in_statement(statement) {
                let help = if matches!(statement.kind(), StmtKind::TryCatch { .. })
                    && statement_awaits_inside_a_loop(statement)
                {
                    vec![
                        "move the `try` inside the loop, around the `await` itself; note that this changes the behaviour, since a failure then ends one iteration instead of the loop".to_string(),
                        "or move the loop into a function of its own and `try` around the call to it, which keeps a failure ending the whole loop".to_string(),
                    ]
                } else {
                    vec![
                        "bind the awaited value on a statement of its own, as in `const value = await ...;`, and use `value` where the `await` was; note that this runs the `await` before anything the expression evaluated ahead of it".to_string(),
                    ]
                };
                self.error_at_with_help(
                    "E3002",
                    "this `await` position requires continuation lowering that is not implemented yet"
                        .to_string(),
                    span,
                    help,
                );
            }
        }
        let Some(last_await_index) = body.iter().rposition(|statement| {
            async_statement_await_is_lowerable(statement)
                && first_await_in_statement(statement).is_some()
        }) else {
            return;
        };
        for statement in &body[..=last_await_index] {
            let StmtKind::VarDecl { name, value, .. } = statement.kind() else {
                continue;
            };
            let Some(ty) = self.lookup(name).and_then(|symbol| match &symbol.ty {
                ValueType::Known(ty) => Some(ty.clone()),
                _ => None,
            }) else {
                continue;
            };
            // The frame keeps a value of its own, whatever produced it: what the
            // initializer made is taken over, what it read is copied.
            let digest_stream = matches!(&ty, Type::Named(type_name) if type_name == "DigestStream")
                && value
                    .as_ref()
                    .is_some_and(|value| matches!(value.kind(), ExprKind::MethodCall { .. }));
            if !ty.is_copy()
                && !async_promise_handle(&ty)
                && !crate::native_handles::is_handle_type(&ty)
                && !crate::native_handles::is_single_owner_collection(&ty)
                && !self.async_owned_value_supported(&ty)
                && !digest_stream
            {
                // A hidden local only carries an awaited value to the next
                // statement; code generation knows the layout of every native
                // interface, so it needs no import of its own.
                if (crate::await_hoist::is_hoisted_await_name(name)
                    || crate::await_hoist::is_hoisted_iterable_name(name))
                    && self.unimported_native_element(&ty).is_some()
                {
                    continue;
                }
                if let Some((type_name, module)) = self.unimported_native_element(&ty) {
                    self.error_at_with_subject(
                        "E0412",
                        format!("cannot find type `{type_name}` in this scope"),
                        statement.span,
                        name.clone(),
                    );
                    if let Some(last) = self.diagnostics.last_mut() {
                        last.help = vec![format!(
                            "`{name}` has type `{ty}`, and `{type_name}` is exported by `{module}`; add `import {{ {type_name} }} from \"{module}\";`"
                        )];
                    }
                    continue;
                }
                let local_kind = if matches!(ty, Type::Object(_))
                    || matches!(&ty, Type::Named(type_name) if self.interfaces.contains_key(type_name))
                {
                    "object local"
                } else {
                    "local"
                };
                // A type that did not resolve comes from an error already
                // reported on the initializer; blaming the frame would point
                // at the wrong cause.
                if matches!(ty, Type::Unknown) {
                    continue;
                }
                if crate::await_hoist::is_hoisted_iterable_name(name) {
                    self.error_at(
                        "E3088",
                        format!(
                            "the array this loop iterates has type `{ty}`, which requires owned frame storage that is not implemented yet"
                        ),
                        statement.span,
                    );
                    continue;
                }
                if crate::await_hoist::is_hoisted_await_name(name) {
                    self.error_at(
                        "E3088",
                        format!(
                            "the result of this `await` has type `{ty}`, which requires owned frame storage that is not implemented yet"
                        ),
                        statement.span,
                    );
                    continue;
                }
                self.error_at_with_subject(
                    "E3088",
                    format!(
                        "async {local_kind} `{name}` of type `{ty}` requires owned frame storage that is not implemented yet"
                    ),
                    statement.span,
                    name.clone(),
                );
            }
        }
    }

    pub(super) fn async_loop_condition_await_is_lowerable(&mut self, statement: &Stmt) -> bool {
        let (condition, body) = match statement.kind() {
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => (cond, body),
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                if first_await_in_statement(init).is_some()
                    || first_await_in_statement(update).is_some()
                {
                    return false;
                }
                (cond, body)
            }
            _ => return false,
        };
        if first_await_in_block(body).is_some() {
            return false;
        }
        let awaited = crate::async_shapes::nested_condition_await(condition).or_else(|| {
            crate::async_shapes::guarded_nested_condition_await(condition)
                .map(|(_, _, awaited)| awaited)
        });
        let Some(awaited) = awaited else {
            return false;
        };
        let ExprKind::Await(dependency) = awaited.kind() else {
            return false;
        };
        let ValueType::Known(Type::Apply { name, args }) = self.probe_expr(dependency) else {
            return false;
        };
        name == "Promise" && args.len() == 1 && args[0].is_copy()
    }

    pub(super) fn async_nested_copy_await_is_lowerable(&mut self, statement: &Stmt) -> bool {
        let dependency = match statement.kind() {
            StmtKind::VarDecl { value, .. } => {
                value.as_ref().and_then(first_await_dependency_in_expr)
            }
            StmtKind::Assign { value, .. }
            | StmtKind::Throw(value)
            | StmtKind::Expr(value)
            | StmtKind::ArrayDestructure { value, .. }
            | StmtKind::ObjectDestructure { value, .. } => first_await_dependency_in_expr(value),
            StmtKind::Return(value) => value.as_ref().and_then(first_await_dependency_in_expr),
            _ => None,
        };
        let Some(dependency) = dependency else {
            return false;
        };
        let ValueType::Known(Type::Apply { name, args }) = self.check_expr(dependency) else {
            return false;
        };
        if name != "Promise" || args.len() != 1 {
            return false;
        }
        args[0].is_copy()
            || matches!(
                statement.kind(),
                StmtKind::VarDecl { .. }
                    | StmtKind::Assign {
                        op: AssignOp::Assign,
                        ..
                    }
                    | StmtKind::Expr(_)
                    | StmtKind::Throw(_)
            ) && self.async_owned_value_supported(&args[0])
    }

    pub(super) fn async_for_of_await_is_lowerable(&mut self, statement: &Stmt) -> bool {
        let StmtKind::ForOf { iterable, body, .. } = statement.kind() else {
            return false;
        };
        let ExprKind::Ident(name) = iterable.kind() else {
            return false;
        };
        let copy_array = self.lookup(name).is_some_and(|symbol| {
            matches!(&symbol.ty, ValueType::Known(Type::Array(element)) if element.is_copy())
        });
        copy_array
            && first_await_in_expr(iterable).is_none()
            && async_direct_void_await_block_is_lowerable(body)
    }

    /// An async function keeps its own copy of the maps and sets it receives or
    /// captures, because it can outlive the caller. A write would land in that
    /// copy and nobody could read it.
    pub(super) fn refuse_write_to_async_copy(&mut self, object: &Expr, method: &str) {
        if !matches!(method, "set" | "getOrInsert" | "delete" | "add" | "clear")
            || self.async_function_stack.last() != Some(&true)
        {
            return;
        }
        let Some(root) = crate::ast::place_root_ident(object) else {
            return;
        };
        let Some(symbol) = self.lookup(root) else {
            return;
        };
        if matches!(
            symbol.ty,
            ValueType::Known(Type::Ref(_) | Type::MutRef(_)) | ValueType::Unknown
        ) {
            return;
        }
        let parameter = matches!(symbol.kind, SymbolKind::Parameter);
        let captured = self
            .declaration_fn_depth(root)
            .is_some_and(|depth| depth > 0 && depth < self.fn_depth);
        if !parameter && !captured {
            return;
        }
        let origin = if captured { "captures" } else { "receives" };
        self.error_at_with_help(
            "E0384",
            format!(
                "cannot call mutating method `{method}` on `{root}`: an async function works on its own copy of what it {origin}"
            ),
            object.span,
            vec![format!(
                "build the new contents in a local of this function and return it, instead of writing to `{root}`"
            )],
        );
    }

    fn is_unit_enum(&self, ty: &Type) -> bool {
        let Type::Named(name) = ty else {
            return false;
        };
        self.enums.get(name).map_or_else(
            || {
                crate::builtin_interfaces::is_builtin_unit_enum(name)
                    || self.foreign_types.get(name).is_some_and(|foreign| {
                        foreign.enum_payloads.as_ref().is_some_and(Vec::is_empty)
                    })
            },
            |resolved| !resolved.is_algebraic,
        )
    }

    pub(super) fn async_frame_object(&mut self, ty: &Type) -> bool {
        self.frame_object_within(ty, &mut Vec::new())
    }

    fn frame_object_within(&mut self, ty: &Type, open: &mut Vec<String>) -> bool {
        let contents = match ty {
            Type::Named(name) => self
                .stored_fields(name)
                .map(|fields| fields.iter().map(field_value_type).collect())
                .or_else(|| self.enum_payload_types(name)),
            Type::Object(fields) => Some(fields.iter().map(field_value_type).collect::<Vec<_>>()),
            _ => None,
        };
        contents.is_some_and(|contents| {
            contents.iter().all(|stored| {
                let stored = self.resolve_type_annotation(stored);
                stored.is_copy() || self.owned_value_supported_within(&stored, open)
            })
        })
    }

    pub(super) fn enum_payload_types(&self, name: &str) -> Option<Vec<Type>> {
        match self.enums.get(name) {
            Some(info) => Some(info.payload_types()),
            None => self.foreign_types.get(name)?.enum_payloads.clone(),
        }
    }

    /// An unimported native interface has no field list here, so the frame
    /// check cannot tell whether it is storable and would blame the frame;
    /// the missing import is the real cause, arrays, optionals and both sides
    /// of a `Result` included.
    fn unimported_native_element(&self, ty: &Type) -> Option<(String, &'static str)> {
        match ty {
            Type::Array(inner) | Type::Optional(inner) => self.unimported_native_element(inner),
            Type::Result { success, error } => self
                .unimported_native_element(success)
                .or_else(|| self.unimported_native_element(error)),
            other => self.unimported_native_interface(other),
        }
    }

    /// What a channel, a `Mutex` or a `RwLock` can hold.
    pub(super) fn is_shareable_payload(&mut self, ty: &Type) -> bool {
        // A router, a server, a process or a watcher belongs to the task that
        // opened it.
        if matches!(ty, Type::Named(name)
            if matches!(name.as_str(), "HttpRouter" | "HttpServer" | "ChildProcess" | "FSWatcher"))
        {
            return false;
        }
        ty.is_copy() || self.async_owned_value_supported(ty)
    }

    pub(super) fn async_owned_value_supported(&mut self, ty: &Type) -> bool {
        self.owned_value_supported_within(ty, &mut Vec::new())
    }

    /// `open` lists the types already being examined. One that reaches itself,
    /// through an array, an optional or a map, is supported when the rest of it
    /// is, so meeting it again answers yes.
    fn owned_value_supported_within(&mut self, ty: &Type, open: &mut Vec<String>) -> bool {
        let ty = self.resolve_type_annotation(ty);
        match &ty {
            Type::Void => true,
            Type::Named(name) if name == "DigestStream" => false,
            Type::Named(_) if self.is_unit_enum(&ty) => true,
            Type::Named(name)
                if matches!(name.as_str(), "TcpStream" | "TcpListener" | "UdpSocket") =>
            {
                true
            }
            Type::Named(name) if name == "Error" => true,
            Type::Named(name) if name == "ObjectId" => true,
            Type::Named(name) if matches!(name.as_str(), "Semaphore" | "SemaphorePermit") => true,
            Type::Named(name)
                if matches!(
                    name.as_str(),
                    "WebSocket" | "HttpClientResponse" | "HttpClientStreamResponse"
                ) =>
            {
                true
            }
            Type::Apply { name, args }
                if matches!(
                    name.as_str(),
                    "Sender"
                        | "Receiver"
                        | "Mutex"
                        | "MutexGuard"
                        | "RwLock"
                        | "RwReadGuard"
                        | "RwWriteGuard"
                        | "ReadableStream"
                        | "WritableStream"
                ) && args.len() == 1 =>
            {
                true
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && args.len() == 2 =>
            {
                true
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "Promise" | "DbPromise") && args.len() == 1 =>
            {
                true
            }
            Type::Lit(_) => true,
            Type::Str => true,
            Type::Array(element) => {
                element.is_copy() || self.owned_value_supported_within(element, open)
            }
            Type::Optional(inner) => {
                inner.is_copy() || self.owned_value_supported_within(inner, open)
            }
            Type::Map(_, value) => {
                value.is_copy() || self.owned_value_supported_within(value, open)
            }
            Type::Set(_) => true,
            Type::Result { success, error } => {
                (matches!(success.as_ref(), Type::Void)
                    || success.is_copy()
                    || self.owned_value_supported_within(success, open))
                    && (error.is_copy() || self.owned_value_supported_within(error, open))
            }
            Type::Union(variants) => variants.iter().all(|variant| {
                variant.is_copy() || self.owned_value_supported_within(variant, open)
            }),
            Type::Tuple(elements) => elements.iter().all(|element| {
                element.is_copy() || self.owned_value_supported_within(element, open)
            }),
            Type::Named(name) if open.contains(name) => true,
            Type::Named(name) => {
                open.push(name.clone());
                let supported = self.frame_object_within(&ty, open);
                open.pop();
                supported
            }
            Type::Object(_) => self.frame_object_within(&ty, open),
            _ => false,
        }
    }

    pub(super) fn async_codegen_payload_supported(&mut self, ty: &Type) -> bool {
        let ty = self.resolve_type_annotation(ty);
        if matches!(ty, Type::Void | Type::Str) || ty.is_copy() {
            return true;
        }
        match &ty {
            Type::Array(_)
            | Type::Optional(_)
            | Type::Result { .. }
            | Type::Union(_)
            | Type::Map(_, _)
            | Type::Set(_)
            | Type::Tuple(_)
            | Type::Named(_)
            | Type::Object(_) => self.async_owned_value_supported(&ty),
            _ => false,
        }
    }

    pub(super) fn refuse_throw_past_awaiting_finally(
        &mut self,
        effect: &Type,
        operation: &str,
        span: Span,
        catching_try: Option<usize>,
    ) {
        let passed_from = catching_try.map_or(0, |index| index + 1);
        let skips_awaiting_finally = self
            .try_finally_suspends
            .iter()
            .zip(self.try_body_suspends.iter())
            .skip(passed_from)
            .any(|(finally_suspends, body_suspends)| *finally_suspends && !*body_suspends);
        if skips_awaiting_finally {
            self.error_at_with_help(
                "E3299",
                format!(
                    "{operation} may throw `{effect}` past a `finally` that awaits in a `try` whose body does not, which would not run"
                ),
                span,
                vec![
                    format!("catch `{effect}` in the `try` whose `finally` awaits, so that `finally` runs after the `catch`"),
                    "or move the `await` out of that `finally`".to_string(),
                ],
            );
        }
    }

    pub(super) fn check_promise_static_method(
        &mut self,
        method: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> ValueType {
        if type_args.len() > 1 {
            self.error(
                "E0107",
                format!(
                    "`Promise.{method}` expects at most 1 type argument, but {} were provided",
                    type_args.len()
                ),
                Some(method),
            );
        }
        let explicit_payload = type_args.first().cloned();
        match method {
            "resolve" => {
                if args.len() > 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.resolve` expects at most 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let inferred = match (args.first(), type_args.first()) {
                    (Some(argument), Some(expected)) => {
                        let actual = self.check_expr_as(argument, expected);
                        self.require_assignable(
                            expected,
                            &actual,
                            "Promise.resolve value",
                            "E0308",
                        );
                        expected.clone()
                    }
                    (Some(argument), None) => {
                        value_type_to_type(&self.check_expr(argument)).unwrap_or(Type::Unknown)
                    }
                    (None, _) => Type::Void,
                };
                let payload = explicit_payload
                    .unwrap_or_else(|| promise_payload(&inferred).cloned().unwrap_or(inferred));
                ValueType::Known(promise_of(
                    promise_payload(&payload).cloned().unwrap_or(payload),
                ))
            }
            "reject" => {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.reject` expects 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let reason = Type::Union(vec![
                    Type::Named("Error".to_string()),
                    Type::Named("AggregateError".to_string()),
                ]);
                for argument in args {
                    let actual = self.check_expr_as(argument, &reason);
                    self.require_assignable(&reason, &actual, "Promise.reject reason", "E0308");
                }
                ValueType::Known(promise_of(explicit_payload.unwrap_or(Type::Unknown)))
            }
            "all" | "race" | "allSettled" | "any" => {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.{method}` expects 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                if method == "allSettled"
                    && let Some(ExprKind::ArrayLit(promises)) = args.first().map(Expr::kind)
                {
                    self.settled_calls
                        .extend(promises.iter().map(|promise| promise.span));
                }
                let inferred_payload = args
                    .first()
                    .map(|argument| self.check_expr(argument))
                    .and_then(|value| value_type_to_type(&value))
                    .and_then(|value| match value {
                        Type::Array(element) => promise_payload(&element).cloned(),
                        _ => None,
                    })
                    .unwrap_or(Type::Unknown);
                let payload = explicit_payload.unwrap_or(inferred_payload);
                let result = match method {
                    "all" if matches!(payload, Type::Void) => Type::Void,
                    "all" => Type::Array(Box::new(payload)),
                    "allSettled" => Type::Array(Box::new(promise_settled_result(payload))),
                    "race" | "any" => payload,
                    _ => unreachable!(),
                };
                ValueType::Known(promise_of(result))
            }
            "withResolvers" => {
                if !args.is_empty() {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.withResolvers` expects 0 arguments, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let payload = explicit_payload.unwrap_or(Type::Unknown);
                ValueType::Known(Type::Object(vec![
                    native_field("promise", promise_of(payload.clone())),
                    native_field(
                        "resolve",
                        Type::Function {
                            params: vec![payload],
                            ret: Box::new(Type::Void),
                        },
                    ),
                    native_field(
                        "reject",
                        Type::Function {
                            params: vec![Type::Named("Error".to_string())],
                            ret: Box::new(Type::Void),
                        },
                    ),
                ]))
            }
            _ => {
                self.error(
                    "E0599",
                    format!("no static Promise method named `{method}`"),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
        }
    }

    pub(super) fn check_promise_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`Promise.{method}` expects 1 argument, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "then" => {
                let callback_return = args
                    .first()
                    .map(|callback| {
                        self.check_expr_as(
                            callback,
                            &Type::Function {
                                params: if matches!(payload, Type::Void) {
                                    Vec::new()
                                } else {
                                    vec![payload.clone()]
                                },
                                ret: Box::new(Type::Infer),
                            },
                        )
                    })
                    .and_then(function_return_type)
                    .unwrap_or(Type::Unknown);
                ValueType::Known(promise_of(
                    promise_payload(&callback_return)
                        .cloned()
                        .unwrap_or(callback_return),
                ))
            }
            "catch" => {
                let callback_return = args
                    .first()
                    .map(|callback| {
                        self.check_expr_as(
                            callback,
                            &Type::Function {
                                params: vec![Type::Named("Error".to_string())],
                                ret: Box::new(Type::Infer),
                            },
                        )
                    })
                    .and_then(function_return_type)
                    .unwrap_or(Type::Unknown);
                let callback_payload = promise_payload(&callback_return)
                    .cloned()
                    .unwrap_or(callback_return);
                ValueType::Known(promise_of(if callback_payload == *payload {
                    payload.clone()
                } else {
                    Type::Union(vec![payload.clone(), callback_payload])
                }))
            }
            "finally" => {
                for callback in args {
                    self.check_expr_as(
                        callback,
                        &Type::Function {
                            params: Vec::new(),
                            ret: Box::new(Type::Infer),
                        },
                    );
                }
                ValueType::Known(promise_of(payload.clone()))
            }
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Promise<{payload}>`"),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
        }
    }

    pub(super) fn is_promise_awaited(&self, name: &str, span: Span) -> bool {
        self.awaited_promise_names
            .iter()
            .rev()
            .any(|scope| scope.get(name).is_some_and(|consumed| *consumed != span))
    }

    pub(super) fn mark_promise_awaited(&mut self, name: &str, span: Span) {
        if let Some(scope) = self.awaited_promise_names.last_mut() {
            scope.insert(name.to_string(), span);
        }
    }
}
