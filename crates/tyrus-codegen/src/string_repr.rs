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

// The helpers land before the representation they serve: `Type::Str` is still a
// bare pointer everywhere else, so nothing calls most of these yet. Flipping the
// representation is one atomic change across the runtime ABI and the code
// generator, and having the shape defined, documented and tested first is what
// keeps that change from also being the change that invents it. The attribute
// comes off with the flip.
#![allow(dead_code)]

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
    /// **This still returns a bare pointer, and that is the point.** The seam
    /// has to exist before the representation moves through it. Of the five
    /// hundred-odd `declare_libc_fn` sites, most pass a pointer that is *not* a
    /// string — an array, a runtime handle, a `printf` format, an out-parameter —
    /// and telling those apart is the tedious, mistake-shaped part of the whole
    /// change. Doing it while every call is still bit-identical means a wrong
    /// answer shows up as a failing test now, instead of as a corrupt argument
    /// after the representation has already moved.
    ///
    /// When the flip comes, this returns [`string_type`](Self::string_type) and
    /// every site that was marked follows at once.
    pub(super) fn string_abi_type(&self) -> BasicTypeEnum<'ctx> {
        self.context
            .ptr_type(inkwell::AddressSpace::default())
            .into()
    }

    /// A `string` value the compiler knows the text of, as a native call wants
    /// to receive it.
    ///
    /// The value-side twin of [`string_abi_type`](Self::string_abi_type), and it
    /// still emits the NUL-terminated global it always did. The classification
    /// problem is the same one: of the sixty-odd `build_global_string_ptr` sites,
    /// some are `printf` formats and libc paths — which stay C strings forever —
    /// and the rest are `string` values that have to become
    /// [`const_string`](Self::const_string) at the flip. Marking them while the
    /// two are identical is what makes that difference reviewable.
    pub(super) fn const_string_abi(&self, text: &str, name: &str) -> BasicValueEnum<'ctx> {
        self.builder
            .build_global_string_ptr(text, name)
            .expect("a global string is always emittable")
            .as_pointer_value()
            .into()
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
        let bytes = text.as_bytes();
        let global = self.module.add_global(
            self.context.i8_type().array_type(bytes.len() as u32),
            None,
            "str_data",
        );
        global.set_initializer(&self.context.const_string(bytes, false));
        global.set_constant(true);
        global.set_linkage(inkwell::module::Linkage::Private);
        global.set_unnamed_addr(true);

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

    /// Both lengths as the single word they are stored in.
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

    /// The character count, as an `i64`. This is what `length` returns, and
    /// reading it — rather than walking the buffer — is the point of the whole
    /// representation.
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

    /// Whether this value is responsible for freeing its buffer.
    ///
    /// The single question every release path has to ask. Freeing a `.rodata`
    /// literal is a crash rather than a leak, and this bit is what tells the two
    /// apart instead of the guesswork the old representation forced.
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
