//! Shared definitions for the `tyrus:tasks` asynchronous task builtins.

use crate::ast::{Type, TypeParam};

pub const CANCEL_TARGET: &str = "__tyrus_tasks_cancel";
pub const SLEEP_TARGET: &str = "__tyrus_tasks_sleep";
pub const SPAWN_TARGET: &str = "__tyrus_tasks_spawn";

pub fn cancel_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Generic("T".to_string())],
            },
            Type::Str,
        ],
        ret: Box::new(Type::Bool),
    }
}

pub fn sleep_type() -> Type {
    Type::Function {
        params: vec![Type::U64],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

pub fn spawn_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: vec![],
            ret: Box::new(Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Generic("T".to_string())],
            }),
        }],
        ret: Box::new(Type::Apply {
            name: "JoinHandle".to_string(),
            args: vec![Type::Generic("T".to_string())],
        }),
    }
}
