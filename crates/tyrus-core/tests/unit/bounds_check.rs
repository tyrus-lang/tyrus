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

/// A `let` global can be reached — and grown — by any other function the body
/// calls, so the length tested at the top of the iteration promises nothing.
#[test]
fn a_loop_over_a_mutable_global_array_proves_nothing() {
    assert_eq!(
        count(
            r#"
let values: i32[] = [1, 2, 3];

function grow(): void {
    values.push(4);
}

function total(): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        grow();
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        0
    );
}

/// A `const` global nobody does anything with but read is fixed-length for the
/// whole run, which is the property the loop rule needed and the reason a
/// mutable global is refused. Both accesses qualify: the counter through the
/// loop, and `values[0]` through its own literal.
#[test]
fn a_loop_over_an_immutable_global_array_is_proved() {
    assert_eq!(
        count(
            r#"
const values: i32[] = [1, 2, 3];

function total(): i32 {
    let sum = values[0];
    for (let i: usize = 0; i < values.length; i += 1) {
        sum += values[i];
    }
    return sum;
}
"#,
        ),
        2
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

// ---------------------------------------------------------------------------
// The constant-index rule.
// ---------------------------------------------------------------------------

/// The shape the second proof exists for: a fixed table read at a literal slot.
#[test]
fn a_constant_index_into_a_readonly_const_table_is_proved() {
    assert_eq!(
        count(
            r#"
readonly const PRIMES: i32[] = [2, 3, 5, 7];

function third(): i32 {
    return PRIMES[2];
}
"#,
        ),
        1
    );
}

/// Nothing here reads the qualifier. `const` is what fixes the length; the
/// `readonly` annotation only says the elements cannot be written either.
#[test]
fn a_plain_const_table_proves_the_same_thing() {
    assert_eq!(
        count(
            r#"
const PRIMES: i32[] = [2, 3, 5, 7];

function third(): i32 {
    return PRIMES[2];
}
"#,
        ),
        1
    );
}

/// An index past the end must not be recorded. The type checker rejects this
/// program with `E0606`, but the analysis runs on whatever it is handed and has
/// to answer for itself.
#[test]
fn a_constant_index_past_the_end_proves_nothing() {
    assert_eq!(
        count(
            r#"
const PRIMES: i32[] = [2, 3, 5, 7];

function past(): i32 {
    return PRIMES[4];
}
"#,
        ),
        0
    );
}

/// The last valid slot is `len - 1`, and it qualifies.
#[test]
fn the_last_slot_is_proved_and_the_one_after_it_is_not() {
    let proved = checked(
        r#"
const PRIMES: i32[] = [2, 3, 5, 7];

function edges(): i32 {
    return PRIMES[3] + PRIMES[4];
}
"#,
    );
    assert_eq!(proved.len(), 1);
}

/// A `let` binding can be reassigned or grown, so its initializer says nothing
/// about its length at the access.
#[test]
fn a_constant_index_into_a_mutable_binding_proves_nothing() {
    assert_eq!(
        count(
            r#"
function pick(): i32 {
    let values: i32[] = [1, 2, 3];
    values.push(4);
    return values[2];
}
"#,
        ),
        0
    );
}

/// A spread contributes an unknown number of elements, so the literal has no
/// count to compare against.
#[test]
fn a_spread_in_the_initializer_proves_nothing() {
    assert_eq!(
        count(
            r#"
function pick(others: i32[]): i32 {
    const values: i32[] = [1, ...others, 3];
    return values[2];
}
"#,
        ),
        0
    );
}

/// A local `const` table qualifies the same way a global one does.
#[test]
fn a_constant_index_into_a_local_const_table_is_proved() {
    assert_eq!(
        count(
            r#"
function pick(): i32 {
    const values: i32[] = [1, 2, 3];
    return values[1];
}
"#,
        ),
        1
    );
}

/// Handing the array to somebody else is refused, exactly as it is for the loop
/// rule and for `.rodata` eligibility. Nothing a callee can do changes the
/// caller's length — the array crosses by value — but this analysis proves its
/// property by looking at every mention, and a mention it cannot account for
/// ends the proof.
#[test]
fn handing_a_const_table_to_a_function_proves_nothing() {
    assert_eq!(
        count(
            r#"
function consume(values: i32[]): void {}

function pick(): i32 {
    const values: i32[] = [1, 2, 3];
    consume(values);
    return values[1];
}
"#,
        ),
        0
    );
}

/// A parameter of the same name is a different variable, and the global's
/// count is a statement about the wrong one.
#[test]
fn a_parameter_shadowing_a_global_table_proves_nothing() {
    assert_eq!(
        count(
            r#"
const PRIMES: i32[] = [2, 3, 5, 7];

function third(PRIMES: i32[]): i32 {
    return PRIMES[2];
}
"#,
        ),
        0
    );
}

/// A binding declared inside a block shadows the outer table for the rest of
/// that block.
#[test]
fn a_nested_binding_shadowing_a_const_table_proves_nothing() {
    assert_eq!(
        count(
            r#"
function pick(flag: bool): i32 {
    const values: i32[] = [1, 2, 3];
    if (flag) {
        let values: i32[] = [9];
        return values[2];
    }
    return 0;
}
"#,
        ),
        0
    );
}

/// A `for...of` variable is a binding too, and it is not an array of any known
/// length.
#[test]
fn a_for_of_variable_shadowing_a_const_table_proves_nothing() {
    assert_eq!(
        count(
            r#"
function pick(rows: i32[][]): i32 {
    const values: i32[] = [1, 2, 3];
    for (const values of rows) {
        return values[2];
    }
    return 0;
}
"#,
        ),
        0
    );
}

/// Only a literal settles the index by itself. A name needs a loop.
#[test]
fn a_computed_index_into_a_const_table_proves_nothing() {
    assert_eq!(
        count(
            r#"
function pick(slot: usize): i32 {
    const values: i32[] = [1, 2, 3];
    return values[slot];
}
"#,
        ),
        0
    );
}

/// A table mentioned only from inside a closure never becomes fixed-length: the
/// escape walk counts every mention from a closure body, which is what keeps
/// this rule from having to reason about when the closure runs.
#[test]
fn a_const_table_read_only_from_a_closure_proves_nothing() {
    assert_eq!(
        count(
            r#"
function pick(): i32 {
    const values: i32[] = [1, 2, 3];
    const read = (): i32 => values[1];
    return read();
}
"#,
        ),
        0
    );
}

/// Top-level code is not inside any function body, and it indexes globals too.
#[test]
fn a_constant_index_at_top_level_is_proved() {
    assert_eq!(
        count(
            r#"
const PRIMES: i32[] = [2, 3, 5, 7];
console.log(PRIMES[3]);
"#,
        ),
        1
    );
}

/// `const main = (): void => { ... }` is the shape `tyrus new` generates. Its
/// body has to be judged as an ordinary function body, and the global it reads
/// has to survive the whole-program walk that passes through it.
#[test]
fn an_arrow_main_reads_a_global_table_the_same_way() {
    assert_eq!(
        count(
            r#"
const PRIMES: i32[] = [2, 3, 5, 7];

const main = (): void => {
    console.log(PRIMES[3]);
};
"#,
        ),
        1
    );
}

/// A match pattern binds names with no `VarDecl` anywhere. An arm that captures
/// the table's name is talking about something else, and the outer count does
/// not describe it.
#[test]
fn a_match_pattern_shadowing_a_const_table_proves_nothing() {
    assert_eq!(
        count(
            r#"
function pick(rows: i32[]): i32 {
    const values: i32[] = [1, 2, 3];
    match (rows) {
        values => {
            return values[2];
        }
    }
}
"#,
        ),
        0
    );
}

/// The same gap in the loop rule: rebinding the array's name inside the body
/// makes the name at the indexing stop meaning what the condition proved.
#[test]
fn a_match_pattern_shadowing_the_loop_array_proves_nothing() {
    assert_eq!(
        count(
            r#"
function total(values: i32[], rows: i32[]): i32 {
    let sum = 0;
    for (let i: usize = 0; i < values.length; i += 1) {
        match (rows) {
            values => {
                sum += values[i];
            }
        }
    }
    return sum;
}
"#,
        ),
        0
    );
}

/// Array-pattern bindings are just as local as ordinary match bindings. The
/// rest binding below must not inherit the known length of the outer constant.
#[test]
fn an_array_match_rest_binding_shadows_an_outer_table() {
    assert_eq!(
        count(
            r#"
function pick(rows: i32[]): i32 {
    const rest: i32[] = [1, 2, 3];
    match (rows) {
        [first, ...rest] => {
            return rest[2];
        }
        _ => {
            return first;
        }
    }
}
"#,
        ),
        0
    );
}
