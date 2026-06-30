import { readFileSync } from "node:fs";

const rules = {
  "exhaustive-match": { default: "error" },
  "no-duplicate-case": { default: "error" },
  "no-duplicate-imports": { default: "warn" },
  "no-empty-block": { default: "warn" },
  "no-empty-catch": { default: "warn" },
  "no-floating-enum": { default: "error" },
  "no-force-unwrap": { default: "warn" },
  "no-heterogeneous-enum": { default: "error" },
  "no-implicit-enum-primitive-cast": { default: "error" },
  "no-implicit-heavy-move": { default: "warn" },
  "no-null-literal": { default: "error" },
  "no-shadow": { default: "warn" },
  "no-string-concat-in-loop": { default: "warn" },
  "no-uninitialized-variable": { default: "warn" },
  "no-unnecessary-allocation": { default: "info" },
  "no-unnecessary-clone": { default: "warn" },
  "no-unreachable-code": { default: "error" },
  "no-unsafe-finally": { default: "error" },
  "no-useless-null-check": { default: "warn" },
  "no-unused-functions": { default: "warn" },
  "no-unused-imports": { default: "warn" },
  "no-unused-vars": { default: "warn" },
  "prefer-borrow": { default: "info" },
  "prefer-const": { default: "warn" },
  "prefer-nullish-coalescing": { default: "info" },
  "use-caught-error": { default: "warn" },
  "validator-decorations-failed": { default: "error" },
  "validator-decorations-redundant": { default: "error" },
};

const schema = JSON.parse(readFileSync("schemas/rsts-lint.schema.json", "utf8"));
const properties = schema.properties ?? {};
const ruleKeys = Object.keys(rules);
const actualKeys = Object.keys(properties);

assertEqual(schema.type, "object", "schema type");
assertEqual(schema.additionalProperties, false, "additionalProperties");
assertArrayEqual(actualKeys, ruleKeys, "rule order");

for (const key of ruleKeys) {
  const actual = properties[key];
  const config = rules[key];

  assertEqual(actual["$ref"], "#/$defs/severity", `${key}.$ref`);
  assertEqual(actual.default, config.default, `${key}.default`);
  assertEqual(typeof actual.description, "string", `${key}.description`);
  assertEqual(actual.description.length > 0, true, `${key}.description not empty`);
}

const docs = readFileSync("../../RSTS-LINT.md", "utf8");
const documentedKeys = [...docs.matchAll(/^## `([^`]+)`$/gm)].map((match) => match[1]);
assertArrayEqual(documentedKeys, ruleKeys, "RSTS-LINT.md section order");

const config = readFileSync("../../crates/rsts-lint/src/config.rs", "utf8");
const configRules = [...config.matchAll(/name: "([^"]+)",/g)].map((match) => match[1]);
assertArrayEqual(configRules, ruleKeys, "RULES order in config.rs");

console.log("rsts-lint schema is in sync");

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
