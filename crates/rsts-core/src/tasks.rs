//! Shared definitions for the `rsts:tasks` asynchronous task builtins.

use crate::ast::Type;

pub const SLEEP_TARGET: &str = "__rsts_tasks_sleep";

pub fn sleep_type() -> Type {
    Type::Function {
        params: vec![Type::U64],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}
