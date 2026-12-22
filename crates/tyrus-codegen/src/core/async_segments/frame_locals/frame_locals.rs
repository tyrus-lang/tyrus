use super::*;

impl Codegen<'_> {
    /// Walks the body and records every local that has to live in the async frame.
    pub(super) fn collect_async_frame_locals(
        &mut self,
        body: &[Stmt],
        last_suspending_outer: Option<usize>,
        frame_locals: &mut Vec<(String, Type, AsyncLocalStorage)>,
    ) -> Result<(), String> {
        let mut frame_candidates: Vec<(&Stmt, bool)> = Vec::new();
        let preserved_end = if let Some(last_suspending_outer) = last_suspending_outer {
            for statement in &body[..=last_suspending_outer] {
                frame_candidates.push((statement, false));
                let mut nested = Vec::new();
                collect_nested_async_statements(statement, &mut nested);
                frame_candidates.extend(nested.into_iter().map(|statement| (statement, false)));
            }
            last_suspending_outer + 1
        } else {
            0
        };
        for statement in &body[preserved_end..] {
            frame_candidates.push((statement, true));
            let mut nested = Vec::new();
            collect_nested_async_statements(statement, &mut nested);
            frame_candidates.extend(nested.into_iter().map(|statement| (statement, true)));
        }
        for (stmt, after_last_suspension) in frame_candidates {
            if let StmtKind::VarDecl {
                mutable,
                name,
                ty,
                value,
                onfail,
                ..
            } = stmt.kind()
            {
                let resolved = self.knowing_conditions(stmt.span, |codegen| {
                    if let Some(value) = value {
                        codegen.resolve_onfail_binding_type(ty, value, onfail.is_some())
                    } else {
                        codegen.resolve_binding_type(ty, None)
                    }
                })?;
                if matches!(resolved, Type::Void) {
                    continue;
                }
                if after_last_suspension && resolved.is_plain_data() {
                    continue;
                }
                let static_string = !*mutable
                    && matches!(resolved, Type::Str)
                    && value
                        .as_ref()
                        .is_some_and(|value| matches!(value.kind(), ExprKind::StrLit(_)));
                let promise_handle = matches!(
                    transparent_codegen_type(&resolved),
                    Type::Apply { name, args }
                        if matches!(name.as_str(), "Promise" | "DbPromise" | "JoinHandle") && args.len() == 1
                );
                let channel_endpoint =
                    tyrus_core::native_handles::is_handle_type(transparent_codegen_type(&resolved))
                        || tyrus_core::native_handles::is_single_owner_collection(&resolved);
                let borrowed_local = matches!(resolved, Type::Ref(_) | Type::MutRef(_));
                let local_storage = if borrowed_local {
                    AsyncLocalStorage::None
                } else if channel_endpoint
                    || value.as_ref().is_some_and(|value| {
                        (first_await_expression(value).is_some() || onfail.is_some())
                            && self.async_owned_value_supported(&resolved)
                    })
                {
                    AsyncLocalStorage::OwnedValue
                } else if value.is_none()
                    && matches!(transparent_codegen_type(&resolved), Type::Array(_))
                    && self.async_owned_value_supported(&resolved)
                {
                    // Declared now and assigned later, perhaps on some paths
                    // only: the frame knows whether it was.
                    AsyncLocalStorage::OwnedValue
                } else if matches!(transparent_codegen_type(&resolved), Type::Str) {
                    if *mutable {
                        AsyncLocalStorage::TrackedString
                    } else if value
                        .as_ref()
                        .is_some_and(|value| self.async_owned_string_expression(value))
                    {
                        AsyncLocalStorage::OwnedString
                    } else if value
                        .as_ref()
                        .is_some_and(|value| !matches!(value.kind(), ExprKind::StrLit(_)))
                    {
                        // A string read from somewhere the frame does not own,
                        // such as `const name = user.name;`: the declaration
                        // stores a clone, and the frame releases that clone.
                        AsyncLocalStorage::OwnedValue
                    } else {
                        AsyncLocalStorage::None
                    }
                } else if async_copy_array(&resolved)
                    && value
                        .as_ref()
                        .is_some_and(|value| self.async_owned_copy_array_expression(value))
                {
                    if *mutable {
                        AsyncLocalStorage::TrackedCopyArray
                    } else {
                        AsyncLocalStorage::CopyArray
                    }
                } else if async_string_array(&resolved) {
                    match value
                        .as_ref()
                        .and_then(|value| self.async_string_array_ownership_mode(value))
                    {
                        Some(_) if *mutable => AsyncLocalStorage::TrackedStringArray,
                        Some(1) => AsyncLocalStorage::StaticStringArray,
                        Some(2) => AsyncLocalStorage::OwnedStringArray,
                        // Any other producer, such as `map.values()`: the
                        // declaration stores an array of its own.
                        None if !*mutable && value.is_some() => AsyncLocalStorage::OwnedValue,
                        None if value.is_some() => AsyncLocalStorage::TrackedStringArray,
                        _ => AsyncLocalStorage::None,
                    }
                } else if !*mutable
                    && value
                        .as_ref()
                        .is_some_and(|value| self.async_static_object_expression(&resolved, value))
                {
                    AsyncLocalStorage::StaticObject
                } else if *mutable
                    && value
                        .as_ref()
                        .is_some_and(|value| self.async_copy_object_expression(&resolved, value))
                {
                    AsyncLocalStorage::None
                } else if ((!*mutable
                    || matches!(
                        transparent_codegen_type(&resolved),
                        Type::Map(_, _) | Type::Set(_)
                    )
                    || async_frame_ownable_shape(transparent_codegen_type(&resolved)))
                    && value
                        .as_ref()
                        .is_some_and(|value| self.async_owned_local_expression(&resolved, value)))
                    || (async_frame_ownable_shape(transparent_codegen_type(&resolved))
                        && self.async_owned_value_supported(&resolved))
                {
                    AsyncLocalStorage::OwnedValue
                } else {
                    AsyncLocalStorage::None
                };
                let supported_string = static_string
                    || matches!(
                        local_storage,
                        AsyncLocalStorage::OwnedString | AsyncLocalStorage::TrackedString
                    );
                let supported_array = matches!(
                    local_storage,
                    AsyncLocalStorage::CopyArray
                        | AsyncLocalStorage::TrackedCopyArray
                        | AsyncLocalStorage::StaticStringArray
                        | AsyncLocalStorage::OwnedStringArray
                        | AsyncLocalStorage::TrackedStringArray
                );
                let supported_object = matches!(
                    local_storage,
                    AsyncLocalStorage::StaticObject | AsyncLocalStorage::OwnedValue
                ) || *mutable
                    && value
                        .as_ref()
                        .is_some_and(|value| self.async_copy_object_expression(&resolved, value));
                if !resolved.is_plain_data()
                    && !borrowed_local
                    && !promise_handle
                    && !channel_endpoint
                    && !supported_string
                    && !supported_array
                    && !supported_object
                {
                    return Err(format!(
                        "error: async frame storage for non-Copy local `{name}` of type `{resolved}` is not implemented yet"
                    ));
                }
                if let Some((_, existing, _)) = frame_locals
                    .iter()
                    .find(|(local_name, _, _)| local_name == name)
                {
                    if existing != &resolved {
                        return Err(format!(
                            "error: async frame locals named `{name}` have incompatible shadowed types `{existing}` and `{resolved}`"
                        ));
                    }
                } else {
                    frame_locals.push((name.clone(), resolved, local_storage));
                }
            }
            if let StmtKind::ArrayDestructure {
                bindings, value, ..
            }
            | StmtKind::ObjectDestructure {
                bindings, value, ..
            } = stmt.kind()
            {
                for (name, resolved, storage) in
                    self.async_destructure_frame_locals(stmt, bindings, value, frame_locals)?
                {
                    if after_last_suspension && resolved.is_plain_data() {
                        continue;
                    }
                    if !frame_locals
                        .iter()
                        .any(|(local_name, _, _)| local_name == &name)
                    {
                        frame_locals.push((name, resolved, storage));
                    }
                }
            }
            if let StmtKind::For { init, .. } = stmt.kind()
                && let StmtKind::VarDecl {
                    name,
                    ty,
                    value,
                    onfail,
                    ..
                } = init.kind()
            {
                let resolved = self.knowing_conditions(stmt.span, |codegen| {
                    if let Some(value) = value {
                        codegen.resolve_onfail_binding_type(ty, value, onfail.is_some())
                    } else {
                        codegen.resolve_binding_type(ty, None)
                    }
                })?;
                if !resolved.is_plain_data() {
                    return Err(format!(
                        "error: async for initializer `{name}` of type `{resolved}` requires owned frame storage"
                    ));
                }
                if !frame_locals
                    .iter()
                    .any(|(local_name, _, _)| local_name == name)
                {
                    frame_locals.push((name.clone(), resolved, AsyncLocalStorage::None));
                }
            }
            if let StmtKind::ForOf {
                name,
                iterable,
                body: loop_body,
                ..
            } = stmt.kind()
            {
                // A loop whose body never suspends runs inside one segment, so
                // its binding lives on the stack of that segment like any
                // synchronous loop's; only a binding that has to survive an
                // `await` inside the loop needs a frame slot. Either way the
                // binding is a view of the element, as in a synchronous loop:
                // the frame slot is never released, the array still owns it.
                if first_await_in_block(loop_body).is_none()
                    && !self
                        .for_of_element_type(iterable, frame_locals)
                        .is_some_and(|element| element.is_plain_data())
                {
                    continue;
                }
                let element_type = self
                    .for_of_element_type(iterable, frame_locals)
                    .ok_or_else(|| {
                        format!("error: async for...of binding `{name}` requires an array iterable")
                    })?;
                if !frame_locals
                    .iter()
                    .any(|(local_name, _, _)| local_name == name)
                {
                    frame_locals.push((name.clone(), element_type, AsyncLocalStorage::None));
                }
            }
        }
        Ok(())
    }

    /// The frame slots of a destructuring. A binding of a `Copy` element holds
    /// its own value; a binding of anything else is a view when the source is a
    /// binding or a field path, which keeps owning the element exactly as in a
    /// synchronous destructuring, and an owned clone the frame releases when the
    /// source is a temporary, which is gone once the statement ends.
    fn async_destructure_frame_locals(
        &self,
        stmt: &Stmt,
        bindings: &[DestructureBinding],
        value: &Expr,
        frame_locals: &[(String, Type, AsyncLocalStorage)],
    ) -> Result<Vec<(String, Type, AsyncLocalStorage)>, String> {
        let object = matches!(stmt.kind(), StmtKind::ObjectDestructure { .. });
        let typed = if object && self.is_process_env(value) {
            self.top_level_destructure_bindings(stmt.kind())?
        } else {
            let Some(source_type) = self
                .frame_expr_type(value, frame_locals)
                .map(|ty| self.resolve_type(&ty))
            else {
                return Ok(Vec::new());
            };
            self.destructure_binding_types(bindings, &source_type, object)?
        };
        let borrowed_source = async_iterable_place(value) && !self.is_process_env(value);
        let mut locals = Vec::with_capacity(typed.len());
        for (name, resolved) in typed {
            let channel_endpoint = matches!(
                transparent_codegen_type(&resolved),
                Type::Apply { name, args }
                    if matches!(name.as_str(), "Sender" | "Receiver") && args.len() == 1
            );
            let storage = if resolved.is_plain_data() || (borrowed_source && !channel_endpoint) {
                AsyncLocalStorage::None
            } else if channel_endpoint || self.async_owned_value_supported(&resolved) {
                AsyncLocalStorage::OwnedValue
            } else {
                return Err(format!(
                    "error: async frame storage for destructured local `{name}` of type `{resolved}` is not implemented yet"
                ));
            };
            locals.push((name, resolved, storage));
        }
        Ok(locals)
    }

    fn for_of_element_type(
        &self,
        iterable: &Expr,
        frame_locals: &[(String, Type, AsyncLocalStorage)],
    ) -> Option<Type> {
        let iterable_type = self.frame_expr_type(iterable, frame_locals)?;
        match transparent_codegen_type(&iterable_type) {
            Type::Array(element) => Some(self.resolve_type(element)),
            _ => None,
        }
    }

    /// Types an expression while the frame is still being laid out, when a
    /// binding of an outer `for...of` is known only to the frame: a nested
    /// loop over `column.cards` has to see `column` before it is declared.
    fn frame_expr_type(
        &self,
        expr: &Expr,
        frame_locals: &[(String, Type, AsyncLocalStorage)],
    ) -> Option<Type> {
        if let Some(ty) = self.expr_type_hint(expr) {
            return Some(ty);
        }
        match expr.kind() {
            ExprKind::Ident(name) => frame_locals
                .iter()
                .rev()
                .find(|(local_name, _, _)| local_name == name)
                .map(|(_, ty, _)| ty.clone()),
            ExprKind::FieldAccess { object, field } => {
                let object_type = self.frame_expr_type(object, frame_locals)?;
                let object_type = self.resolve_type(&object_type);
                self.field_type_on(&object_type, field)
            }
            _ => None,
        }
    }
}
