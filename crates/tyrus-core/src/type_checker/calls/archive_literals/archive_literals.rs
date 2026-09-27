use super::*;

/// What `pack` would write for a destination spelled as a literal. `None`
/// means the extension is not one `pack` accepts, lowercase only.
fn archive_extension(destination: &str) -> Option<ArchiveExtension> {
    let name = destination
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(destination);
    let has = |extension: &str| name.len() > extension.len() && name.ends_with(extension);
    if has(".tar.gz") || has(".tgz") {
        Some(ArchiveExtension::Compressed)
    } else if has(".tar") {
        Some(ArchiveExtension::Tar)
    } else if has(".zip") {
        Some(ArchiveExtension::Compressed)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
enum ArchiveExtension {
    Compressed,
    Tar,
}

fn integer_literal(expr: &Expr) -> Option<i128> {
    match expr.kind() {
        ExprKind::IntLit(value) => Some(*value),
        ExprKind::UIntLit(value) => i128::try_from(*value).ok(),
        ExprKind::Neg(inner) => integer_literal(inner).map(|value| -value),
        _ => None,
    }
}

impl TypeChecker {
    /// `pack` decides the format from the destination's extension and the
    /// runtime rejects anything else, so a literal destination or level that
    /// can only fail is reported here, where the mistake is written.
    pub(super) fn check_archive_pack_literals(
        &mut self,
        args: &[Expr],
        params: &[Type],
        ret: &Type,
    ) {
        let is_pack = matches!(
            params,
            [Type::Str, Type::Str, Type::Optional(options)]
                if matches!(options.as_ref(), Type::Named(name) if name == "PackOptions")
        ) && matches!(
            ret,
            Type::Apply { name, args } if name == "Promise"
                && matches!(args.as_slice(), [Type::Named(summary)] if summary == "ArchiveSummary")
        );
        if !is_pack {
            return;
        }
        let extension = match args.get(1).map(Expr::kind) {
            Some(ExprKind::StrLit(destination)) => match archive_extension(destination) {
                Some(extension) => Some(extension),
                None => {
                    self.error_at_with_help(
                        "E3303",
                        format!(
                            "`pack` cannot tell the archive format of `{destination}`: the destination must end with `.zip`, `.tar`, `.tar.gz` or `.tgz`"
                        ),
                        args[1].span,
                        vec![format!(
                            "end `{destination}` with `.zip`, `.tar`, `.tar.gz` or `.tgz`; the extension is lowercase and decides the format"
                        )],
                    );
                    return;
                }
            },
            _ => None,
        };
        let Some(ExprKind::ObjectLit(fields)) = args.get(2).map(Expr::kind) else {
            return;
        };
        let Some((_, level)) = fields.iter().find(|(name, _)| name == "level") else {
            return;
        };
        let Some(value) = integer_literal(level) else {
            return;
        };
        match extension {
            Some(ArchiveExtension::Tar) => self.error_at_with_help(
                "E3304",
                "`level` has no effect on a `.tar` archive, which is never compressed".to_string(),
                level.span,
                vec![
                    "remove `level`, or write a `.tar.gz` or `.zip` destination to compress the archive"
                        .to_string(),
                ],
            ),
            _ if !(0..=9).contains(&value) => self.error_at_with_help(
                "E3304",
                format!("compression level `{value}` is outside the range `0` to `9`"),
                level.span,
                vec!["use a `level` from `0` (store only) to `9` (smallest output)".to_string()],
            ),
            _ => {}
        }
    }
}
