import { readFileSync } from "node:fs";

const expected = {
  array_expand: {
    type: "string",
    default: "simple",
    enum: ["simple", "expand-all"],
  },
  arrow_parens: {
    type: "string",
    default: "always",
    enum: ["always", "as-needed"],
  },
  blank_lines: {
    type: "string",
    default: "collapse",
    enum: ["collapse", "off"],
  },
  blank_lines_around_blocks: {
    type: "boolean",
    default: true,
  },
  brace_spacing: {
    type: "boolean",
    default: true,
  },
  brace_style: {
    type: "string",
    default: "same-line",
    enum: ["same-line", "next-line"],
  },
  final_newline: {
    type: "boolean",
    default: true,
  },
  indent_style: {
    type: "string",
    default: "spaces",
    enum: ["spaces", "tab"],
  },
  indent_width: {
    type: "integer",
    default: 4,
    minimum: 0,
  },
  imports_sort: {
    type: "boolean",
    default: true,
  },
  line_width: {
    type: "integer",
    default: 80,
    minimum: 0,
  },
  object_expand: {
    type: "string",
    default: "simple",
    enum: ["simple", "expand-all"],
  },
  quote_style: {
    type: "string",
    default: "double",
    enum: ["double", "single"],
  },
  remove_unused_imports: {
    type: "boolean",
    default: true,
  },
  semicolons: {
    type: "string",
    default: "always",
    enum: ["always", "none"],
  },
  trailing_comma: {
    type: "string",
    default: "es5",
    enum: ["es5", "all", "none"],
  },
};

const schema = JSON.parse(readFileSync("schemas/rsts-fmt.schema.json", "utf8"));
const properties = schema.properties ?? {};
const expectedKeys = Object.keys(expected);
const actualKeys = Object.keys(properties);

assertEqual(schema.type, "object", "schema type");
assertEqual(schema.additionalProperties, false, "additionalProperties");
assertArrayEqual(actualKeys, expectedKeys, "property order");

for (const key of expectedKeys) {
  const actual = properties[key];
  const config = expected[key];

  assertEqual(actual.type, config.type, `${key}.type`);
  assertEqual(actual.default, config.default, `${key}.default`);

  if ("enum" in config) {
    assertArrayEqual(actual.enum, config.enum, `${key}.enum`);
  } else if ("enum" in actual) {
    throw new Error(`${key}.enum must be omitted`);
  }

  if ("minimum" in config) {
    assertEqual(actual.minimum, config.minimum, `${key}.minimum`);
  } else if ("minimum" in actual) {
    throw new Error(`${key}.minimum must be omitted`);
  }
}

const docs = readFileSync("../../RSTS-FMT.md", "utf8");
const documentedKeys = [...docs.matchAll(/^## `([^`]+)`$/gm)].map((match) => match[1]);
assertArrayEqual(documentedKeys, expectedKeys, "RSTS-FMT.md section order");

const main = readFileSync("../../src/main.rs", "utf8");
const boilerplate = extractFmtBoilerplate(main);
assertArrayEqual(Object.keys(boilerplate), expectedKeys, "rsts new boilerplate property order");
for (const key of expectedKeys) {
  assertEqual(boilerplate[key], expected[key].default, `rsts new ${key} default`);
}

const config = readFileSync("../../crates/rsts-fmt/src/config.rs", "utf8");
const configFields = extractConfigFields(config);
assertArrayEqual(configFields, expectedKeys, "Config field order");

console.log("rsts-fmt schema is in sync");

function assertEqual(actual, expectedValue, label) {
  if (actual !== expectedValue) {
    throw new Error(`${label}: expected ${JSON.stringify(expectedValue)}, got ${JSON.stringify(actual)}`);
  }
}

function assertArrayEqual(actual, expectedValue, label) {
  if (!Array.isArray(actual)) {
    throw new Error(`${label}: expected array, got ${JSON.stringify(actual)}`);
  }
  assertEqual(JSON.stringify(actual), JSON.stringify(expectedValue), label);
}

function extractFmtBoilerplate(source) {
  const match = source.match(/let fmt_config = serde_json::json!\(\{([\s\S]*?)\n\s*\}\);/);
  if (!match) {
    throw new Error("Could not find rsts-fmt boilerplate in src/main.rs");
  }
  return JSON.parse(`{${match[1]}\n}`);
}

function extractConfigFields(source) {
  const match = source.match(/pub struct Config \{([\s\S]*?)\n\}/);
  if (!match) {
    throw new Error("Could not find Config struct in crates/rsts-fmt/src/config.rs");
  }
  return [...match[1].matchAll(/pub ([a-z_]+):/g)].map((field) => field[1]);
}
