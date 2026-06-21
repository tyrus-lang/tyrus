//! General method dispatch and console output emission.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Resolve the object name for known namespaces
        if let Expr::Ident(obj_name) = object {
            match (obj_name.as_str(), method) {
                ("console", "log") | ("console", "error") | ("console", "warn") => {
                    return self.emit_console_log(args, obj_name, method);
                }
                _ => {}
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Array(_))) {
            return self.emit_array_method(object, method, args);
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "HttpRouter")
        {
            return self.emit_http_router_method(object, method, args);
        }

        Err(format!("error: unknown method call `{object:?}.{method}`"))
    }

    pub(super) fn emit_console_log(
        &mut self,
        args: &[Expr],
        _obj: &str,
        _method: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let puts = self.declare_puts();
        let printf = self.declare_printf();

        for arg in args {
            match arg {
                Expr::StrLit(s) => {
                    let ptr = self.builder.build_global_string_ptr(s, "str").unwrap();
                    self.builder
                        .build_call(puts, &[ptr.as_pointer_value().into()], "")
                        .unwrap();
                }
                other => {
                    let type_hint = self.expr_type_hint(other);
                    let val = self.emit_expr(other)?;
                    if matches!(type_hint, Some(Type::Bool)) {
                        let true_value = self
                            .builder
                            .build_global_string_ptr("true", "bool.true")
                            .unwrap();
                        let false_value = self
                            .builder
                            .build_global_string_ptr("false", "bool.false")
                            .unwrap();
                        let text = self
                            .builder
                            .build_select(
                                val.into_int_value(),
                                true_value.as_pointer_value(),
                                false_value.as_pointer_value(),
                                "bool.text",
                            )
                            .unwrap();
                        self.builder.build_call(puts, &[text.into()], "").unwrap();
                    } else if val.is_int_value() {
                        let fmt = self.builder.build_global_string_ptr("%d\n", "fmt").unwrap();
                        self.builder
                            .build_call(printf, &[fmt.as_pointer_value().into(), val.into()], "")
                            .unwrap();
                    } else if val.is_float_value() {
                        let fmt = self.builder.build_global_string_ptr("%f\n", "fmt").unwrap();
                        // printf requires f64 for %f
                        let f64_val = self
                            .builder
                            .build_float_ext(val.into_float_value(), self.context.f64_type(), "ext")
                            .unwrap();
                        self.builder
                            .build_call(
                                printf,
                                &[fmt.as_pointer_value().into(), f64_val.into()],
                                "",
                            )
                            .unwrap();
                    } else if val.is_pointer_value() {
                        // Treat as string pointer
                        self.builder.build_call(puts, &[val.into()], "").unwrap();
                    }
                }
            }
        }

        Ok(self.context.i32_type().const_int(0, false).into())
    }
}
