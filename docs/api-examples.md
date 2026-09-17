---
title: Runtime API Examples
description: Practical tyrus examples for interfaces, validators, pattern matching, pipelines, and native modules.
---

# Runtime API Examples

These examples show the style expected from tyrus programs: TypeScript-like syntax, explicit types where they help readers, native runtime modules, and Rust-backed safety semantics.

## Interface and Validators

<!-- @include: ./.fragments/api-examples/interface-and-validators.md -->

Validator decorations are checked at compile time for literal values and at runtime for dynamic values.

## Pattern Matching

<!-- @include: ./.fragments/api-examples/pattern-matching.md -->

`match` over closed sets is checked for exhaustiveness.

## Pipeline Operator

<!-- @include: ./.fragments/api-examples/pipeline-operator.md -->

The placeholder `%` marks where the piped value is passed to the next call.

## File Module

<!-- @include: ./.fragments/api-examples/file-module.md -->

`tyrus:fs` is implemented by the native runtime, not by Node.js.

## HTTP Controller

<!-- @include: ./.fragments/api-examples/http-controller.md -->

API lint rules prefer `HttpStatus`, require successful controller paths to send a response, and keep route, controller, service, and repository layers separated.

## CLI Helpers

<!-- @include: ./.fragments/api-examples/cli-helpers.md -->

Terminal UI chrome goes to stderr so stdout remains useful for data output.
