
// Language semantics. The compiler writes calls of these functions where
// JavaScript's own operator or method would give another answer than the same
// program gives natively. `tyrus_core::web_target` decides when.

class __TyrusPanic extends Error {
    constructor(message) {
        super(message);
        this.name = "TyrusPanic";
    }
}

class __TyrusExit {
    constructor(kind, value) {
        this.kind = kind;
        this.value = value;
    }
}

const __tyrus_thrown_types = new WeakMap();

export function __tyrus_js_panic(message) {
    throw new __TyrusPanic(String(message));
}

// Leaving a function, or a loop, from inside an expression.
export function __tyrus_js_exit(kind, value) {
    throw new __TyrusExit(kind, value);
}

export function __tyrus_js_exited(error, kind) {
    if (error instanceof __TyrusExit && error.kind === kind) return error.value;
    throw error;
}

export function __tyrus_js_left(error, kind) {
    return error instanceof __TyrusExit && error.kind === kind;
}

export function __tyrus_js_try(result) {
    if (result.tag === 0) return result.value;
    throw new __TyrusExit("return", result);
}

export function __tyrus_js_succeeded(result) {
    return result.tag === 0;
}

// What a `Result` holds where a condition settled which side it is.
export function __tyrus_js_outcome(result) {
    return result.tag === 0 ? result.value : result.error;
}

export function __tyrus_js_failed(result) {
    return result !== null && typeof result === "object" && result.tag === 1 && "error" in result;
}

export function __tyrus_js_thrown(value, type) {
    if (value !== null && typeof value === "object") __tyrus_thrown_types.set(value, type);
    return value;
}

// What a `catch` receives. Aborting the program and leaving a function are not
// errors a program can catch.
export function __tyrus_js_caught(error) {
    if (error instanceof __TyrusExit || error instanceof __TyrusPanic) throw error;
    return error;
}

export function __tyrus_js_assert(condition, message) {
    if (!condition) __tyrus_js_panic(message === undefined ? "assertion failed" : message);
}

export function __tyrus_js_assert_equal(left, right) {
    if (!__tyrus_js_data_equals(left, right)) {
        __tyrus_js_panic(`assertion failed: expected ${String(left)} to equal ${String(right)}`);
    }
}

export function __tyrus_js_present(value) {
    return value !== null && value !== undefined;
}

export function __tyrus_js_optional(value, use) {
    return value === null || value === undefined ? undefined : use(value);
}

function __tyrusIsData(value) {
    if (value === null || typeof value !== "object") return false;
    const prototype = Object.getPrototypeOf(value);
    return prototype === Object.prototype || prototype === null;
}

// A value of its own: what is written through the result is not seen through
// the original. Functions and objects the browser owns have one identity.
export function __tyrus_js_copy(value) {
    if (Array.isArray(value)) return value.map(__tyrus_js_copy);
    if (value instanceof Map) {
        return new Map(Array.from(value, ([key, item]) => [__tyrus_js_copy(key), __tyrus_js_copy(item)]));
    }
    if (value instanceof Set) return new Set(Array.from(value, __tyrus_js_copy));
    if (!__tyrusIsData(value)) return value;
    const copied = {};
    for (const key of Object.keys(value)) copied[key] = __tyrus_js_copy(value[key]);
    if (__tyrus_thrown_types.has(value)) __tyrus_thrown_types.set(copied, __tyrus_thrown_types.get(value));
    return copied;
}

// Assigning through a `&mut` reference changes the object its owner holds.
export function __tyrus_js_refill(target, value) {
    if (target === value) return;
    if (Array.isArray(target)) {
        target.length = 0;
        for (const item of value) target.push(item);
    } else if (target instanceof Map) {
        const entries = Array.from(value);
        target.clear();
        for (const [key, item] of entries) target.set(key, item);
    } else if (target instanceof Set) {
        const items = Array.from(value);
        target.clear();
        for (const item of items) target.add(item);
    } else {
        for (const key of Object.keys(target)) if (!(key in value)) delete target[key];
        Object.assign(target, value);
    }
}

function __tyrusCheckedIndex(array, index) {
    if (index < 0) __tyrus_js_panic("value out of range for `usize`");
    if (index >= array.length) {
        __tyrus_js_panic(`array index out of bounds: tried to access index ${index}, but the array has ${array.length} element(s)`);
    }
    return index;
}

export function __tyrus_js_index(array, index) {
    return array[__tyrusCheckedIndex(array, index)];
}

/** The `for...of` loops running over an array, each with the elements it still has to visit. */
const __tyrusVisits = new Set();

export function* __tyrus_js_visited(array) {
    const visit = { array, elements: [...array] };
    __tyrusVisits.add(visit);
    try {
        yield* visit.elements;
    } finally {
        __tyrusVisits.delete(visit);
    }
}

/** A replaced element is seen by the loop that has not reached it; a moved one is not. */
function __tyrusReplaceElement(array, position, value) {
    for (const visit of __tyrusVisits) {
        if (visit.array === array && visit.elements[position] === array[position]) visit.elements[position] = value;
    }
    array[position] = value;
}

export function __tyrus_js_set_index(target, index, value) {
    if (Array.isArray(target)) __tyrusReplaceElement(target, __tyrusCheckedIndex(target, index), value);
    else if (target instanceof Map) target.set(index, value);
    else target[index] = value;
}

export function __tyrus_js_change_index(target, index, change) {
    const position = __tyrusCheckedIndex(target, index);
    __tyrusReplaceElement(target, position, change(target[position]));
}

// `xs[i]++` and its relatives: the index is read once.
export function __tyrus_js_step_index(target, index, decreases, answersBefore) {
    const position = __tyrusCheckedIndex(target, index);
    let value = target[position];
    const before = value;
    if (decreases) value--;
    else value++;
    __tyrusReplaceElement(target, position, value);
    return answersBefore ? before : value;
}

export function __tyrus_js_repeat(value, count) {
    return Array.from({ length: count }, () => __tyrus_js_copy(value));
}

export function __tyrus_js_range(start, end, inclusive) {
    return {
        start,
        end,
        *[Symbol.iterator]() {
            for (let value = start; inclusive ? value <= end : value < end; value++) yield value;
        },
    };
}

// Numbers.

export function __tyrus_js_int_div(left, right) {
    if (right === 0) __tyrus_js_panic("integer division by zero");
    return Math.trunc(left / right) + 0;
}

export function __tyrus_js_int_rem(left, right) {
    if (right === 0) __tyrus_js_panic("integer division by zero");
    return left % right + 0;
}

const __tyrus_integer_bits = { i8: 8, i16: 16, i32: 32, i64: 64, isize: 64, u8: 8, u16: 16, u32: 32, u64: 64, usize: 64 };

function __tyrusBits(type, operate) {
    const bits = __tyrus_integer_bits[type];
    const value = operate(BigInt(bits));
    return Number(type[0] === "u" ? BigInt.asUintN(bits, value) : BigInt.asIntN(bits, value));
}

export function __tyrus_js_bits_shl(left, right, type) {
    return __tyrusBits(type, (bits) => BigInt(left) << BigInt.asUintN(64, BigInt(right)) % bits);
}

export function __tyrus_js_bits_shr(left, right, type) {
    return __tyrusBits(type, (bits) => BigInt(left) >> BigInt.asUintN(64, BigInt(right)) % bits);
}

export function __tyrus_js_bits_ushr(left, right, type) {
    return __tyrusBits(type, (bits) => BigInt.asUintN(Number(bits), BigInt(left)) >> BigInt.asUintN(64, BigInt(right)) % bits);
}

export function __tyrus_js_bits_and(left, right, type) {
    return __tyrusBits(type, () => BigInt(left) & BigInt(right));
}

export function __tyrus_js_bits_or(left, right, type) {
    return __tyrusBits(type, () => BigInt(left) | BigInt(right));
}

export function __tyrus_js_bits_xor(left, right, type) {
    return __tyrusBits(type, () => BigInt(left) ^ BigInt(right));
}

export function __tyrus_js_bits_not(value, type) {
    return __tyrusBits(type, () => ~BigInt(value));
}

export function __tyrus_js_cast(value, type) {
    if (type === "char") return String.fromCodePoint(value);
    if (type === "f32") return Math.fround(value);
    const number = Math.trunc(typeof value === "string" ? value.codePointAt(0) : value) + 0;
    const bits = __tyrus_integer_bits[type];
    const unsigned = type[0] === "u";
    const limit = 2 ** (unsigned ? bits : bits - 1);
    if (!(number >= (unsigned ? 0 : -limit) && number < limit)) {
        __tyrus_js_panic(`value out of range for \`${type}\``);
    }
    return number;
}

function __tyrusParseNumber(text) {
    const trimmed = text.trim();
    if (/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(trimmed)) return Number(trimmed);
    const special = /^([+-]?)(inf|infinity|nan)$/i.exec(trimmed);
    if (!special) return undefined;
    if (special[2].toLowerCase() === "nan") return NaN;
    return special[1] === "-" ? -Infinity : Infinity;
}

export function __tyrus_js_parse_float(text) {
    return __tyrusParseNumber(text);
}

export function __tyrus_js_parse_int(text) {
    const trimmed = text.trim();
    return /^[+-]?\d+$/.test(trimmed) ? Number(trimmed) + 0 : undefined;
}

export function __tyrus_js_string(value) {
    return String(value);
}

export function __tyrus_js_is_nan(value) {
    return Number.isNaN(value);
}

export function __tyrus_js_number_algebraicAdd(left, right) {
    return left + right;
}

export function __tyrus_js_number_algebraicSub(left, right) {
    return left - right;
}

export function __tyrus_js_number_algebraicMul(left, right) {
    return left * right;
}

export function __tyrus_js_number_algebraicDiv(left, right) {
    return left / right;
}

export function __tyrus_js_number_algebraicRem(left, right) {
    return left % right;
}

// Text of a float: always with a decimal point and never with an exponent.
export function __tyrus_js_number_toString(value) {
    if (!Number.isFinite(value)) return String(value);
    if (Object.is(value, -0)) return "-0.0";
    const text = String(value);
    const [mantissa, exponent] = text.split("e");
    if (exponent === undefined) return text.includes(".") ? text : `${text}.0`;
    const sign = mantissa.startsWith("-") ? "-" : "";
    const [whole, fraction = ""] = mantissa.replace("-", "").split(".");
    const digits = whole + fraction;
    const point = whole.length + Number(exponent);
    if (point <= 0) return `${sign}0.${"0".repeat(-point)}${digits}`;
    if (point >= digits.length) return `${sign}${digits}${"0".repeat(point - digits.length)}.0`;
    return `${sign}${digits.slice(0, point)}.${digits.slice(point)}`;
}

// Printing. A shape is the part of a type that changes its text: `f` for a
// float, `c` for a `char`, `s` for a string, `r` for a regex, `o` before an optional, `[`
// before an array, `(..)` for a tuple, `M` before the value of a map,
// `{name:shape,..}` for an object, `^n` for the object n levels up and `?` for
// anything JavaScript writes the same way. `|(..)` is a union, whose value says
// which of the shapes it has.

const __tyrus_shapes = new Map();

function __tyrusShape(source) {
    let parsed = __tyrus_shapes.get(source);
    if (parsed) return parsed;
    let position = 0;
    const open = [];
    const read = () => {
        const kind = source[position++];
        if (kind === "[" || kind === "o" || kind === "M") return { kind, item: read() };
        if (kind === "^") {
            const digits = /^\d+/.exec(source.slice(position))[0];
            position += digits.length;
            return open[open.length - Number(digits)];
        }
        if (kind === "|") return { ...read(), kind };
        if (kind === "(") {
            const items = [];
            while (source[position] !== ")") {
                items.push(read());
                if (source[position] === ",") position++;
            }
            position++;
            return { kind, items };
        }
        if (kind !== "{") return { kind };
        const shape = { kind, fields: [] };
        open.push(shape);
        while (source[position] !== "}") {
            const end = source.indexOf(":", position);
            const name = source.slice(position, end);
            position = end + 1;
            shape.fields.push([name, read()]);
            if (source[position] === ",") position++;
        }
        position++;
        open.pop();
        return shape;
    };
    parsed = read();
    __tyrus_shapes.set(source, parsed);
    return parsed;
}

function __tyrusQuote(text) {
    let quoted = "";
    for (const character of text) {
        const code = character.codePointAt(0);
        if (character === "\\" || character === "\"") quoted += `\\${character}`;
        else if (character === "\n") quoted += "\\n";
        else if (character === "\r") quoted += "\\r";
        else if (character === "\t") quoted += "\\t";
        else if (code < 32 || code >= 127 && code < 160) quoted += `\\u{${code.toString(16)}}`;
        else quoted += character;
    }
    return `"${quoted}"`;
}

function __tyrusHasShape(value, shape) {
    if (shape.kind === "o") return __tyrusHasShape(value, shape.item);
    if (shape.kind === "f") return typeof value === "number";
    if (shape.kind === "r") return value instanceof RegExp;
    if (shape.kind === "[" || shape.kind === "(") return Array.isArray(value);
    if (shape.kind === "{") {
        return typeof value === "object" && !Array.isArray(value)
            && shape.fields.every(([name, item]) => item.kind === "o" || name in value);
    }
    return typeof value !== "object";
}

// `print` leaves an absent field out, and `toString` writes it as `None`.
function __tyrusShow(value, shape, nested, absent) {
    if (shape.kind === "o") shape = shape.item;
    if (value === null || value === undefined) return "None";
    if (shape.kind === "|") {
        const held = shape.items.find((item) => item.kind !== "?" && item.kind !== "s" && __tyrusHasShape(value, item));
        return __tyrusShow(value, held ?? { kind: "?" }, nested, absent);
    }
    switch (shape.kind) {
        case "f": return __tyrus_js_number_toString(value);
        case "s": return nested ? __tyrusQuote(value) : value;
        case "[": return `[${value.map((item) => __tyrusShow(item, shape.item, true, absent)).join(", ")}]`;
        case "(": return `[${value.map((item, index) => __tyrusShow(item, shape.items[index], true, absent)).join(", ")}]`;
        case "{": {
            const fields = shape.fields
                .filter(([name, item]) => absent || item.kind !== "o" || (value[name] !== null && value[name] !== undefined))
                .map(([name, item]) => `${name}: ${__tyrusShow(value[name], item, true, absent)}`);
            return fields.length === 0 ? "{}" : `{ ${fields.join(", ")} }`;
        }
        case "c": return value;
        case "r": return __tyrus_js_regex_toString(value);
        default: return nested && typeof value === "string" ? __tyrusQuote(value) : String(value);
    }
}

export function __tyrus_js_show(value, shape) {
    return __tyrusShow(value, __tyrusShape(shape), false);
}

let __tyrus_print_pending = "";
let __tyrus_print_scheduled = false;

function __tyrusFlushPrint() {
    __tyrus_print_scheduled = false;
    if (__tyrus_print_pending === "") return;
    const line = __tyrus_print_pending;
    __tyrus_print_pending = "";
    console.log(line);
}

// The console writes whole lines, so text without a line break waits for the
// rest of its line until the current task ends.
export function __tyrus_js_print_raw(...values) {
    const lines = (__tyrus_print_pending + values.join(" ")).split("\n");
    __tyrus_print_pending = lines.pop();
    for (const line of lines) console.log(line);
    if (!__tyrus_print_scheduled) {
        __tyrus_print_scheduled = true;
        queueMicrotask(__tyrusFlushPrint);
    }
}

export function __tyrus_js_print_cr(...values) {
    __tyrus_print_pending = "";
    __tyrus_js_print_raw(...values);
}

export function __tyrus_js_print(...values) {
    const line = __tyrus_print_pending + values.join(" ");
    __tyrus_print_pending = "";
    console.log(line);
}

export function __tyrus_js_print_error(...values) {
    console.error(values.join(" "));
}

export function __tyrus_js_print_warn(...values) {
    console.warn(values.join(" "));
}

// Objects.

export function __tyrus_js_data_copy(value) {
    return __tyrus_js_copy(value);
}

export function __tyrus_js_data_equals(left, right) {
    if (left === right) return true;
    if (left === null || left === undefined) return right === null || right === undefined;
    if (typeof left !== "object" || right === null || typeof right !== "object") return false;
    if (Array.isArray(left)) {
        return Array.isArray(right) && left.length === right.length
            && left.every((item, index) => __tyrus_js_data_equals(item, right[index]));
    }
    if (left instanceof Map) {
        return right instanceof Map && left.size === right.size
            && Array.from(left).every(([key, item]) => right.has(key) && __tyrus_js_data_equals(item, right.get(key)));
    }
    if (left instanceof Set) {
        return right instanceof Set && left.size === right.size && Array.from(left).every((item) => right.has(item));
    }
    if (!__tyrusIsData(left) || !__tyrusIsData(right)) return false;
    return Object.keys({ ...left, ...right }).every((key) => __tyrus_js_data_equals(left[key], right[key]));
}

export function __tyrus_js_data_pick(value, keys) {
    const picked = {};
    for (const key of Object.keys(value)) if (keys.includes(key)) picked[key] = __tyrus_js_copy(value[key]);
    return picked;
}

export function __tyrus_js_data_omit(value, keys) {
    const kept = {};
    for (const key of Object.keys(value)) if (!keys.includes(key)) kept[key] = __tyrus_js_copy(value[key]);
    return kept;
}

export function __tyrus_js_data_toString(value, shape) {
    return __tyrusShow(value, __tyrusShape(shape), false, true);
}

function __tyrusJson(value, shape, pretty, indent) {
    if (shape.kind === "o") shape = shape.item;
    if (value === null || value === undefined) return "null";
    const inner = `${indent}    `;
    const wrap = (open, parts, close) => {
        if (parts.length === 0) return open + close;
        return pretty
            ? `${open}\n${inner}${parts.join(`,\n${inner}`)}\n${indent}${close}`
            : open + parts.join(",") + close;
    };
    const member = (name, item, itemShape) => `${JSON.stringify(name)}: ${__tyrusJson(item, itemShape, pretty, inner)}`;
    switch (shape.kind) {
        case "f": return Number.isFinite(value) ? __tyrus_js_number_toString(value) : "null";
        case "[": return wrap("[", Array.from(value, (item) => __tyrusJson(item, shape.item, pretty, inner)), "]");
        case "(": return wrap("[", value.map((item, index) => __tyrusJson(item, shape.items[index], pretty, inner)), "]");
        case "M": return wrap("{", __tyrus_js_map_entries(value).map(([key, item]) => member(String(key), item, shape.item)), "}");
        case "{": return wrap("{", shape.fields
            .filter(([name]) => value[name] !== undefined && value[name] !== null)
            .map(([name, item]) => member(name, value[name], item)), "}");
        default: return JSON.stringify(value, __tyrus_js_json_value);
    }
}

export function __tyrus_js_data_toJson(value, shape, options) {
    return __tyrusJson(value, __tyrusShape(shape), Boolean(options && options.pretty), "");
}

// Replaces, inside `JSON.stringify`, what JSON has no notation for.
export function __tyrus_js_json_value(_key, value) {
    if (value instanceof Map) return Object.fromEntries(value);
    if (value instanceof Set) return Array.from(value);
    return value;
}

const __tyrus_type_descriptions = new Map();

function __tyrusDescribes(value, description) {
    if (description.endsWith("?") && !description.startsWith("=")) {
        return value === null || value === undefined || __tyrusDescribes(value, description.slice(0, -1));
    }
    if (description.startsWith("=")) return value === JSON.parse(description.slice(1));
    switch (description) {
        case "unknown": return true;
        case "array": return Array.isArray(value);
        case "map": return value instanceof Map;
        case "set": return value instanceof Set;
        case "object": return value !== null && typeof value === "object";
        case "string": case "number": case "boolean": case "function": return typeof value === description;
    }
    if (value === null || typeof value !== "object") return false;
    let parsed = __tyrus_type_descriptions.get(description);
    if (!parsed) {
        const open = description.indexOf("{");
        const parts = JSON.parse(description.slice(open));
        parsed = { name: description.slice(0, open), fields: Object.entries(parts) };
        __tyrus_type_descriptions.set(description, parsed);
    }
    const thrown = __tyrus_thrown_types.get(value);
    if (thrown !== undefined && parsed.name !== "") return thrown === parsed.name;
    return parsed.fields.every(([name, type]) => __tyrusDescribes(value[name], type));
}

// Whether a union value is the variant the compiler describes.
export function __tyrus_js_is(value, description) {
    return __tyrusDescribes(value, description);
}

// What `typeof` gives for a union: the name of the first variant that
// describes the value.
export function __tyrus_js_type_name(value, ...variants) {
    for (let index = 0; index < variants.length; index += 2) {
        if (__tyrusDescribes(value, variants[index])) return variants[index + 1];
    }
    return "unknown";
}

// Maps and sets. What arrives decoded from JSON, and the parameters of a
// route, are plain objects.

function __tyrusIsMap(map) {
    return map instanceof Map;
}

export function __tyrus_js_map_new(entries) {
    return new Map(entries === undefined || entries === null ? [] : entries instanceof Map || Array.isArray(entries) ? entries : Object.entries(entries));
}

export function __tyrus_js_set_new(values) {
    return new Set(values === undefined || values === null ? [] : values);
}

export function __tyrus_js_map_entries(map) {
    return __tyrusIsMap(map) ? Array.from(map) : Object.entries(map);
}

export function __tyrus_js_map_keys(map) {
    return __tyrusIsMap(map) ? Array.from(map.keys()) : Object.keys(map);
}

export function __tyrus_js_map_values(map) {
    return __tyrusIsMap(map) ? Array.from(map.values()) : Object.values(map);
}

export function __tyrus_js_map_size(map) {
    return __tyrusIsMap(map) ? map.size : Object.keys(map).length;
}

export function __tyrus_js_map_has(map, key) {
    return __tyrusIsMap(map) ? map.has(key) : Object.prototype.hasOwnProperty.call(map, key);
}

export function __tyrus_js_map_get(map, key) {
    return __tyrusIsMap(map) ? map.get(key) : map[key];
}

export function __tyrus_js_map_set(map, key, value) {
    if (__tyrusIsMap(map)) map.set(key, value);
    else map[key] = value;
    return map;
}

export function __tyrus_js_map_delete(map, key) {
    if (__tyrusIsMap(map)) return map.delete(key);
    return __tyrus_js_map_has(map, key) && delete map[key];
}

export function __tyrus_js_map_getOrInsert(map, key, fallback) {
    if (!__tyrus_js_map_has(map, key)) __tyrus_js_map_set(map, key, fallback());
    return __tyrus_js_map_get(map, key);
}

export function __tyrus_js_set_values(set) {
    return Array.from(set);
}

// Strings count characters, not UTF-16 units.

function __tyrusPoints(text) {
    return /[\ud800-\udfff]/.test(text) ? Array.from(text) : null;
}

export function __tyrus_js_str_length(text) {
    const points = __tyrusPoints(text);
    return points ? points.length : text.length;
}

function __tyrusSlice(text, start, end) {
    const points = __tyrusPoints(text);
    return points ? points.slice(start, end).join("") : text.slice(start, end);
}

function __tyrusCharIndex(text, unit) {
    return unit < 0 ? -1 : __tyrus_js_str_length(text.slice(0, unit));
}

function __tyrusUnit(text, index) {
    return __tyrusSlice(text, 0, index).length;
}

export function __tyrus_js_str_slice(text, start = 0, end = undefined) {
    return __tyrusSlice(text, start, end);
}

export function __tyrus_js_str_substring(text, start, end = __tyrus_js_str_length(text)) {
    const from = Math.max(0, Math.min(start, end));
    return __tyrusSlice(text, from, Math.max(0, start, end));
}

export function __tyrus_js_str_charAt(text, index) {
    const points = __tyrusPoints(text) ?? text;
    return points[index < 0 ? Math.max(0, points.length + index) : index] ?? "";
}

export function __tyrus_js_str_charCodeAt(text, index) {
    const character = __tyrus_js_str_charAt(text, index);
    return character === "" ? -1 : character.codePointAt(0);
}

export function __tyrus_js_str_chars(text) {
    return Array.from(text);
}

export function __tyrus_js_str_graphemes(text) {
    if (typeof Intl === "undefined" || !Intl.Segmenter) return Array.from(text);
    return Array.from(new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(text), (part) => part.segment);
}

export function __tyrus_js_str_indexOf(text, search, from = 0) {
    const start = from < 0 ? Math.max(0, __tyrus_js_str_length(text) + from) : from;
    return __tyrusCharIndex(text, text.indexOf(search, __tyrusUnit(text, start)));
}

export function __tyrus_js_str_lastIndexOf(text, search, from = undefined) {
    return __tyrusCharIndex(text, from === undefined
        ? text.lastIndexOf(search)
        : text.lastIndexOf(search, __tyrusUnit(text, Math.max(0, from))));
}

export function __tyrus_js_str_count(text, search) {
    if (search === undefined) return __tyrus_js_str_length(text);
    return search === "" ? 0 : text.split(search).length - 1;
}

export function __tyrus_js_str_split(text, separator) {
    if (separator === "") return Array.from(text);
    if (typeof separator === "string") return text.split(separator);
    const parts = [];
    let start = 0;
    for (const match of text.matchAll(__tyrusEvery(separator))) {
        parts.push(text.slice(start, match.index));
        start = match.index + match[0].length;
    }
    parts.push(text.slice(start));
    return parts;
}

function __tyrusPad(text, length, fill) {
    const missing = length - __tyrus_js_str_length(text);
    if (missing <= 0 || fill === "") return "";
    const characters = Array.from(fill);
    return Array.from({ length: missing }, (_, index) => characters[index % characters.length]).join("");
}

export function __tyrus_js_str_padStart(text, length, fill = " ") {
    return __tyrusPad(text, length, fill) + text;
}

export function __tyrus_js_str_padEnd(text, length, fill = " ") {
    return text + __tyrusPad(text, length, fill);
}

export function __tyrus_js_str_repeat(text, count) {
    return text.repeat(Math.max(0, count));
}

export function __tyrus_js_str_truncate(text, length) {
    return __tyrusSlice(text, 0, Math.max(0, length));
}

export function __tyrus_js_str_truncateEllipsis(text, length) {
    if (__tyrus_js_str_length(text) <= length) return text;
    return length <= 3 ? __tyrus_js_str_truncate(text, length) : `${__tyrusSlice(text, 0, length - 3)}...`;
}

function __tyrusWords(text) {
    const words = [];
    let current = "";
    let afterUpper = false;
    for (const character of text) {
        if (character === " " || character === "_" || character === "-") {
            if (current !== "") words.push(current);
            current = "";
            afterUpper = false;
        } else if (/\p{Uppercase}/u.test(character)) {
            if (current !== "" && !afterUpper) {
                words.push(current);
                current = "";
            }
            current += Array.from(character.toLowerCase())[0];
            afterUpper = true;
        } else {
            current += character;
            afterUpper = false;
        }
    }
    if (current !== "") words.push(current);
    return words;
}

function __tyrusCapitalize(word) {
    const [first, ...rest] = Array.from(word);
    return first.toUpperCase() + rest.join("");
}

export function __tyrus_js_str_toSlugCase(text) {
    return __tyrusWords(text.normalize("NFD").replace(/[^\p{Alphabetic}\p{N} _-]|[̀-ͯ]/gu, "")).join("-");
}

export function __tyrus_js_str_toDashCase(text) {
    return __tyrusWords(text).join("-");
}

export function __tyrus_js_str_toKebabCase(text) {
    return __tyrusWords(text).join("-");
}

export function __tyrus_js_str_toSnakeCase(text) {
    return __tyrusWords(text).join("_");
}

export function __tyrus_js_str_toPascalCase(text) {
    return __tyrusWords(text).map(__tyrusCapitalize).join("");
}

export function __tyrus_js_str_toCamelCase(text) {
    return __tyrusWords(text).map((word, index) => index === 0 ? word : __tyrusCapitalize(word)).join("");
}

const __tyrus_html_entities = { "&lt;": "<", "&gt;": ">", "&amp;": "&", "&quot;": "\"", "&#39;": "'", "&apos;": "'", "&#60;": "<", "&#62;": ">", "&#38;": "&", "&#34;": "\"" };

export function __tyrus_js_str_stripHtml(text) {
    return text.replace(/<[^>]*(>|$)/g, "").replace(/&[#a-z0-9]+;/g, (entity) => __tyrus_html_entities[entity] ?? entity);
}

export function __tyrus_js_str_escapeHtml(text) {
    const escapes = { "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;" };
    return text.replace(/[&<>"']/g, (character) => escapes[character]);
}

export function __tyrus_js_str_urlEncode(text) {
    return encodeURIComponent(text).replace(/[!'()*]/g, (character) => `%${character.charCodeAt(0).toString(16).toUpperCase()}`);
}

export function __tyrus_js_str_urlDecode(text) {
    try {
        return decodeURIComponent(text.replace(/%(?![0-9a-f]{2})/gi, "%25"));
    } catch {
        return text;
    }
}

// Regular expressions. The compiler translates the pattern; `source` keeps what
// the program wrote.

export function __tyrus_js_regex(pattern, flags, source) {
    const regex = new RegExp(pattern, flags);
    regex.tyrusSource = source;
    return regex;
}

function __tyrusEvery(regex) {
    return new RegExp(regex.source, `${regex.flags}g`);
}

function __tyrusCaptures(match) {
    return Array.from(match, (capture) => capture ?? "");
}

export function __tyrus_js_regex_exec(regex, text) {
    const match = regex.exec(text);
    return match ? __tyrusCaptures(match) : undefined;
}

export function __tyrus_js_regex_execAll(regex, text) {
    const matches = Array.from(text.matchAll(__tyrusEvery(regex)), __tyrusCaptures);
    return matches.length === 0 ? undefined : matches;
}

export function __tyrus_js_regex_toString(regex) {
    return regex.tyrusSource ?? String(regex);
}

export function __tyrus_js_str_match(text, regex) {
    return __tyrus_js_regex_exec(regex, text);
}

export function __tyrus_js_str_matchAll(text, regex) {
    return __tyrus_js_regex_execAll(regex, text);
}

export function __tyrus_js_str_search(text, regex) {
    return __tyrusCharIndex(text, text.search(regex));
}

export function __tyrus_js_str_replace(text, search, replacement) {
    if (typeof search === "string") return text.replace(search, () => replacement);
    const match = search.exec(text);
    if (!match) return text;
    const expanded = replacement.replace(/\$(?:(\$)|\{([^}]*)\}|([0-9A-Za-z_]+))/g, (_, dollar, braced, plain) => {
        if (dollar) return "$";
        const name = braced ?? plain;
        return (/^\d+$/.test(name) ? match[Number(name)] : match.groups && match.groups[name]) ?? "";
    });
    return text.slice(0, match.index) + expanded + text.slice(match.index + match[0].length);
}

export function __tyrus_js_char_isDigit(character) {
    return /\p{N}/u.test(character);
}

export function __tyrus_js_char_isAlphabetic(character) {
    return /\p{Alphabetic}/u.test(character);
}

export function __tyrus_js_char_isAlphanumeric(character) {
    return /[\p{Alphabetic}\p{N}]/u.test(character);
}

export function __tyrus_js_char_isWhitespace(character) {
    return /\p{White_Space}/u.test(character);
}

// Arrays.

function __tyrusCompare(left, right) {
    if (left === right) return 0;
    if (typeof left !== "string") return left < right ? -1 : 1;
    const a = Array.from(left);
    const b = Array.from(right);
    for (let index = 0; index < a.length && index < b.length; index++) {
        if (a[index] !== b[index]) return a[index].codePointAt(0) - b[index].codePointAt(0);
    }
    return a.length - b.length;
}

export function __tyrus_js_array_copy(array) {
    return __tyrus_js_copy(array);
}

export function __tyrus_js_array_equals(left, right) {
    return __tyrus_js_data_equals(left, right);
}

function __tyrusIndexOf(array, value) {
    return array.findIndex((item) => __tyrus_js_data_equals(item, value));
}

export function __tyrus_js_array_includes(array, value) {
    return __tyrusIndexOf(array, value) >= 0;
}

export function __tyrus_js_array_first(array) {
    return array[0];
}

export function __tyrus_js_array_last(array) {
    return array[array.length - 1];
}

export function __tyrus_js_array_keys(array) {
    return array.map((_, index) => index);
}

export function __tyrus_js_array_values(array) {
    return array.slice();
}

export function __tyrus_js_array_entries(array) {
    return array.map((item, index) => [index, item]);
}

export function __tyrus_js_array_sum(array) {
    return array.reduce((total, item) => total + item, 0);
}

export function __tyrus_js_array_product(array) {
    return array.reduce((total, item) => total * item, 1);
}

export function __tyrus_js_array_avg(array) {
    return array.length === 0 ? undefined : __tyrus_js_array_sum(array) / array.length;
}

export function __tyrus_js_array_sumBy(array, key) {
    return __tyrus_js_array_sum(array.map((item) => item[key]));
}

export function __tyrus_js_array_avgBy(array, key) {
    return __tyrus_js_array_avg(array.map((item) => item[key]));
}

export function __tyrus_js_array_count(array, wanted) {
    if (arguments.length === 1) return array.length;
    const matches = typeof wanted === "function" ? wanted : (item) => __tyrus_js_data_equals(item, wanted);
    return array.filter((item, index) => matches(item, index, array)).length;
}

export function __tyrus_js_array_partition(array, test, ...values) {
    const accepts = typeof test === "function"
        ? test
        : values.length === 0 ? (item) => item[test] : (item) => values.includes(item[test]);
    const accepted = [];
    const rejected = [];
    for (const item of array) (accepts(item) ? accepted : rejected).push(item);
    return [accepted, rejected];
}

export function __tyrus_js_array_groupBy(array, key) {
    const groups = new Map();
    const keyOf = typeof key === "function" ? key : (item) => item[key];
    for (const item of array) {
        const name = keyOf(item);
        if (groups.has(name)) groups.get(name).push(item);
        else groups.set(name, [item]);
    }
    return groups;
}

export function __tyrus_js_array_unique(array) {
    const scalars = new Set();
    const kept = [];
    for (const item of array) {
        if (item !== null && typeof item === "object") {
            if (__tyrusIndexOf(kept, item) < 0) kept.push(item);
        } else if (!scalars.has(item)) {
            scalars.add(item);
            kept.push(item);
        }
    }
    return kept;
}

export function __tyrus_js_array_uniqueBy(array, key) {
    const keyOf = typeof key === "function" ? key : (item) => item[key];
    const seen = new Set();
    return array.filter((item) => {
        const name = keyOf(item);
        if (seen.has(name)) return false;
        seen.add(name);
        return true;
    });
}

export function __tyrus_js_array_toggle(array, item, key) {
    const index = key === undefined
        ? __tyrusIndexOf(array, item)
        : array.findIndex((other) => __tyrus_js_data_equals(other[key], item[key]));
    return index < 0 ? [...array, item] : array.filter((_, other) => other !== index);
}

export function __tyrus_js_array_toggleAll(array, items) {
    return items.reduce((toggled, item) => __tyrus_js_array_toggle(toggled, item), array.slice());
}

export function __tyrus_js_array_sort(array) {
    return array.sort(__tyrusCompare);
}

export function __tyrus_js_array_toSorted(array) {
    return array.slice().sort(__tyrusCompare);
}

export function __tyrus_js_array_sortBy(array, key, order) {
    const direction = order === "desc" ? -1 : 1;
    return array.sort((left, right) => direction * __tyrusCompare(left[key], right[key]));
}

export function __tyrus_js_array_sortedBy(array, key, order) {
    return __tyrus_js_array_sortBy(array.slice(), key, order);
}

export function __tyrus_js_array_rotate(array, amount) {
    if (array.length > 1) {
        const shift = (amount % array.length + array.length) % array.length;
        array.push(...array.splice(0, shift));
    }
    return array;
}

export function __tyrus_js_array_splitAt(array, index) {
    return [array.slice(0, index), array.slice(index)];
}

export function __tyrus_js_array_windows(array, size) {
    if (size <= 0) __tyrus_js_panic("windows size must be greater than zero");
    return array.length < size ? [] : Array.from({ length: array.length - size + 1 }, (_, start) => array.slice(start, start + size));
}

export function __tyrus_js_array_scan(array, callback, initial) {
    if (typeof callback !== "function") [callback, initial] = [initial, callback];
    const totals = [initial];
    for (const item of array) totals.push(callback(totals[totals.length - 1], item));
    return totals;
}

export function __tyrus_js_array_cartesianProduct(array, other) {
    return array.flatMap((left) => other.map((right) => [left, right]));
}

export function __tyrus_js_array_zip(array, other) {
    if (array.length !== other.length) {
        throw __tyrus_js_thrown({
            code: "ERR_ARRAY_ZIP_MISMATCH",
            message: "zip: arrays passed to zip must have the same length",
        }, "ZipError");
    }
    return array.map((item, index) => [item, other[index]]);
}

export function __tyrus_js_array_transpose(rows) {
    if (rows.length === 0) return [];
    if (rows.some((row) => row.length !== rows[0].length)) __tyrus_js_panic("transpose requires rows with equal length");
    return rows[0].map((_, column) => rows.map((row) => row[column]));
}

function __tyrusRandomIndex(length) {
    return Math.floor(Math.random() * length);
}

export function __tyrus_js_array_random(array) {
    if (array.length === 0) __tyrus_js_panic("cannot select a random element from an empty array");
    return array[__tyrusRandomIndex(array.length)];
}

export function __tyrus_js_array_shuffle(array) {
    const shuffled = array.slice();
    for (let index = shuffled.length - 1; index > 0; index--) {
        const other = __tyrusRandomIndex(index + 1);
        [shuffled[index], shuffled[other]] = [shuffled[other], shuffled[index]];
    }
    return shuffled;
}

export function __tyrus_js_array_sample(array, count, options) {
    if (options && options.repeat) {
        return array.length === 0 ? [] : Array.from({ length: count }, () => __tyrus_js_array_random(array));
    }
    return __tyrus_js_array_shuffle(array).slice(0, count);
}

// A scope with finalizers. On an error every `errdefer` runs first, and each
// kind runs from the last registered to the first.
export function __tyrus_js_scope() {
    const always = [];
    const onError = [];
    let failed = false;
    let aborted = false;
    return {
        defer: (run) => { always.push(run); },
        errdefer: (run) => { onError.push(run); },
        leave: (value) => {
            failed = __tyrus_js_failed(value) || value === undefined && onError.length > 0;
            return value;
        },
        fail: (error) => {
            aborted = error instanceof __TyrusPanic;
            failed = error instanceof __TyrusExit
                ? error.kind === "return" && __tyrus_js_failed(error.value)
                : true;
            return error;
        },
        finish: () => {
            if (aborted) return;
            if (failed) while (onError.length > 0) onError.pop()();
            while (always.length > 0) always.pop()();
        },
    };
}

/** A field of a browser object that its type names differently. */
export function __tyrus_js_browser_field(object, field) {
    if (object === undefined || object === null) return undefined;
    switch (field) {
        case "files":
            return object.files ? Array.from(object.files) : undefined;
        case "dataTransfer.files":
            return Array.from(object.files ?? []);
        case "touchesCount":
            return object.touches ? object.touches.length : 0;
        default:
            return object.type === "focus" || object.type === "focusin";
    }
}
