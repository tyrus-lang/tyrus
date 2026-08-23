//! The `string` representation, and the only place that knows its shape.
//!
//! A `string` value is `{ptr, i64}`: the UTF-8 bytes, then both lengths packed
//! into one word — the byte length in the low half with the ownership bit at its
//! top, and the character count in the high half. It is bit-for-bit
//! `tyrus_string::TyrusString`, whose documentation carries the reasoning; this
//! module is the code side of that contract.
//!
//! # Why the packed word rather than three fields
//!
//! Because that is what the C ABI does with a sixteen-byte struct, and LLVM IR
//! will not do it for you. A declaration written as `{ptr, i32, i32}` puts the
//! three fields in three registers; a `#[repr(C)]` Rust function reading the
//! same struct expects two. Measured against a Rust staticlib, the mismatch
//! loses the character count with no verifier complaint and no crash — `length`
//! simply answers with a wrong number.
//!
//! Describing the value the way the ABI already wants it removes the coercion
//! from every call site instead of leaving five hundred chances to forget it.
//!
//! Everything that reads or builds a string goes through the helpers here.
//! Nothing else should index field `0` or `1` by hand: when small-string
//! optimization adds an inline variant, this module is what changes.

use super::*;
use inkwell::values::{IntValue, PointerValue, StructValue};

/// The ownership bit, at the top of the byte length's half of the packed word.
/// Mirrors `tyrus_string::OWNED`.
const OWNED: u64 = 1 << 31;

/// Mask over the byte length's half of the packed word.
const LENGTH_MASK: u64 = 0xffff_ffff;

impl<'ctx> Codegen<'ctx> {
    /// The LLVM type of a `string` value.
    pub(super) fn string_type(&self) -> inkwell::types::StructType<'ctx> {
        self.context.struct_type(
            &[
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into(),
                self.context.i64_type().into(),
            ],
            false,
        )
    }

    /// The type a `string` has in a native function's signature.
    ///
    /// The seam that made the flip reviewable: it existed first returning a
    /// bare pointer, so the five-hundred-odd `declare_libc_fn` sites could be
    /// classified — most pass a pointer that is *not* a string, an array, a
    /// runtime handle, a `printf` format, an out-parameter — while every call
    /// was still bit-identical and a wrong answer showed up as a failing test
    /// rather than as a corrupt argument. It now returns the struct, and every
    /// site that was marked follows it.
    ///
    /// A signature that takes a `string` and a signature that takes a pointer
    /// are different types now, so the classification is checked rather than
    /// remembered: the cross-check that compares every runtime signature
    /// against its declaration here is a script, not a review.
    pub(super) fn string_abi_type(&self) -> BasicTypeEnum<'ctx> {
        self.string_type().into()
    }

    /// A `string` value the compiler knows the text of, as a native call wants
    /// to receive it.
    ///
    /// The value-side twin of [`string_abi_type`](Self::string_abi_type), and it
    /// emits a `string` value. The classification problem was the same one: of
    /// the sixty-odd `build_global_string_ptr` sites, some are `printf` formats
    /// and libc needles — which stay C strings forever — and the rest were
    /// `string` values that had to become [`const_string`](Self::const_string).
    /// Marking them while the two were identical is what made that difference
    /// reviewable.
    ///
    /// The eighteen that remain are all genuinely C strings. A value that ends
    /// up here by mistake no longer type-checks, which is the difference
    /// between a seam and a convention.
    pub(super) fn const_string_abi(&self, text: &str, name: &str) -> BasicValueEnum<'ctx> {
        self.const_string_named(text, name).into()
    }

    /// `memcmp`, declared once.
    fn memcmp(&self) -> inkwell::values::FunctionValue<'ctx> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        self.declare_libc_fn(
            "memcmp",
            &[pointer.into(), pointer.into(), self.usize_type().into()],
            Some(self.context.i32_type().into()),
        )
    }

    /// Whether two strings hold the same text, as an `i1`.
    ///
    /// Compares the byte lengths first: two strings of different lengths cannot
    /// be equal, and deciding that touches no memory at all — where `strcmp`
    /// walked both buffers until they diverged.
    ///
    /// The guard is expressed as a count of zero rather than as a branch —
    /// `memcmp` with a count of zero reads nothing and answers zero — so this
    /// stays one expression and needs no basic blocks.
    pub(super) fn emit_string_equals(
        &self,
        left: StructValue<'ctx>,
        right: StructValue<'ctx>,
        name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let left_len = self.string_byte_len(left)?;
        let right_len = self.string_byte_len(right)?;
        let same_length = self
            .builder
            .build_int_compare(inkwell::IntPredicate::EQ, left_len, right_len, name)
            .map_err(|error| error.to_string())?;
        // Two values over the *same buffer* are equal without reading a byte of
        // it, and that is not a rare case: assigning a `string` shares the
        // buffer rather than copying it, and identical literals resolve to one
        // global. Comparing them used to walk the whole text to conclude what
        // the pointers already said.
        //
        // Expressed as another way to reach a count of zero rather than as a
        // branch, for the reason the length guard above is: `memcmp` with a
        // count of zero reads nothing and answers zero, so `bytes_match` comes
        // out true and the `and` with `same_length` below decides the result on
        // its own. Same pointer with different lengths — which nothing in this
        // representation can produce, since there is no slicing — still answers
        // false through that guard.
        let same_data = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                self.string_data_ptr(left)?,
                self.string_data_ptr(right)?,
                name,
            )
            .map_err(|error| error.to_string())?;
        let must_compare = self
            .builder
            .build_and(
                same_length,
                self.builder
                    .build_not(same_data, name)
                    .map_err(|error| error.to_string())?,
                name,
            )
            .map_err(|error| error.to_string())?;
        let count = self
            .builder
            .build_select(
                must_compare,
                left_len,
                self.context.i64_type().const_zero(),
                name,
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        let ordering = self
            .builder
            .build_call(
                self.memcmp(),
                &[
                    self.string_data_ptr(left)?.into(),
                    self.string_data_ptr(right)?.into(),
                    count.into(),
                ],
                name,
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: `memcmp` returned no value")?
            .into_int_value();
        let bytes_match = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                ordering,
                self.context.i32_type().const_zero(),
                name,
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_and(same_length, bytes_match, name)
            .map_err(|error| error.to_string())
    }

    /// Lexicographic ordering of two strings, in `strcmp`'s sign convention.
    ///
    /// Separate from [`emit_string_equals`](Self::emit_string_equals) because it
    /// is a different question. Equality can settle on the lengths alone;
    /// ordering cannot — `"ab"` sorts before `"b"` despite being longer — so it
    /// compares the common prefix and falls back to the lengths only when that
    /// prefix ties.
    pub(super) fn emit_string_compare(
        &self,
        left: StructValue<'ctx>,
        right: StructValue<'ctx>,
        name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let i32_type = self.context.i32_type();
        let left_len = self.string_byte_len(left)?;
        let right_len = self.string_byte_len(right)?;
        let shorter = self
            .builder
            .build_int_compare(inkwell::IntPredicate::ULT, left_len, right_len, name)
            .map_err(|error| error.to_string())?;
        let common = self
            .builder
            .build_select(shorter, left_len, right_len, name)
            .map_err(|error| error.to_string())?
            .into_int_value();
        let prefix = self
            .builder
            .build_call(
                self.memcmp(),
                &[
                    self.string_data_ptr(left)?.into(),
                    self.string_data_ptr(right)?.into(),
                    common.into(),
                ],
                name,
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: `memcmp` returned no value")?
            .into_int_value();
        let longer = self
            .builder
            .build_int_compare(inkwell::IntPredicate::UGT, left_len, right_len, name)
            .map_err(|error| error.to_string())?;
        let longer_or_equal = self
            .builder
            .build_select(
                longer,
                i32_type.const_int(1, false),
                i32_type.const_zero(),
                name,
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        // A tie on the common prefix is decided by length: the shorter string
        // sorts first, so `"ab"` comes before `"abc"`.
        let by_length = self
            .builder
            .build_select(shorter, i32_type.const_all_ones(), longer_or_equal, name)
            .map_err(|error| error.to_string())?
            .into_int_value();
        let prefix_ties = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                prefix,
                i32_type.const_zero(),
                name,
            )
            .map_err(|error| error.to_string())?;
        Ok(self
            .builder
            .build_select(prefix_ties, by_length, prefix, name)
            .map_err(|error| error.to_string())?
            .into_int_value())
    }

    /// A heap buffer of `bytes` bytes, for a string this side is producing.
    fn emit_string_buffer(
        &self,
        bytes: IntValue<'ctx>,
        name: &str,
    ) -> Result<PointerValue<'ctx>, String> {
        // Through the runtime, which is where the layout of an owned buffer is
        // defined. Emitting `malloc` here instead was tried and reverted: LLVM
        // does know that function by name, but knowing it was not enough to
        // delete a dead allocation, because deleting the pair also requires the
        // release to be a `free` it knows — and ours is a reference-count
        // decrement. It bought 6% on a microbenchmark in exchange for a second
        // definition of the header layout, which is not a trade worth making.
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let allocate = self.declare_libc_fn(
            "tyrus_string_alloc",
            &[self.usize_type().into()],
            Some(pointer.into()),
        );
        // Lengths are added up in 64 bits whatever the target, while `usize` is
        // 32 bits on wasm32 — so the total is narrowed to the width the
        // allocator was declared with.
        let bytes = self.truncate_to_usize(bytes);
        Ok(self
            .builder
            .build_call(allocate, &[bytes.into()], name)
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: `tyrus_string_alloc` returned no value")?
            .into_pointer_value())
    }

    /// Assembles an owned string from a buffer and the two lengths it holds.
    ///
    /// Every producer of a heap string goes through here, so the packed word is
    /// built in one place: byte length in the low half with the ownership bit,
    /// character count in the high half.
    pub(super) fn build_owned_string(
        &self,
        buffer: PointerValue<'ctx>,
        bytes: IntValue<'ctx>,
        chars: IntValue<'ctx>,
        name: &str,
    ) -> Result<StructValue<'ctx>, String> {
        let i64_type = self.context.i64_type();
        let high = self
            .builder
            .build_left_shift(chars, i64_type.const_int(32, false), name)
            .map_err(|error| error.to_string())?;
        let low = self
            .builder
            .build_or(bytes, i64_type.const_int(OWNED, false), name)
            .map_err(|error| error.to_string())?;
        let packed = self
            .builder
            .build_or(low, high, name)
            .map_err(|error| error.to_string())?;
        self.build_string(buffer, packed, name)
    }

    /// Another reference to a string, for a value that has to outlive whatever
    /// it was read from.
    ///
    /// This allocated and copied until the buffer started carrying a reference
    /// count. It no longer has to: a `string` is immutable, so two values over
    /// one buffer can never disagree, and the copy only ever existed to keep
    /// two owners from freeing it twice. Counting answers that directly, and a
    /// clone of a two-kilobyte string went from a `malloc` and two thousand
    /// bytes of copying to an increment.
    ///
    /// The name stayed `clone` because every caller means the same thing by it:
    /// give me a value I may keep. What changed is the price.
    pub(super) fn emit_string_clone(
        &self,
        value: StructValue<'ctx>,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let share = self.declare_libc_fn(
            "tyrus_string_share",
            &[self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        Ok(self
            .builder
            .build_call(share, &[value.into()], name)
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: `tyrus_string_share` returned no value")?)
    }

    /// One string from many, in a single allocation.
    ///
    /// `a + b + c + d` parses left-nested, so emitting it pairwise allocates an
    /// intermediate per operator and copies the whole growing prefix into each
    /// one: seven allocations and thirteen copies for a chain of seven parts,
    /// quadratic in the bytes moved. Given every operand at once, the total
    /// size is known before anything is allocated, so the answer is one buffer
    /// and one copy per part.
    ///
    /// This is a dividend of the representation rather than a trick: sizing the
    /// buffer up front needs every operand's length *without reading it*, which
    /// is exactly what a length carried in the value provides and what a
    /// NUL-terminated `char*` could never have given — measuring the operands
    /// would have cost the scan the single allocation was meant to save.
    pub(super) fn emit_string_concat_many(
        &self,
        parts: &[StructValue<'ctx>],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let name = "concat";
        debug_assert!(
            parts.len() >= 2,
            "a concatenation chain has at least two operands"
        );

        let byte_lens = parts
            .iter()
            .map(|part| self.string_byte_len(*part))
            .collect::<Result<Vec<_>, _>>()?;
        let mut total_bytes = byte_lens[0];
        for len in &byte_lens[1..] {
            total_bytes = self
                .builder
                .build_int_add(total_bytes, *len, name)
                .map_err(|error| error.to_string())?;
        }

        let buffer = self.emit_string_buffer(total_bytes, name)?;
        let mut offset: Option<IntValue<'ctx>> = None;
        for (part, len) in parts.iter().zip(&byte_lens) {
            let destination = match offset {
                None => buffer,
                Some(at) => unsafe {
                    self.builder
                        .build_gep(self.context.i8_type(), buffer, &[at], name)
                        .map_err(|error| error.to_string())?
                },
            };
            self.builder
                .build_memcpy(destination, 1, self.string_data_ptr(*part)?, 1, *len)
                .map_err(|error| error.to_string())?;
            offset = Some(match offset {
                None => *len,
                Some(at) => self
                    .builder
                    .build_int_add(at, *len, name)
                    .map_err(|error| error.to_string())?,
            });
        }

        let mut total_chars = self.string_char_len(parts[0])?;
        for part in &parts[1..] {
            total_chars = self
                .builder
                .build_int_add(total_chars, self.string_char_len(*part)?, name)
                .map_err(|error| error.to_string())?;
        }

        Ok(self
            .build_owned_string(buffer, total_bytes, total_chars, name)?
            .into())
    }

    pub(super) fn emit_string_concat(
        &self,
        left: StructValue<'ctx>,
        right: StructValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let name = "concat";
        let left_bytes = self.string_byte_len(left)?;
        let right_bytes = self.string_byte_len(right)?;
        let bytes = self
            .builder
            .build_int_add(left_bytes, right_bytes, name)
            .map_err(|error| error.to_string())?;
        let buffer = self.emit_string_buffer(bytes, name)?;
        self.builder
            .build_memcpy(buffer, 1, self.string_data_ptr(left)?, 1, left_bytes)
            .map_err(|error| error.to_string())?;
        let tail = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), buffer, &[left_bytes], name)
                .map_err(|error| error.to_string())?
        };
        self.builder
            .build_memcpy(tail, 1, self.string_data_ptr(right)?, 1, right_bytes)
            .map_err(|error| error.to_string())?;

        let chars = self
            .builder
            .build_int_add(
                self.string_char_len(left)?,
                self.string_char_len(right)?,
                name,
            )
            .map_err(|error| error.to_string())?;
        Ok(self.build_owned_string(buffer, bytes, chars, name)?.into())
    }

    /// A fresh string holding every part in order, in one allocation — what a
    /// template literal produces.
    ///
    /// This replaces a pair of `snprintf` calls: one over a `%s`-per-part
    /// format string to measure, then the identical call again to write. That
    /// measured by walking each part for a terminator, which is both the
    /// second full pass over every value and the reason a template holding a
    /// NUL came out cut short. Here the sizes are already in the values, so
    /// there is nothing to measure and each part is copied exactly once.
    pub(super) fn emit_string_join(
        &self,
        parts: &[StructValue<'ctx>],
        name: &str,
    ) -> Result<StructValue<'ctx>, String> {
        let i64_type = self.context.i64_type();
        if parts.is_empty() {
            return Ok(self.const_string(""));
        }

        let mut bytes = i64_type.const_zero();
        let mut chars = i64_type.const_zero();
        for part in parts {
            bytes = self
                .builder
                .build_int_add(bytes, self.string_byte_len(*part)?, name)
                .map_err(|error| error.to_string())?;
            chars = self
                .builder
                .build_int_add(chars, self.string_char_len(*part)?, name)
                .map_err(|error| error.to_string())?;
        }

        let buffer = self.emit_string_buffer(bytes, name)?;
        let mut offset = i64_type.const_zero();
        for part in parts {
            let part_bytes = self.string_byte_len(*part)?;
            let slot = unsafe {
                self.builder
                    .build_gep(self.context.i8_type(), buffer, &[offset], name)
                    .map_err(|error| error.to_string())?
            };
            self.builder
                .build_memcpy(slot, 1, self.string_data_ptr(*part)?, 1, part_bytes)
                .map_err(|error| error.to_string())?;
            offset = self
                .builder
                .build_int_add(offset, part_bytes, name)
                .map_err(|error| error.to_string())?;
        }

        self.build_owned_string(buffer, bytes, chars, name)
    }

    /// Releases a string's buffer, if the value owns it.
    ///
    /// This is what the ownership bit was for. The old release paths had to
    /// *deduce* whether a pointer came from `.rodata` or from the heap, and
    /// getting that wrong is a crash rather than a leak — the comments in
    /// `arrays.rs` and `methods.rs` are the record of it having happened. Now
    /// the value says so.
    ///
    /// Expressed without a branch: a value that owns nothing yields a null
    /// pointer, and `free(NULL)` is defined to do nothing.
    pub(super) fn emit_string_release(&self, value: StructValue<'ctx>) -> Result<(), String> {
        // Passes the *pointer*, with the ownership bit deciding here whether
        // there is anything to release. Handing over the whole value would be
        // tidier — the runtime could ask both questions itself — and it is
        // exactly what stopped LLVM from recognizing this as the allocator's
        // free: the pointer it must pair with the allocation was buried in a
        // struct. A dead concatenation cost 38,4 ms instead of 5,2 on that.
        //
        // Releasing a null pointer is a no-op, which is what makes the select
        // safe for a borrowed or static value.
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let target = self
            .builder
            .build_select(
                self.string_is_owned(value)?,
                self.string_data_ptr(value)?,
                pointer.const_null(),
                "str_release",
            )
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let release = self.declare_libc_fn("tyrus_string_release_buffer", &[pointer.into()], None);
        self.builder
            .build_call(release, &[target.into()], "")
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// Packs both lengths the way the representation stores them. `owned` is
    /// false for anything the compiler emits into `.rodata`.
    fn packed_lengths(bytes: usize, chars: usize, owned: bool) -> u64 {
        let ownership = if owned { OWNED } else { 0 };
        (bytes as u64 & LENGTH_MASK) | ownership | ((chars as u64 & LENGTH_MASK) << 32)
    }

    /// A constant `string` over text the compiler knows, placed in `.rodata`.
    ///
    /// Both lengths are computed here, at compile time, which is what makes
    /// `"héllo".length` a constant rather than a call: there is no counting left
    /// to do at run time. The value is never owned, so no release path can ever
    /// pick it up.
    ///
    /// The global holds the exact bytes with no terminator. Text that also has
    /// to reach a C function — a `printf` format, a path — needs
    /// [`build_global_string_ptr`](inkwell::builder::Builder::build_global_string_ptr)
    /// instead, which is a different thing that happens to be spelled similarly.
    pub(super) fn const_string(&self, text: &str) -> StructValue<'ctx> {
        self.const_string_named(text, "str_data")
    }

    /// [`const_string`](Self::const_string) with a chosen name for the global.
    ///
    /// The name is what makes the emitted IR readable — and what the codegen
    /// tests match on to tell, say, the `boolean` renderer's `@bool.true` apart
    /// from every other constant in the module.
    pub(super) fn const_string_named(&self, text: &str, name: &str) -> StructValue<'ctx> {
        let bytes = text.as_bytes();
        // Identical text gets one address. That is what makes the shared-buffer
        // shortcut in `emit_string_equals` fire for two separately written
        // literals — comparing `"ready"` against `"ready"` settles on the
        // pointers instead of walking the text.
        //
        // Only the two generic names are interned: `str`, which every string
        // literal in the source asks for, and `str_data`, the default. A global
        // asked for by a *specific* name (`@bool.true`, `@panic.message`,
        // `@regex`) is asked for because something reads the IR by that name,
        // and handing back a differently named global for the same text would
        // break that quietly. `-O3`'s constant merging reaches those anyway;
        // what it does not reach is a development build, which is exactly where
        // this now holds too.
        let interned = matches!(name, "str" | "str_data");
        let global = match interned
            .then(|| self.interned_strings.borrow().get(text).copied())
            .flatten()
        {
            Some(global) => global,
            None => {
                let global = self.module.add_global(
                    self.context.i8_type().array_type(bytes.len() as u32),
                    None,
                    name,
                );
                global.set_initializer(&self.context.const_string(bytes, false));
                global.set_constant(true);
                global.set_linkage(inkwell::module::Linkage::Private);
                global.set_unnamed_addr(true);
                if interned {
                    self.interned_strings
                        .borrow_mut()
                        .insert(text.to_string(), global);
                }
                global
            }
        };

        let packed = Self::packed_lengths(bytes.len(), text.chars().count(), false);
        self.string_type().const_named_struct(&[
            global.as_pointer_value().into(),
            self.context.i64_type().const_int(packed, false).into(),
        ])
    }

    /// A `string` value assembled from parts, for text whose length is only
    /// known at run time.
    pub(super) fn build_string(
        &self,
        data: PointerValue<'ctx>,
        packed: IntValue<'ctx>,
        name: &str,
    ) -> Result<StructValue<'ctx>, String> {
        let value = self
            .builder
            .build_insert_value(self.string_type().get_undef(), data, 0, name)
            .map_err(|error| error.to_string())?;
        Ok(self
            .builder
            .build_insert_value(value, packed, 1, name)
            .map_err(|error| error.to_string())?
            .into_struct_value())
    }

    /// Whether an emitted value is a `string`, decided by its LLVM shape rather
    /// than by a static hint — which is what lets a comparison or a print
    /// recognize one even where the hint is missing.
    pub(super) fn is_string_value(&self, value: BasicValueEnum<'ctx>) -> bool {
        value.is_struct_value() && value.into_struct_value().get_type() == self.string_type()
    }

    /// The UTF-8 bytes. Not a C string: it has no terminator and may hold a NUL.
    pub(super) fn string_data_ptr(
        &self,
        value: StructValue<'ctx>,
    ) -> Result<PointerValue<'ctx>, String> {
        Ok(self
            .builder
            .build_extract_value(value, 0, "str_data")
            .map_err(|error| error.to_string())?
            .into_pointer_value())
    }

    /// Both lengths, as the single word the ABI passes them in.
    ///
    /// The generated code sees a string as `{ptr, i64}`, so the two `u32`
    /// fields arrive as one value and every length question starts here.
    pub(super) fn string_packed_lengths(
        &self,
        value: StructValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        Ok(self
            .builder
            .build_extract_value(value, 1, "str_lengths")
            .map_err(|error| error.to_string())?
            .into_int_value())
    }

    pub(super) fn string_char_len(
        &self,
        value: StructValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        let packed = self.string_packed_lengths(value)?;
        self.builder
            .build_right_shift(
                packed,
                self.context.i64_type().const_int(32, false),
                false,
                "str_char_len",
            )
            .map_err(|error| error.to_string())
    }

    /// The byte length, as an `i64`, with the ownership bit masked away. The
    /// mask is not optional: an owned buffer's raw low half is its length plus
    /// two gibibytes.
    pub(super) fn string_byte_len(
        &self,
        value: StructValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        let packed = self.string_packed_lengths(value)?;
        self.builder
            .build_and(
                packed,
                self.context
                    .i64_type()
                    .const_int(LENGTH_MASK & !OWNED, false),
                "str_byte_len",
            )
            .map_err(|error| error.to_string())
    }

    /// Whether the value owns the buffer it points at, from the ownership bit.
    pub(super) fn string_is_owned(
        &self,
        value: StructValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        let packed = self.string_packed_lengths(value)?;
        let bit = self
            .builder
            .build_and(
                packed,
                self.context.i64_type().const_int(OWNED, false),
                "str_owned_bit",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_int_compare(
                inkwell::IntPredicate::NE,
                bit,
                self.context.i64_type().const_zero(),
                "str_is_owned",
            )
            .map_err(|error| error.to_string())
    }

    /// The absent string a fallible native call reports failure with: a null
    /// pointer and no lengths, matching `TyrusString::null`.
    pub(super) fn null_string(&self) -> StructValue<'ctx> {
        self.string_type().const_named_struct(&[
            self.context
                .ptr_type(inkwell::AddressSpace::default())
                .const_null()
                .into(),
            self.context.i64_type().const_zero().into(),
        ])
    }

    /// Whether a string is the absent value rather than text.
    pub(super) fn string_is_null(
        &self,
        value: StructValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        let data = self.string_data_ptr(value)?;
        self.builder
            .build_is_null(data, "str_is_null")
            .map_err(|error| error.to_string())
    }
}
