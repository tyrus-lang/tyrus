---
title: Changelog
description: Release notes for tyrus language, compiler, runtime, tooling, and documentation changes.
---

# Changelog

## v0.2.1

A release of corrections. It fixes memory errors in compiled programs, runs the whole language in the browser, makes the formatter keep the meaning of what it formats, and points every error at the place that causes it. Some programs that compiled before are now refused because they were wrong at run time: read the first list before upgrading.

### Changes that may need edits

- `fetch`, `fetch.get` and the other verbs, and `fetch.stream` return `Promise<Result<T, HttpError>>` instead of throwing. Read the answer with `match`, `onfail` or `await fetch(url)?`.
- Changing a collection while it is borrowed or visited by `for...of` is refused (`E0506`).
- A closure that outlives its function works on its own copy, so assigning to a captured variable inside it is refused (`E0436`). Callbacks of `forEach` and local closures may write to outer variables.
- Writing to a `Map` or `Set` an `async` function received or captured is refused (`E0384`), since it holds a copy.
- `match` arms with a literal no longer count as covering the whole type, and a pattern that names an unknown enum, variant or field is refused.
- `===` between enums whose variants hold values is refused: use `match`.
- A function or a promise whose type stores its values differently is no longer accepted in place of another (`E0308`).
- Functions whose `return` statements disagree, or that return an object literal with no declared type, need an explicit return type (`E0283`).
- An interface or enum that contains itself by value is refused (`E3321`).
- `print` and templates refuse what they cannot write, such as functions, instead of printing an empty text. Strings inside a printed value are escaped.
- A web project builds no native binary, refuses modules that only exist natively (`E3318`) and refuses `decimal` (`E3319`).
- `<<` and `>>` bind tighter than comparisons.
- Two routes with the same method and path are refused by `tyrus check`.
- Unknown command line options are refused, and `tyrus fmt` ends with status 1 when it cannot read a file.
- `const` protects arrays at any depth: `grid[0].push(1)` on a `const` binding is refused (`E0384`).
- An object literal thrown without being caught or declared with `throws` is refused (`E3011`), as errors with a named type already were.
- Keeping the result of a call that returns `void`, or using `void` as the type of a value, is refused (`E3325`).
- Diagnostics have codes in the `E####` form only.

### Language

- A condition narrows everything it tests: optionals, unions, `Result` values and the literal field of a union of interfaces, through `&&`, `||` and `!`, in ternaries and in the body of `while` and `for`. A branch that always leaves narrows the rest of the block.
- Assigning inside a narrowed branch may give the variable any value of its declared type again.
- `match` can give its value to a declaration: `const x = match (value) { ... };`.
- Patterns compare every kind of literal by value, accept negative numbers, reach the fields of an object inside a payload, and run a guard only where the pattern matches.
- Elements can be assigned at any depth, with compound operators too: `rows[0].cells[1] += 7`.
- `===` compares optionals and unions with a plain value.
- `a ?? b` accepts an alternative that may be absent too, so `a ?? b ?? "none"` works.
- A field that some variants of a union may leave out reads as `T?`, and a field with one type in every variant can be assigned without settling the variant.
- Closures capture through the closures around them, at any depth.
- Local arrow functions have default parameters, and callback parameters are inferred from the call.
- `(x?: T) => R` keeps its optional parameter, and `T?[]` is an array of optionals.
- Types and enum variants can be named through `import * as name`.
- Nested array literals are inferred, and templates can be nested inside `${...}`.
- `Ok` and `Err` accept any value assignable to the declared type.
- Long chains of operators and of `else if` are accepted, and the nesting limit is reported where it is reached (`E3320`).
- `@optional` and `@notNull` are accepted on fields written with `?`.
- A `loop` without `break value;` used as a value asks for the `break value;` that gives it one.

### Compiled programs

- Closures, enums with values, optionals, unions, `Map` and `Set` own what they hold. This closes many double releases, reads of released memory and leaks, among them values stored in a `Map`, functions kept in fields and arrays, values taken from a `Result`, and lists changed in place.
- Writing through a `&mut` parameter reaches the variable of the caller.
- A value stored as a wider type, such as `i32[]` as `(i32?)[]`, or as an interface with its fields in another order, is rebuilt instead of being read with the wrong layout.
- `match` over an enum without values enters the right arm.
- `finally`, `defer`, `break` and `continue` keep the returned value and the error handlers right.
- Arguments given to `joinAll`, `race`, `connectWebSocket` and `fetch` are released once.
- The `after` cursor given to `findMany` stays usable after the call.
- A `catch` left by a `return`, `break`, `continue` or `throw` inside a nested block releases the error it caught, and so does an `async` function that rethrows it.
- Collections of `tyrus:algorithm` and routers pass from one owner to the next through `return` and assignment, and can be kept across an `await`.
- Types without a name that differ only in their fields no longer share the code that releases them.
- Many `async` forms that failed to build work: destructuring, `await` in assignments and conditions, `onfail` and `catch` inside loops, collections kept across an `await`.
- Effects written before an `await` run in the order they are written.
- `string.search` returns a character position.
- `for...in` visits fields in the order they are declared.

### Web

- `match`, `defer`, `?`, `onfail`, integer division, shifts, conversions, comparisons and copies behave in the browser as they do natively.
- Text and attributes update when a prop, a function they call or a signal of a module changes.
- Text between tags is literal, so an apostrophe is only an apostrophe, and a space between two children on one line is kept.
- Pointer, touch, focus and drag events are typed, with `currentTarget`, `relatedTarget` and `setDragImage`. Elements can be scrolled and can capture the pointer.
- `files`, `readFileAsText`, `readFileAsDataUrl`, `currentDate` and `formatDate` are new.
- `setCount((n) => n + 1)` updates a signal from its current value.
- A timer started by an event handler lives as long as the component, and icons inside keyed lists update.
- `tyrus check` refuses a `<Match>` outside a `<Switch>` (`E3327`), which overflowed the stack in the browser, and a child of `<Switch>` that is not a `<Match>` (`E3326`), which was skipped without a word.
- `condition && <element />` explains that `&&` does not render and offers `condition ? <element /> : <></>` as a Quick Fix.
- The `tyrus:web` reference is organized by topic, with pages for [conditional rendering](./modules/web/conditional-rendering.md), `Show`, `Switch` and `Match`, and every export linked from the overview.

### HTTP and standard library

- The `api` template and the server report a failed start and exit with status 1.
- Network handles are released once, also when they are taken out of a `Result`.
- `Mutex`, `RwLock` and channels hold structs and lists of structs, and a lock is released at the end of its block.
- Servers, timeouts of name lookups and the stream of `reply.stream()` are released.
- `joinAll`, `Promise.all` and `Promise.allSettled` accept promises of `void`, and the calls inside `Promise.allSettled` need no `catch`.
- Models of `tyrus:db` page by cursor.
- `tyrus:db` finds the SQLite file from the project directory, explains a missing table, and accepts integer literals in filters.
- `tyrus:temporal` exports `timeZone` and the rounded differences.
- `fetch` answers a name under `.invalid` with `ERR_HTTP_FETCH_DNS` at once, without asking the network.

### Tools

- `tyrus fmt` never changes what a program means: it keeps needed parentheses, string escapes, decorators and imports, and formatting twice changes nothing. A result that would differ from the original is refused and the file is left as it was.
- `tyrus lint --fix` applies every correction of a file.
- Every command accepts `--help`.
- Errors underline the exact name, field, argument or token, are reported once, and suggest the name that was probably meant.
- `==` and `!=` are explained, with a correction to `===` and `!==` (`E3324`).
- Every syntax error has a position and shows tokens as they are written.
- Errors about an `import` or an `export` show the file, the place and the name that was probably meant, and files that import each other are reported in the editor too (`E3323`).
- The editor resolves, renames and shows the type of names declared by `match` patterns and by `catch`.
- Autocomplete, hover and signature help show every export of the `tyrus:*` modules with the type the compiler checks. The completion of `writeFileSync` no longer inserts an `encoding` argument, types such as `DragEvent` and `FsError` are offered for import, and every example shown on hover compiles.
- `tyrus fmt` keeps the quotation mark that needs fewer escapes: `'{"name":"Ada"}'` is no longer rewritten as `"{\"name\":\"Ada\"}"`, and the examples of the documentation use single quotes where a string holds double quotes.

## v0.2.0

Adds the `tyrus:web` module for browser applications, including UI components, routing, reactive state, server-side rendering, and WebAssembly builds. Adds `tyrus:icons` with tree-shakeable Lucide SVG components. Makes the environment file optional when no environment schema is configured, and improves native linking on macOS and Windows. Includes expanded language, runtime, tooling, and documentation support.

## v0.1.0

Initial release of Tyrus, with a statically typed language, native compilation, and ownership and borrowing checks. Includes project scaffolding, a formatter, linter, and Language Server.
