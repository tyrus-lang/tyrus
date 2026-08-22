use super::*;
use crate::parser::Parser;

/// Parses with real spans. The span-less harness the other unit files use
/// would make every index node share the dummy span, and `CheckedIndexes`
/// answers `false` for those on purpose.
fn checked(source: &str) -> CheckedIndexes {
    let spanned = crate::lexer::lex_spanned(source).expect("lexes");
    let tokens = spanned.iter().map(|(token, _)| token.clone()).collect();
    let ranges = spanned.iter().map(|(_, range)| range.clone()).collect();
    let program = Parser::new_with_ranges(tokens, ranges)
        .parse_program()
        .expect("parses");
    analyze(&program)
}

fn count(source: &str) -> usize {
    checked(source).len()
}

/// The shape the whole analysis exists for.
#[test]
fn a_counting_loop_over_a_parameter_proves_its_own_indexing() {
    assert_eq!(
        count(
            r#"
function total(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        1
    );
}

#[test]
fn every_access_in_the_body_is_proved_not_only_the_first() {
    assert_eq!(
        count(
            r#"
function span(values: i32[]): i32 {
    let low = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        low += values[i];
        low -= values[i];
    }
    return low;
}
"#,
        ),
        2
    );
}

#[test]
fn writing_an_element_is_proved_the_same_way_reading_one_is() {
    assert_eq!(
        count(
            r#"
function double(values: i32[]): void {
    for (let i: usize = 0; i < values.length; i += 1) {
        values[i] = values[i] * 2;
    }
}
"#,
        ),
        2
    );
}

#[test]
fn the_postfix_increment_form_counts_too() {
    assert_eq!(
        count(
            r#"
function total(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i++) {
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        1
    );
}

/// The array has to be a binding of the function around the loop. A global can
/// be reached — and grown — by any other function the body calls.
#[test]
fn a_loop_over_a_global_array_proves_nothing() {
    assert_eq!(
        count(
            r#"
const values: i32[] = [1, 2, 3];

function total(): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

/// `push` replaces the buffer and changes the length, so the condition tested
/// at the top of the iteration says nothing about the indexing below it.
#[test]
fn growing_the_array_inside_the_loop_proves_nothing() {
    assert_eq!(
        count(
            r#"
function grow(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        values.push(1);
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

#[test]
fn writing_the_counter_inside_the_loop_proves_nothing() {
    assert_eq!(
        count(
            r#"
function skip(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        i += 3;
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

/// A confined closure captures by reference, so a mention from inside one is a
/// write that can happen at any call.
#[test]
fn mentioning_the_counter_inside_a_closure_proves_nothing() {
    assert_eq!(
        count(
            r#"
function total(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        const bump = (): void => { i += 1; };
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

#[test]
fn handing_the_array_to_a_function_proves_nothing() {
    assert_eq!(
        count(
            r#"
function sink(other: i32[]): i32 {
    return other.length as i32;
}

function total(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        sum += sink(values);
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

/// A rebinding makes the name stop meaning what the condition proved about it.
#[test]
fn shadowing_the_counter_inside_the_body_proves_nothing() {
    assert_eq!(
        count(
            r#"
function total(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        while (sum < 0) {
            const i: usize = 9;
            sum += values[i] as i32;
        }
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

/// Only the exact counter is proved: another index may be anything.
#[test]
fn a_different_index_expression_keeps_its_check() {
    assert_eq!(
        count(
            r#"
function total(values: i32[], other: usize): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        sum += values[other];
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        1
    );
}

/// A loop whose condition is not `counter < array.length` proves nothing, even
/// when it happens to be safe.
#[test]
fn a_condition_against_something_other_than_the_length_proves_nothing() {
    assert_eq!(
        count(
            r#"
function total(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < 3; i += 1) {
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

/// An inner loop over the same array is judged on its own, and the outer one
/// keeps its own proof.
#[test]
fn nested_loops_are_each_proved_separately() {
    assert_eq!(
        count(
            r#"
function total(values: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        for (let j: usize = 0; j < values.length; j += 1) {
            sum += values[j];
        }
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        2
    );
}

/// A local array counts as much as a parameter does.
#[test]
fn a_loop_over_a_local_array_proves_its_indexing() {
    assert_eq!(
        count(
            r#"
function total(): i32 {
    const values: i32[] = [1, 2, 3];
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        1
    );
}

/// The loop is judged inside an arrow function too, which is how `main` is
/// written in most tyrus programs.
#[test]
fn a_loop_inside_an_arrow_function_is_judged_the_same_way() {
    assert_eq!(
        count(
            r#"
const main = (): void => {
    const values: i32[] = [1, 2, 3];
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        sum += values[i];
    }
    console.log(sum);
};
"#,
        ),
        1
    );
}
