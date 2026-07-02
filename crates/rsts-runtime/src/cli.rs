//! Interactive terminal prompts exposed to generated rsts programs through a C
//! ABI, backed by the `inquire` crate. Imported in rsts as `rsts:cli`.
//!
//! The prompt UI renders on stderr (inquire's default), keeping stdout reserved
//! for the program's own `console.log` output. When there is no interactive
//! terminal, or the user cancels, the process aborts via `rsts_panic` (stderr,
//! non-zero exit), per the runtime error convention.
//!
//! Each `*Opts` struct mirrors, field by field, the LLVM layout the code
//! generator materializes for the matching `rsts:cli` option interface (see
//! `rsts-core/src/cli.rs`). Optional fields are pointers: null means absent.

use super::*;
use inquire::validator::Validation;
use inquire::{
    Confirm, CustomType, InquireError, MultiSelect, Password, PasswordDisplayMode, Select, Text,
};
use std::io::IsTerminal;

#[repr(C)]
pub struct InputOpts {
    message: *const c_char,
    default: *const c_char,
    placeholder: *const c_char,
    help: *const c_char,
    min_length: *const i32,
    max_length: *const i32,
}

#[repr(C)]
pub struct PasswordOpts {
    message: *const c_char,
    help: *const c_char,
    confirm: *const bool,
}

#[repr(C)]
pub struct ConfirmOpts {
    message: *const c_char,
    default: *const bool,
    help: *const c_char,
}

#[repr(C)]
pub struct SelectOpts {
    message: *const c_char,
    choices: RstsStringArray,
    default: *const c_char,
    help: *const c_char,
    page_size: *const i32,
}

#[repr(C)]
pub struct MultiSelectOpts {
    message: *const c_char,
    choices: RstsStringArray,
    help: *const c_char,
    page_size: *const i32,
}

#[repr(C)]
pub struct NumberOpts {
    message: *const c_char,
    default: *const f64,
    min: *const f64,
    max: *const f64,
    help: *const c_char,
}

fn cli_panic(message: String) -> ! {
    let message =
        CString::new(message).unwrap_or_else(|_| CString::new("rsts runtime error").unwrap());
    unsafe { rsts_panic(message.as_ptr()) }
}

/// Aborts unless there is an interactive terminal to read from.
fn require_tty(prompt: &str) {
    if !std::io::stdin().is_terminal() {
        cli_panic(format!(
            "error: `{prompt}` requires an interactive terminal (stdin is not a TTY)"
        ));
    }
}

/// Unwraps a prompt result, mapping cancellation and environment failures to a
/// clean runtime abort on stderr.
fn finish<T>(result: Result<T, InquireError>, prompt: &str) -> T {
    match result {
        Ok(value) => value,
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => {
            cli_panic(format!("error: `{prompt}` was cancelled"))
        }
        Err(InquireError::NotTTY) => cli_panic(format!(
            "error: `{prompt}` requires an interactive terminal (stdin is not a TTY)"
        )),
        Err(error) => cli_panic(format!("error: `{prompt}` failed: {error}")),
    }
}

fn required_text(value: *const c_char, prompt: &str) -> String {
    text(value).unwrap_or_else(|_| cli_panic(format!("error: `{prompt}` requires a `message`")))
}

fn optional_text(value: *const c_char) -> Option<String> {
    text(value).ok()
}

/// Reads an optional scalar behind a possibly-null pointer.
unsafe fn read_opt<T: Copy>(pointer: *const T) -> Option<T> {
    if pointer.is_null() {
        None
    } else {
        Some(*pointer)
    }
}

fn choices(array: &RstsStringArray) -> Vec<String> {
    let length = usize::try_from(array.length).unwrap_or(0);
    if array.data.is_null() || length == 0 {
        return Vec::new();
    }
    let slice = unsafe { std::slice::from_raw_parts(array.data, length) };
    slice
        .iter()
        .map(|&pointer| text(pointer).unwrap_or_default())
        .collect()
}

fn alloc(value: &str) -> *mut c_char {
    CString::new(value).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// `options` must point to a valid `InputOpts` with valid C-string fields.
#[no_mangle]
pub unsafe extern "C" fn __rsts_cli_input(options: *const InputOpts) -> *mut c_char {
    require_tty("input");
    let options = &*options;
    let message = required_text(options.message, "input");
    let default = optional_text(options.default);
    let placeholder = optional_text(options.placeholder);
    let help = optional_text(options.help);
    let min_length = read_opt(options.min_length).map(|value| value.max(0) as usize);
    let max_length = read_opt(options.max_length).map(|value| value.max(0) as usize);

    let mut prompt = Text::new(&message);
    if let Some(default) = default.as_deref() {
        prompt = prompt.with_default(default);
    }
    if let Some(placeholder) = placeholder.as_deref() {
        prompt = prompt.with_placeholder(placeholder);
    }
    if let Some(help) = help.as_deref() {
        prompt = prompt.with_help_message(help);
    }
    if let Some(min) = min_length {
        prompt = prompt.with_validator(move |input: &str| {
            if input.chars().count() < min {
                Ok(Validation::Invalid(
                    format!("must be at least {min} characters").into(),
                ))
            } else {
                Ok(Validation::Valid)
            }
        });
    }
    if let Some(max) = max_length {
        prompt = prompt.with_validator(move |input: &str| {
            if input.chars().count() > max {
                Ok(Validation::Invalid(
                    format!("must be at most {max} characters").into(),
                ))
            } else {
                Ok(Validation::Valid)
            }
        });
    }
    alloc(&finish(prompt.prompt(), "input"))
}

/// # Safety
/// `options` must point to a valid `PasswordOpts`.
#[no_mangle]
pub unsafe extern "C" fn __rsts_cli_password(options: *const PasswordOpts) -> *mut c_char {
    require_tty("password");
    let options = &*options;
    let message = required_text(options.message, "password");
    let help = optional_text(options.help);
    let confirm = read_opt(options.confirm).unwrap_or(false);

    // Mask input with `*` so the cursor tracks typing; hidden mode leaves the
    // cursor parked on the prompt prefix, which reads as broken.
    let mut prompt = Password::new(&message).with_display_mode(PasswordDisplayMode::Masked);
    if !confirm {
        prompt = prompt.without_confirmation();
    }
    if let Some(help) = help.as_deref() {
        prompt = prompt.with_help_message(help);
    }
    alloc(&finish(prompt.prompt(), "password"))
}

/// # Safety
/// `options` must point to a valid `ConfirmOpts`.
#[no_mangle]
pub unsafe extern "C" fn __rsts_cli_confirm(options: *const ConfirmOpts) -> bool {
    require_tty("confirm");
    let options = &*options;
    let message = required_text(options.message, "confirm");
    let default = read_opt(options.default);
    let help = optional_text(options.help);

    let mut prompt = Confirm::new(&message);
    if let Some(default) = default {
        prompt = prompt.with_default(default);
    }
    if let Some(help) = help.as_deref() {
        prompt = prompt.with_help_message(help);
    }
    finish(prompt.prompt(), "confirm")
}

/// # Safety
/// `options` must point to a valid `SelectOpts`.
#[no_mangle]
pub unsafe extern "C" fn __rsts_cli_select(options: *const SelectOpts) -> *mut c_char {
    require_tty("select");
    let options = &*options;
    let message = required_text(options.message, "select");
    let items = choices(&options.choices);
    let default = optional_text(options.default);
    let help = optional_text(options.help);
    let page_size = read_opt(options.page_size).map(|value| value.max(1) as usize);

    let mut prompt = Select::new(&message, items.clone());
    if let Some(default) = default.as_deref() {
        if let Some(index) = items.iter().position(|item| item == default) {
            prompt = prompt.with_starting_cursor(index);
        }
    }
    if let Some(page_size) = page_size {
        prompt = prompt.with_page_size(page_size);
    }
    if let Some(help) = help.as_deref() {
        prompt = prompt.with_help_message(help);
    }
    alloc(&finish(prompt.prompt(), "select"))
}

/// # Safety
/// `options` must point to a valid `MultiSelectOpts`; `out` to a valid slot.
#[no_mangle]
pub unsafe extern "C" fn __rsts_cli_multiselect(
    options: *const MultiSelectOpts,
    out: *mut RstsArray,
) {
    require_tty("multiselect");
    let options = &*options;
    let message = required_text(options.message, "multiselect");
    let items = choices(&options.choices);
    let help = optional_text(options.help);
    let page_size = read_opt(options.page_size).map(|value| value.max(1) as usize);

    let mut prompt = MultiSelect::new(&message, items);
    if let Some(page_size) = page_size {
        prompt = prompt.with_page_size(page_size);
    }
    if let Some(help) = help.as_deref() {
        prompt = prompt.with_help_message(help);
    }
    let selected = finish(prompt.prompt(), "multiselect");

    let mut data: Vec<*const c_char> = selected
        .iter()
        .map(|value| alloc(value) as *const c_char)
        .collect();
    let pointer = data.as_mut_ptr();
    let length = data.len() as i64;
    let capacity = data.capacity() as i64;
    std::mem::forget(data);
    if !out.is_null() {
        (*out).data = pointer as *mut u8;
        (*out).length = length;
        (*out).capacity = capacity;
    }
}

/// # Safety
/// `options` must point to a valid `NumberOpts`.
#[no_mangle]
pub unsafe extern "C" fn __rsts_cli_number(options: *const NumberOpts) -> f64 {
    require_tty("number");
    let options = &*options;
    let message = required_text(options.message, "number");
    let default = read_opt(options.default);
    let min = read_opt(options.min);
    let max = read_opt(options.max);
    let help = optional_text(options.help);

    let mut prompt =
        CustomType::<f64>::new(&message).with_error_message("please enter a valid number");
    if let Some(default) = default {
        prompt = prompt.with_default(default);
    }
    if let Some(help) = help.as_deref() {
        prompt = prompt.with_help_message(help);
    }
    if min.is_some() || max.is_some() {
        prompt = prompt.with_validator(move |value: &f64| {
            if let Some(min) = min {
                if *value < min {
                    return Ok(Validation::Invalid(
                        format!("must be at least {min}").into(),
                    ));
                }
            }
            if let Some(max) = max {
                if *value > max {
                    return Ok(Validation::Invalid(format!("must be at most {max}").into()));
                }
            }
            Ok(Validation::Valid)
        });
    }
    finish(prompt.prompt(), "number")
}
