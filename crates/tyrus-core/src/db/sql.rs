use super::schema::{DbSchemaSnapshot, DbTableSchema};
use crate::ast::{Field, Type};
use std::ops::Range;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SqlTokenKind {
    Word,
    Number,
    String,
    Placeholder,
    Star,
    Comma,
    Dot,
    LeftParen,
    RightParen,
    Operator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqlToken {
    pub kind: SqlTokenKind,
    pub text: String,
    pub span: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqlProjection {
    pub name: String,
    pub alias: Option<String>,
    pub span: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqlPredicate {
    pub column: String,
    pub operator: String,
    pub placeholder: Option<usize>,
    pub span: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqlOrder {
    pub column: String,
    pub descending: bool,
    pub span: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqlSelect {
    pub projections: Vec<SqlProjection>,
    pub select_all: bool,
    pub table: String,
    pub table_span: Range<usize>,
    pub predicates: Vec<SqlPredicate>,
    pub order: Vec<SqlOrder>,
    pub limit_placeholder: Option<usize>,
    pub offset_placeholder: Option<usize>,
    pub parameter_count: usize,
    pub parameter_spans: Vec<Range<usize>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SqlParseError {
    pub message: String,
    pub span: Range<usize>,
}

pub fn tokenize_sql(source: &str) -> Result<Vec<SqlToken>, SqlParseError> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut cursor = 0;
    while cursor < bytes.len() {
        let start = cursor;
        let byte = bytes[cursor];
        if byte.is_ascii_whitespace() {
            cursor += 1;
            continue;
        }
        let kind = match byte {
            b'*' => {
                cursor += 1;
                SqlTokenKind::Star
            }
            b',' => {
                cursor += 1;
                SqlTokenKind::Comma
            }
            b'.' => {
                cursor += 1;
                SqlTokenKind::Dot
            }
            b'(' => {
                cursor += 1;
                SqlTokenKind::LeftParen
            }
            b')' => {
                cursor += 1;
                SqlTokenKind::RightParen
            }
            b'?' => {
                cursor += 1;
                SqlTokenKind::Placeholder
            }
            b';' => {
                return Err(sql_error(
                    "only one SQL statement is allowed",
                    start..start + 1,
                ))
            }
            b'\'' => {
                cursor += 1;
                loop {
                    if cursor >= bytes.len() {
                        return Err(sql_error(
                            "unterminated SQL string literal",
                            start..bytes.len(),
                        ));
                    }
                    if bytes[cursor] == b'\'' {
                        cursor += 1;
                        if bytes.get(cursor) == Some(&b'\'') {
                            cursor += 1;
                        } else {
                            break;
                        }
                    } else {
                        cursor += 1;
                    }
                }
                SqlTokenKind::String
            }
            b'"' | b'`' | b'[' => {
                let terminator = if byte == b'[' { b']' } else { byte };
                cursor += 1;
                let content_start = cursor;
                while cursor < bytes.len() && bytes[cursor] != terminator {
                    cursor += 1;
                }
                if cursor == bytes.len() {
                    return Err(sql_error(
                        "unterminated quoted SQL identifier",
                        start..bytes.len(),
                    ));
                }
                let text = source[content_start..cursor].to_string();
                cursor += 1;
                tokens.push(SqlToken {
                    kind: SqlTokenKind::Word,
                    text,
                    span: start..cursor,
                });
                continue;
            }
            b'=' | b'!' | b'<' | b'>' => {
                cursor += 1;
                if matches!(bytes.get(cursor), Some(b'=' | b'>' | b'<')) {
                    cursor += 1;
                }
                SqlTokenKind::Operator
            }
            b'0'..=b'9' => {
                cursor += 1;
                while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                    cursor += 1;
                }
                SqlTokenKind::Number
            }
            _ if byte.is_ascii_alphabetic() || byte == b'_' => {
                cursor += 1;
                while bytes
                    .get(cursor)
                    .is_some_and(|next| next.is_ascii_alphanumeric() || *next == b'_')
                {
                    cursor += 1;
                }
                SqlTokenKind::Word
            }
            _ => {
                return Err(sql_error(
                    "unsupported character in SQL statement",
                    start..start + 1,
                ))
            }
        };
        tokens.push(SqlToken {
            kind,
            text: source[start..cursor].to_string(),
            span: start..cursor,
        });
    }
    Ok(tokens)
}

pub fn parse_select_sql(source: &str) -> Result<SqlSelect, SqlParseError> {
    let tokens = tokenize_sql(source)?;
    let mut parser = SqlParser {
        tokens,
        cursor: 0,
        parameter_count: 0,
        parameter_spans: Vec::new(),
        source_len: source.len(),
    };
    parser.parse_select()
}

struct SqlParser {
    tokens: Vec<SqlToken>,
    cursor: usize,
    parameter_count: usize,
    parameter_spans: Vec<Range<usize>>,
    source_len: usize,
}

impl SqlParser {
    fn parse_select(&mut self) -> Result<SqlSelect, SqlParseError> {
        self.expect_keyword("SELECT")?;
        let (select_all, projections) = self.parse_projections()?;
        self.expect_keyword("FROM")?;
        let table_token = self.expect_word("expected a table name after FROM")?;
        let table = table_token.text.clone();
        if self.consume_keyword("AS") {
            self.expect_word("expected a table alias")?;
        } else if self.peek().is_some_and(|token| {
            token.kind == SqlTokenKind::Word && !is_clause_keyword(&token.text)
        }) {
            self.advance();
        }
        let mut predicates = Vec::new();
        if self.consume_keyword("WHERE") {
            loop {
                predicates.push(self.parse_predicate()?);
                if !self.consume_keyword("AND") {
                    break;
                }
            }
        }
        let mut order = Vec::new();
        if self.consume_keyword("ORDER") {
            self.expect_keyword("BY")?;
            loop {
                let column = self.expect_word("expected a column name after ORDER BY")?;
                let descending = if self.consume_keyword("DESC") {
                    true
                } else {
                    self.consume_keyword("ASC");
                    false
                };
                order.push(SqlOrder {
                    column: column.text,
                    descending,
                    span: column.span,
                });
                if !self.consume_kind(SqlTokenKind::Comma) {
                    break;
                }
            }
        }
        let limit_placeholder = if self.consume_keyword("LIMIT") {
            self.parse_bound_value("LIMIT")?
        } else {
            None
        };
        let offset_placeholder = if self.consume_keyword("OFFSET") {
            self.parse_bound_value("OFFSET")?
        } else {
            None
        };
        if let Some(token) = self.peek() {
            return Err(sql_error(
                "unsupported SQL syntax after the supported SELECT clauses",
                token.span.clone(),
            ));
        }
        Ok(SqlSelect {
            projections,
            select_all,
            table,
            table_span: table_token.span,
            predicates,
            order,
            limit_placeholder,
            offset_placeholder,
            parameter_count: self.parameter_count,
            parameter_spans: std::mem::take(&mut self.parameter_spans),
        })
    }

    fn parse_projections(&mut self) -> Result<(bool, Vec<SqlProjection>), SqlParseError> {
        if self.consume_kind(SqlTokenKind::Star) {
            return Ok((true, Vec::new()));
        }
        let mut projections = Vec::new();
        loop {
            let name = self.expect_word("expected a column name in SELECT")?;
            let alias = if self.consume_keyword("AS") {
                Some(self.expect_word("expected a column alias after AS")?.text)
            } else {
                None
            };
            projections.push(SqlProjection {
                name: name.text,
                alias,
                span: name.span,
            });
            if !self.consume_kind(SqlTokenKind::Comma) {
                break;
            }
        }
        Ok((false, projections))
    }

    fn parse_predicate(&mut self) -> Result<SqlPredicate, SqlParseError> {
        let column = self.expect_word("expected a column name in WHERE")?;
        let operator = self.expect_kind(
            SqlTokenKind::Operator,
            "expected a comparison operator in WHERE",
        )?;
        let placeholder = if self
            .peek()
            .is_some_and(|token| token.kind == SqlTokenKind::Placeholder)
        {
            let token = self.advance().expect("peeked placeholder exists");
            let index = self.parameter_count;
            self.parameter_count += 1;
            self.parameter_spans.push(token.span);
            Some(index)
        } else {
            let value = self.peek().cloned().ok_or_else(|| {
                sql_error(
                    "expected a WHERE value",
                    operator.span.end..operator.span.end,
                )
            })?;
            if !matches!(value.kind, SqlTokenKind::String | SqlTokenKind::Number) {
                return Err(sql_error(
                    "WHERE values must be literals or `?` parameters",
                    value.span,
                ));
            }
            self.advance();
            None
        };
        let end = self
            .tokens
            .get(self.cursor.saturating_sub(1))
            .map_or(operator.span.end, |token| token.span.end);
        Ok(SqlPredicate {
            column: column.text,
            operator: operator.text,
            placeholder,
            span: column.span.start..end,
        })
    }

    fn parse_bound_value(&mut self, clause: &str) -> Result<Option<usize>, SqlParseError> {
        if self
            .peek()
            .is_some_and(|token| token.kind == SqlTokenKind::Placeholder)
        {
            let token = self.advance().expect("peeked placeholder exists");
            let index = self.parameter_count;
            self.parameter_count += 1;
            self.parameter_spans.push(token.span);
            Ok(Some(index))
        } else if self
            .peek()
            .is_some_and(|token| token.kind == SqlTokenKind::Number)
        {
            self.advance();
            Ok(None)
        } else {
            let span = self
                .peek()
                .map_or(self.source_len..self.source_len, |token| token.span.clone());
            Err(sql_error(
                &format!("{clause} must be a nonnegative integer or `?` parameter"),
                span,
            ))
        }
    }

    fn expect_keyword(&mut self, keyword: &str) -> Result<(), SqlParseError> {
        if self.consume_keyword(keyword) {
            Ok(())
        } else {
            Err(self.current_error(&format!("expected `{keyword}`")))
        }
    }
    fn expect_word(&mut self, message: &str) -> Result<SqlToken, SqlParseError> {
        self.expect_kind(SqlTokenKind::Word, message)
    }
    fn expect_kind(
        &mut self,
        kind: SqlTokenKind,
        message: &str,
    ) -> Result<SqlToken, SqlParseError> {
        if self.peek().is_some_and(|token| token.kind == kind) {
            Ok(self.advance().expect("peeked SQL token exists"))
        } else {
            Err(self.current_error(message))
        }
    }
    fn consume_keyword(&mut self, keyword: &str) -> bool {
        if self.peek().is_some_and(|token| {
            token.kind == SqlTokenKind::Word && token.text.eq_ignore_ascii_case(keyword)
        }) {
            self.cursor += 1;
            true
        } else {
            false
        }
    }
    fn consume_kind(&mut self, kind: SqlTokenKind) -> bool {
        if self.peek().is_some_and(|token| token.kind == kind) {
            self.cursor += 1;
            true
        } else {
            false
        }
    }
    fn peek(&self) -> Option<&SqlToken> {
        self.tokens.get(self.cursor)
    }
    fn advance(&mut self) -> Option<SqlToken> {
        let token = self.tokens.get(self.cursor).cloned()?;
        self.cursor += 1;
        Some(token)
    }
    fn current_error(&self, message: &str) -> SqlParseError {
        sql_error(
            message,
            self.peek()
                .map_or(self.source_len..self.source_len, |token| token.span.clone()),
        )
    }
}

fn is_clause_keyword(text: &str) -> bool {
    ["WHERE", "ORDER", "LIMIT", "OFFSET", "AND", "ASC", "DESC"]
        .iter()
        .any(|keyword| text.eq_ignore_ascii_case(keyword))
}

fn sql_error(message: &str, span: Range<usize>) -> SqlParseError {
    SqlParseError {
        message: message.to_string(),
        span,
    }
}

#[derive(Clone, Debug)]
pub struct ValidatedSqlSelect {
    pub table: String,
    pub output_fields: Vec<Field>,
    pub selected_columns: Vec<super::schema::DbColumnSchema>,
}

pub fn validate_select_against_snapshot(
    snapshot: &DbSchemaSnapshot,
    query: &SqlSelect,
    result_fields: &[Field],
    parameter_types: &[Type],
) -> Result<ValidatedSqlSelect, SqlParseError> {
    let table = snapshot
        .tables
        .iter()
        .find(|table| table.name == query.table)
        .ok_or_else(|| {
            sql_error(
                &format!("unknown table `{}`", query.table),
                query.table_span.clone(),
            )
        })?;
    if query.parameter_count != parameter_types.len() {
        return Err(sql_error(
            &format!(
                "query has {} placeholder(s), but {} parameter value(s) were provided",
                query.parameter_count,
                parameter_types.len()
            ),
            0..0,
        ));
    }
    let mut selected = Vec::new();
    if query.select_all {
        for field in result_fields {
            let column = find_column(table, &field.name).ok_or_else(|| {
                sql_error(
                    &format!(
                        "result field `{}` has no matching column in `{}`",
                        field.name, table.name
                    ),
                    0..0,
                )
            })?;
            selected.push(column.clone());
        }
    } else {
        for projection in &query.projections {
            let output_name = projection.alias.as_deref().unwrap_or(&projection.name);
            if result_fields.iter().all(|field| field.name != output_name) {
                return Err(sql_error(
                    &format!("selected column `{output_name}` is not present in the result type"),
                    projection.span.clone(),
                ));
            }
            let column = find_column(table, &projection.name).ok_or_else(|| {
                sql_error(
                    &format!("unknown column `{}` in `{}`", projection.name, table.name),
                    projection.span.clone(),
                )
            })?;
            selected.push(column.clone());
        }
    }
    for field in result_fields {
        let column = selected
            .iter()
            .find(|column| {
                let output_name = query
                    .projections
                    .iter()
                    .find(|projection| projection.name == column.name)
                    .and_then(|projection| projection.alias.as_deref())
                    .unwrap_or(&column.name);
                output_name == field.name
            })
            .ok_or_else(|| {
                sql_error(
                    &format!("result field `{}` is not selected by the query", field.name),
                    0..0,
                )
            })?;
        validate_column_type(column, &field.ty)?;
    }
    for predicate in &query.predicates {
        let column = find_column(table, &predicate.column).ok_or_else(|| {
            sql_error(
                &format!("unknown column `{}` in `{}`", predicate.column, table.name),
                predicate.span.clone(),
            )
        })?;
        if let Some(index) = predicate.placeholder {
            let actual = parameter_types
                .get(index)
                .expect("parameter count was validated");
            let expected = logical_type(&column.logical_type);
            if !types_compatible(&expected, actual) {
                return Err(sql_error(
                    &format!(
                        "parameter {} for `{}` expects `{expected}`, found `{actual}`",
                        index + 1,
                        column.name
                    ),
                    predicate.span.clone(),
                ));
            }
        }
    }
    for index in [query.limit_placeholder, query.offset_placeholder]
        .into_iter()
        .flatten()
    {
        let actual = parameter_types
            .get(index)
            .expect("parameter count was validated");
        if !is_integer_type(actual) {
            return Err(sql_error(
                &format!(
                    "parameter {} for LIMIT/OFFSET must be an integer, found `{actual}`",
                    index + 1
                ),
                query.parameter_spans[index].clone(),
            ));
        }
    }
    for order in &query.order {
        if find_column(table, &order.column).is_none() {
            return Err(sql_error(
                &format!("unknown ORDER BY column `{}`", order.column),
                order.span.clone(),
            ));
        }
    }
    Ok(ValidatedSqlSelect {
        table: query.table.clone(),
        output_fields: result_fields.to_vec(),
        selected_columns: selected,
    })
}

fn find_column<'a>(
    table: &'a DbTableSchema,
    name: &str,
) -> Option<&'a super::schema::DbColumnSchema> {
    table.columns.iter().find(|column| column.name == name)
}

fn validate_column_type(
    column: &super::schema::DbColumnSchema,
    target: &Type,
) -> Result<(), SqlParseError> {
    let expected = logical_type(&column.logical_type);
    let target_base = match target {
        Type::Optional(inner) => inner.as_ref(),
        other => other,
    };
    if !types_compatible(&expected, target_base) {
        return Err(sql_error(
            &format!(
                "column `{}` has type `{expected}` but the result field expects `{target}`",
                column.name
            ),
            0..0,
        ));
    }
    if column.nullable && !matches!(target, Type::Optional(_)) {
        return Err(sql_error(
            &format!(
                "nullable column `{}` requires an optional result field",
                column.name
            ),
            0..0,
        ));
    }
    Ok(())
}

fn logical_type(name: &str) -> Type {
    match name {
        "i64" => Type::I64,
        "u64" => Type::U64,
        "f64" => Type::F64,
        "boolean" => Type::Bool,
        "bytes" => Type::Array(Box::new(Type::U8)),
        _ => Type::Str,
    }
}

fn is_integer_type(ty: &Type) -> bool {
    matches!(
        ty,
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

fn types_compatible(expected: &Type, actual: &Type) -> bool {
    expected == actual
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{DbColumnSchema, DbSchemaSnapshot, DbTableSchema};

    fn field(name: &str, ty: Type) -> Field {
        Field {
            name: name.to_string(),
            ty,
            readonly: false,
            optional: false,
            decorators: Vec::new(),
            span: crate::span::Span::DUMMY,
        }
    }

    #[test]
    fn parses_simple_select_and_records_placeholder_ranges() {
        let sql =
            "SELECT id, name AS displayName FROM users WHERE id = ? ORDER BY name DESC LIMIT ?";
        let parsed = parse_select_sql(sql).unwrap();
        assert_eq!(parsed.table, "users");
        assert_eq!(parsed.parameter_count, 2);
        assert_eq!(parsed.predicates[0].placeholder, Some(0));
        assert_eq!(&sql[parsed.parameter_spans[0].clone()], "?");
        assert_eq!(&sql[parsed.parameter_spans[1].clone()], "?");
        assert_eq!(parsed.order[0].column, "name");
        assert!(parsed.order[0].descending);
        assert_eq!(&sql[parsed.table_span.clone()], "users");
    }

    #[test]
    fn rejects_multiple_statements_and_unsupported_sql_with_precise_ranges() {
        let sql = "SELECT * FROM users; DELETE FROM users";
        let error = parse_select_sql(sql).unwrap_err();
        assert_eq!(&sql[error.span], ";");
        assert!(
            parse_select_sql("SELECT * FROM users JOIN roles ON users.role_id = roles.id").is_err()
        );
    }

    #[test]
    fn validates_result_columns_types_nullability_and_parameters_from_snapshot() {
        let snapshot = DbSchemaSnapshot::new(
            "./app.db".to_string(),
            1,
            vec![DbTableSchema {
                name: "users".to_string(),
                columns: vec![
                    DbColumnSchema {
                        name: "id".to_string(),
                        logical_type: "i64".to_string(),
                        nullable: false,
                        ordinal: 0,
                    },
                    DbColumnSchema {
                        name: "name".to_string(),
                        logical_type: "string".to_string(),
                        nullable: true,
                        ordinal: 1,
                    },
                ],
                primary_key: vec!["id".to_string()],
                unique: Vec::new(),
                foreign_keys: Vec::new(),
                indexes: Vec::new(),
            }],
        );
        let parsed = parse_select_sql("SELECT id, name FROM users WHERE id = ?").unwrap();
        let fields = vec![
            field("id", Type::I64),
            field("name", Type::Optional(Box::new(Type::Str))),
        ];
        let result =
            validate_select_against_snapshot(&snapshot, &parsed, &fields, &[Type::I64]).unwrap();
        assert_eq!(result.selected_columns.len(), 2);
        assert!(
            validate_select_against_snapshot(&snapshot, &parsed, &fields, &[Type::Str]).is_err()
        );
        let non_optional = vec![field("id", Type::I64), field("name", Type::Str)];
        assert!(
            validate_select_against_snapshot(&snapshot, &parsed, &non_optional, &[Type::I64])
                .is_err()
        );
    }
}
