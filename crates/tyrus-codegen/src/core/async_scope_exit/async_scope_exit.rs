//! Closes a native handle where the block that declared it ends.
//!
//! The locals of an async function live in its frame, and the frame lets go of
//! them when the function ends. For memory that is only a matter of time, but a
//! lock guard, a permit or a socket means something while it is open: a guard
//! taken inside an `if` would still hold the lock after it, and the next
//! `lock()` of the same function would wait for itself.
//!
//! So the body is given a release at every way out of such a block: its end,
//! each `break` and `continue` that leaves it, and the `catch` and `finally` a
//! failure inside it reaches. The slot remembers whether it holds a value, so
//! a release that finds it empty does nothing.

use super::*;
use tyrus_core::ast::OnFailHandler;
use tyrus_core::native_handles::{is_handle_type, is_single_owner_collection};

pub(crate) const SCOPE_RELEASE: &str = "__tyrus_scope_release";

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Plain,
    Switch,
    Loop,
}

struct Block {
    kind: BlockKind,
    handles: Vec<String>,
}

struct Releases<'a> {
    types: &'a HashMap<String, Type>,
    blocks: Vec<Block>,
}

/// `types` holds the type of every local of the function, each of which has a
/// name of its own by now.
pub(super) fn release_scoped_handles(types: &HashMap<String, Type>, body: &mut Vec<Stmt>) {
    if !types.values().any(is_released_at_scope_exit) {
        return;
    }
    let mut releases = Releases {
        types,
        blocks: Vec::new(),
    };
    for statement in body {
        releases.statement(statement);
    }
}

fn is_released_at_scope_exit(ty: &Type) -> bool {
    is_handle_type(ty) || is_single_owner_collection(ty)
}

fn release(name: &str) -> Stmt {
    let argument = Expr::synthetic(ExprKind::Ident(name.to_string()));
    Stmt {
        kind: StmtKind::Expr(Expr::synthetic(ExprKind::FnCall {
            callee: SCOPE_RELEASE.to_string(),
            type_args: Vec::new(),
            args: vec![argument],
        })),
        span: tyrus_core::span::Span::DUMMY,
    }
}

impl Releases<'_> {
    fn is_handle(&self, name: &str) -> bool {
        self.types.get(name).is_some_and(is_released_at_scope_exit)
    }

    /// Every handle declared in `body`, at any depth.
    fn declared_in(&self, body: &[Stmt]) -> Vec<String> {
        let mut names = Vec::new();
        for statement in body {
            match statement.kind() {
                StmtKind::VarDecl { name, .. } if self.is_handle(name) => names.push(name.clone()),
                _ => {}
            }
            for nested in nested_blocks(statement) {
                names.extend(self.declared_in(nested));
            }
        }
        names
    }

    fn block(&mut self, body: &mut Vec<Stmt>, kind: BlockKind) {
        self.blocks.push(Block {
            kind,
            handles: Vec::new(),
        });
        let mut rebuilt = Vec::with_capacity(body.len());
        for mut statement in std::mem::take(body) {
            self.statement(&mut statement);
            match statement.kind() {
                StmtKind::Break(_) => rebuilt.extend(self.leaving(BlockKind::Switch)),
                StmtKind::Continue => rebuilt.extend(self.leaving(BlockKind::Loop)),
                StmtKind::VarDecl { name, .. } if self.is_handle(name) => {
                    let name = name.clone();
                    if let Some(block) = self.blocks.last_mut() {
                        block.handles.push(name);
                    }
                }
                _ => {}
            }
            rebuilt.push(statement);
        }
        let block = self.blocks.pop().expect("pushed above");
        let leaves = rebuilt.last().is_some_and(|last| {
            matches!(
                last.kind(),
                StmtKind::Break(_) | StmtKind::Continue | StmtKind::Return(_) | StmtKind::Throw(_)
            )
        });
        if !leaves {
            rebuilt.extend(block.handles.iter().rev().map(|name| release(name)));
        }
        *body = rebuilt;
    }

    /// What has to close before a jump out of the nearest block of `kind`, or
    /// of one that a `break` leaves as well.
    fn leaving(&self, kind: BlockKind) -> Vec<Stmt> {
        let mut releases = Vec::new();
        for block in self.blocks.iter().rev() {
            releases.extend(block.handles.iter().rev().map(|name| release(name)));
            if block.kind == BlockKind::Loop
                || (kind == BlockKind::Switch && block.kind == BlockKind::Switch)
            {
                break;
            }
        }
        releases
    }

    fn statement(&mut self, statement: &mut Stmt) {
        match &mut statement.kind {
            StmtKind::VarDecl {
                onfail: Some(onfail),
                ..
            } => {
                if let OnFailHandler::Block(body) = &mut onfail.handler {
                    self.block(body, BlockKind::Plain);
                }
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    },
                ..
            }) => {
                self.block(then_block, BlockKind::Plain);
                if let Some(else_block) = else_block {
                    self.block(else_block, BlockKind::Plain);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => self.block(body, BlockKind::Loop),
            StmtKind::Switch { cases, default, .. } => {
                for case in cases {
                    self.block(&mut case.body, BlockKind::Switch);
                }
                if let Some(default) = default {
                    self.block(default, BlockKind::Switch);
                }
            }
            StmtKind::Match { arms, default, .. } => {
                for arm in arms.iter_mut().filter(|arm| !arm.compact) {
                    self.block(&mut arm.body, BlockKind::Plain);
                }
                if let Some(default) = default {
                    self.block(default, BlockKind::Plain);
                }
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                let failed = self.declared_in(try_body);
                self.block(try_body, BlockKind::Plain);
                self.block(catch_body, BlockKind::Plain);
                catch_body.splice(0..0, failed.iter().rev().map(|name| release(name)));
                if let Some(finally_body) = finally_body {
                    self.block(finally_body, BlockKind::Plain);
                    finally_body.splice(0..0, failed.iter().rev().map(|name| release(name)));
                }
            }
            _ => {}
        }
    }
}

fn nested_blocks(statement: &Stmt) -> Vec<&[Stmt]> {
    match statement.kind() {
        StmtKind::Expr(Expr {
            kind:
                ExprKind::If {
                    then_block,
                    else_block,
                    ..
                },
            ..
        }) => std::iter::once(then_block.as_slice())
            .chain(else_block.as_deref())
            .collect(),
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::ForOf { body, .. }
        | StmtKind::ForIn { body, .. } => vec![body],
        StmtKind::Switch { cases, default, .. } => cases
            .iter()
            .map(|case| case.body.as_slice())
            .chain(default.as_deref())
            .collect(),
        StmtKind::Match { arms, default, .. } => arms
            .iter()
            .map(|arm| arm.body.as_slice())
            .chain(default.as_deref())
            .collect(),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => [try_body.as_slice(), catch_body.as_slice()]
            .into_iter()
            .chain(finally_body.as_deref())
            .collect(),
        _ => Vec::new(),
    }
}

impl Codegen<'_> {
    /// Emits a release this pass wrote. A local that never crosses an `await`
    /// is not in the frame, and its block closes it like any other.
    pub(crate) fn emit_scope_release(&mut self, name: &str) -> Result<(), String> {
        let Some((slot, ty)) = self.async_frame_slot(name) else {
            return Ok(());
        };
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or_else(|| "internal: scope release outside a function".to_string())?;
        self.clear_async_frame_local_before_store(function, name, slot, &ty)
    }
}
