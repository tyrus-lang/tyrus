---
title: Syntax Overview
description: A short overview of the TypeScript-inspired syntax used by rsts.
---

# Syntax Overview

rsts keeps familiar TypeScript syntax where it does not weaken the language guarantees.

## Variables

```rsts
const name: string = "rsts";
let count: i32 = 1;
```

## Functions

```rsts
function add(left: i32, right: i32): i32 {
    return left + right;
}
```

## Objects

```rsts
interface User {
    id: i32;
    name: string;
}
```

## Safety Defaults

- Variables must be initialized before use.
- `null` is represented through optional types like `string?`.
- Non-Copy values follow ownership and move rules.
