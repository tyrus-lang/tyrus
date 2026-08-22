use super::*;
use crate::lexer;
use crate::parser::Parser;

fn contained_count(source: &str) -> usize {
    contained_names(source).len()
}

fn contained_names(source: &str) -> Vec<String> {
    let tokens = lexer::lex(source).expect("lexes");
    let program = Parser::new(tokens).parse_program().expect("parses");
    analyze(&program).names().to_vec()
}

/// The shape the whole optimization exists for: a fixed-size array read only by
/// index, inside a loop, so the allocation it avoids happens every iteration.
#[test]
fn an_array_only_indexed_is_contained() {
    assert_eq!(
        contained_count(
            r#"
const main = (): void => {
    let total: i64 = 0;
    for (let i: i32 = 0; i < 10; i += 1) {
        const numbers: i32[] = [1, 2, 3];
        total += numbers[0] as i64;
    }
    console.log(total);
};
"#,
        ),
        1
    );
}

/// Reading the length is the other contained shape, and it may be mixed with
/// indexing.
#[test]
fn indexing_and_length_together_are_contained() {
    assert_eq!(
        contained_count(
            r#"
const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    console.log(numbers[numbers.length - 1]);
};
"#,
        ),
        1
    );
}

/// Writing an element does not move the buffer, so it stays contained.
#[test]
fn assigning_to_an_element_is_contained() {
    assert_eq!(
        contained_count(
            r#"
const main = (): void => {
    let numbers: i32[] = [1, 2, 3];
    numbers[0] = 9;
    console.log(numbers[0]);
};
"#,
        ),
        1
    );
}

/// Every one of these carries the array — or a reference to it — somewhere the
/// scope does not reach, and each is checked on its own so a regression names
/// the shape it broke rather than a count.
#[test]
fn every_escaping_shape_is_refused() {
    let cases = [
        (
            "returned",
            r#"
const build = (): i32[] => {
    const numbers: i32[] = [1, 2, 3];
    return numbers;
};
"#,
        ),
        (
            "assigned to another name",
            r#"
const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    const alias: i32[] = numbers;
    console.log(alias[0]);
};
"#,
        ),
        (
            "passed to a function",
            r#"
const take = (values: i32[]): i32 => values[0];

const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    console.log(take(numbers));
};
"#,
        ),
        (
            "grown by push",
            r#"
const main = (): void => {
    let numbers: i32[] = [1, 2, 3];
    numbers.push(4);
    console.log(numbers[0]);
};
"#,
        ),
        (
            "any method call at all",
            r#"
const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    console.log(numbers.join(","));
};
"#,
        ),
        (
            "iterated, which hands the buffer to the loop",
            r#"
const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    for (const value of numbers) {
        console.log(value);
    }
};
"#,
        ),
        (
            "printed, which is a call",
            r#"
const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    console.log(numbers);
};
"#,
        ),
    ];
    for (label, source) in cases {
        assert_eq!(
            contained_count(source),
            0,
            "an array {label} must not be treated as contained"
        );
    }
}

/// An array put inside another array hands its buffer to that one, which may
/// outlive it. The assertion names the binding rather than counting, because
/// the array it was put *into* is a different declaration with its own answer.
#[test]
fn an_array_put_inside_another_is_refused() {
    let contained = contained_names(
        r#"
const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    const nested: i32[][] = [numbers];
    console.log(nested[0][0]);
};
"#,
    );
    assert!(
        !contained.iter().any(|name| name == "numbers"),
        "an array put inside another must not be contained, got {contained:?}"
    );
}

/// A spread makes the length depend on a value, and a stack slot has to be
/// sized once, at the top of the function.
#[test]
fn a_spread_literal_is_refused() {
    assert_eq!(
        contained_count(
            r#"
const main = (): void => {
    const source: i32[] = [1, 2];
    const numbers: i32[] = [0, ...source];
    console.log(numbers[0]);
};
"#,
        ),
        0
    );
}

/// The question is asked per declaration, not per name. One `numbers` escaping
/// says nothing about another `numbers` in a different scope.
#[test]
fn two_declarations_of_one_name_are_judged_separately() {
    // The outer one escapes by being returned; the inner one is only indexed.
    // Only the inner one qualifies.
    assert_eq!(
        contained_count(
            r#"
const build = (): i32[] => {
    const numbers: i32[] = [1, 2, 3];
    if (numbers[0] === 1) {
        const numbers: i32[] = [4, 5, 6];
        console.log(numbers[0]);
    }
    return numbers;
};
"#,
        ),
        1
    );
}

/// A closure is a frame of its own, so an array declared inside one is judged
/// against that body — and one captured *by* a closure escapes the function
/// that declared it.
#[test]
fn a_captured_array_escapes_and_a_closure_local_does_not() {
    assert_eq!(
        contained_count(
            r#"
const main = (): void => {
    const captured: i32[] = [1, 2, 3];
    const read = (): i32 => captured[0];
    console.log(read());
};
"#,
        ),
        0,
        "an array a closure captures outlives the frame that declared it"
    );
    assert_eq!(
        contained_count(
            r#"
const main = (): void => {
    const read = (): i32 => {
        const inside: i32[] = [1, 2, 3];
        return inside[0];
    };
    console.log(read());
};
"#,
        ),
        1,
        "an array declared inside a closure is contained by that closure"
    );
}

/// An `async` function's locals live in a heap frame that outlives the stack
/// each poll runs on, so nothing declared in one can be contained — reserving
/// the slot on the stack and reading it back after a suspension was a
/// use-after-return that ended in SIGSEGV.
#[test]
fn an_array_in_an_async_function_is_never_contained() {
    assert_eq!(
        contained_count(
            r#"
async function main(): Promise<void> {
    const numbers: i32[] = [1, 2, 3];
    await sleep(1);
    console.log(numbers[0]);
};
"#,
        ),
        0
    );
}

#[test]
fn an_array_in_an_async_arrow_is_never_contained() {
    assert_eq!(
        contained_count(
            r#"
const main = (): void => {
    const task = async (): Promise<i32> => {
        const numbers: i32[] = [1, 2, 3];
        return numbers[0];
    };
};
"#,
        ),
        0
    );
}

/// The conservative half of the rule: a synchronous closure declared inside an
/// async body does have a real stack frame of its own, and gives the
/// optimization up anyway rather than reasoning about which frame it lands in.
#[test]
fn an_array_in_a_closure_nested_in_an_async_function_is_not_contained() {
    assert_eq!(
        contained_count(
            r#"
async function main(): Promise<void> {
    const compute = (): i32 => {
        const numbers: i32[] = [1, 2, 3];
        return numbers[0];
    };
    console.log(compute());
};
"#,
        ),
        0
    );
}

/// And the rule stops at the async body: a synchronous function declared after
/// one still gets the optimization.
#[test]
fn a_synchronous_function_beside_an_async_one_is_still_contained() {
    assert_eq!(
        contained_count(
            r#"
async function load(): Promise<i32> {
    const skipped: i32[] = [1, 2, 3];
    return skipped[0];
}

const main = (): void => {
    const numbers: i32[] = [1, 2, 3];
    console.log(numbers[0]);
};
"#,
        ),
        1
    );
}
