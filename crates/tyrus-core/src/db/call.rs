use crate::ast::{Expr, ExprKind};
use std::ops::Range;

use super::{parse_select_sql, SqlParseError, SqlSelect};

#[derive(Clone, Debug)]
pub struct CapturedSqlCall {
    pub sql: String,
    pub sql_literal_span: Range<usize>,
    pub parameter_spans: Vec<Range<usize>>,
    pub parameters: Vec<Expr>,
    sql_content_start: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqlCallCaptureError {
    pub message: String,
    pub span: Range<usize>,
}

impl CapturedSqlCall {
    #[cfg(kani)]
    pub(crate) fn kani_range_fixture() -> Self {
        Self {
            sql: "abc".to_string(),
            sql_literal_span: 20..25,
            parameter_spans: Vec::new(),
            parameters: Vec::new(),
            sql_content_start: Some(21),
        }
    }

    pub fn capture(
        source: &str,
        sql_expression: &Expr,
        parameters_expression: &Expr,
    ) -> Result<Self, SqlCallCaptureError> {
        let ExprKind::StrLit(sql) = sql_expression.kind() else {
            return Err(SqlCallCaptureError {
                message: "SQL must be a string literal".to_string(),
                span: sql_expression.span.to_range(),
            });
        };
        let ExprKind::ArrayLit(parameters) = parameters_expression.kind() else {
            return Err(SqlCallCaptureError {
                message: "SQL parameters must be provided as an array literal".to_string(),
                span: parameters_expression.span.to_range(),
            });
        };
        let sql_literal_span = sql_expression.span.to_range();
        let sql_content_start = source
            .get(sql_literal_span.clone())
            .and_then(|literal| direct_literal_contents(literal, sql))
            .map(|_| sql_literal_span.start + literal_content_prefix(source, &sql_literal_span));
        Ok(Self {
            sql: sql.clone(),
            sql_literal_span,
            parameter_spans: parameters
                .iter()
                .map(|parameter| parameter.span.to_range())
                .collect(),
            parameters: parameters.clone(),
            sql_content_start,
        })
    }

    pub fn parse_select(&self) -> Result<SqlSelect, SqlParseError> {
        parse_select_sql(&self.sql)
    }

    pub fn parse_select_at_source(&self) -> Result<SqlSelect, SqlCallCaptureError> {
        self.parse_select().map_err(|error| {
            let span = self.source_range_for_parse_error(&error);
            SqlCallCaptureError {
                message: error.message,
                span,
            }
        })
    }

    pub fn source_range_for_sql(&self, sql_range: Range<usize>) -> Range<usize> {
        if sql_range.start > sql_range.end || sql_range.end > self.sql.len() {
            return self.sql_literal_span.clone();
        }
        self.sql_content_start
            .map(|start| start + sql_range.start..start + sql_range.end)
            .unwrap_or_else(|| self.sql_literal_span.clone())
    }

    pub fn source_range_for_parse_error(&self, error: &SqlParseError) -> Range<usize> {
        self.source_range_for_sql(error.span.clone())
    }
}

fn literal_content_prefix(source: &str, span: &Range<usize>) -> usize {
    source
        .get(span.clone())
        .and_then(|literal| {
            if literal.starts_with("\"\"\"") || literal.starts_with("'''") {
                Some(3)
            } else {
                Some(1)
            }
        })
        .unwrap_or(0)
}

fn direct_literal_contents<'a>(literal: &'a str, decoded: &str) -> Option<&'a str> {
    let delimiter_len = if literal.starts_with("\"\"\"") || literal.starts_with("'''") {
        3
    } else if literal.starts_with('"') || literal.starts_with('\'') {
        1
    } else {
        return None;
    };
    if literal.len() < delimiter_len * 2 {
        return None;
    }
    let content = literal.get(delimiter_len..literal.len() - delimiter_len)?;
    (content == decoded).then_some(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::Span;

    fn string_expression(source: &str, literal: &str, decoded: &str) -> Expr {
        let start = source.find(literal).unwrap();
        Expr::new(
            ExprKind::StrLit(decoded.to_string()),
            Span::new(start, start + literal.len()),
        )
    }

    fn array_expression(source: &str, parameter: &str) -> Expr {
        let start = source.find('[').unwrap();
        let parameter_start = source.find(parameter).unwrap();
        Expr::new(
            ExprKind::ArrayLit(vec![Expr::new(
                ExprKind::Ident(parameter.to_string()),
                Span::new(parameter_start, parameter_start + parameter.len()),
            )]),
            Span::new(start, source[start..].find(']').unwrap() + start + 1),
        )
    }

    #[test]
    fn captures_sql_parameters_and_maps_sql_errors_to_source_ranges() {
        let source = "db.getMany<User>(\"SELECT * FROM users JOIN roles\", [userId]);";
        let sql_expression = string_expression(
            source,
            "\"SELECT * FROM users JOIN roles\"",
            "SELECT * FROM users JOIN roles",
        );
        let parameters_expression = array_expression(source, "userId");
        let call =
            CapturedSqlCall::capture(source, &sql_expression, &parameters_expression).unwrap();
        assert_eq!(call.sql, "SELECT * FROM users JOIN roles");
        assert_eq!(&source[call.parameter_spans[0].clone()], "userId");
        let error = call.parse_select_at_source().unwrap_err();
        assert_eq!(
            error.message,
            "unsupported SQL syntax after the supported SELECT clauses"
        );
        assert_eq!(&source[error.span], "JOIN");
    }

    #[test]
    fn uses_the_full_literal_range_when_escape_decoding_breaks_direct_offsets() {
        let source = "db.getMany<User>(\"SELECT\\n * FROM users\", []);";
        let sql_literal = "\"SELECT\\n * FROM users\"";
        let sql_expression = string_expression(source, sql_literal, "SELECT\n * FROM users");
        let parameters_expression = Expr::new(
            ExprKind::ArrayLit(Vec::new()),
            Span::new(source.find("[]").unwrap(), source.find("[]").unwrap() + 2),
        );
        let call =
            CapturedSqlCall::capture(source, &sql_expression, &parameters_expression).unwrap();
        let range = call.source_range_for_sql(0..6);
        assert_eq!(range, sql_expression.span.to_range());
    }

    #[test]
    fn parse_errors_with_escaped_sql_point_to_the_full_literal() {
        let source = "db.getMany<User>(\"SELECT\\n * FROM users JOIN roles\", []);";
        let sql_literal = "\"SELECT\\n * FROM users JOIN roles\"";
        let sql_expression =
            string_expression(source, sql_literal, "SELECT\n * FROM users JOIN roles");
        let parameters_expression = Expr::new(
            ExprKind::ArrayLit(Vec::new()),
            Span::new(source.find("[]").unwrap(), source.find("[]").unwrap() + 2),
        );
        let call =
            CapturedSqlCall::capture(source, &sql_expression, &parameters_expression).unwrap();
        let error = call.parse_select_at_source().unwrap_err();

        assert_eq!(&source[error.span], sql_literal);
        assert_eq!(
            error.message,
            "unsupported SQL syntax after the supported SELECT clauses"
        );
    }

    #[test]
    fn rejects_non_literal_sql_and_non_literal_parameter_collections_at_the_argument() {
        let source = "db.getMany<User>(sql, parameters);";
        let sql_start = source.find("sql").unwrap();
        let sql_expression = Expr::new(
            ExprKind::Ident("sql".to_string()),
            Span::new(sql_start, sql_start + 3),
        );
        let params_start = source.find("parameters").unwrap();
        let parameters_expression = Expr::new(
            ExprKind::Ident("parameters".to_string()),
            Span::new(params_start, params_start + "parameters".len()),
        );
        let error =
            CapturedSqlCall::capture(source, &sql_expression, &parameters_expression).unwrap_err();
        assert_eq!(&source[error.span], "sql");
    }
}
