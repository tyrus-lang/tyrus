//! Canonical metadata for public `E####` compiler diagnostics.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCategory {
    Parse,
    Name,
    Type,
    Ownership,
    ControlFlow,
    Module,
    Pattern,
    Enum,
    Validation,
    RuntimeSafety,
}

impl DiagnosticCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Parse => "Parse",
            Self::Name => "Name resolution",
            Self::Type => "Type checking",
            Self::Ownership => "Ownership",
            Self::ControlFlow => "Control flow",
            Self::Module => "Modules",
            Self::Pattern => "Patterns",
            Self::Enum => "Enums",
            Self::Validation => "Validation",
            Self::RuntimeSafety => "Runtime safety",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticStatus {
    Stable,
    Deprecated,
}

impl DiagnosticStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stable => "Stable",
            Self::Deprecated => "Deprecated",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticCode {
    pub code: &'static str,
    pub title: &'static str,
    pub category: DiagnosticCategory,
    pub status: DiagnosticStatus,
    pub documentation_anchor: &'static str,
}

macro_rules! diagnostic {
    ($code:literal, $title:literal, $category:ident) => {
        DiagnosticCode {
            code: $code,
            title: $title,
            category: DiagnosticCategory::$category,
            status: DiagnosticStatus::Stable,
            documentation_anchor: "error-codes",
        }
    };
}

/// Every public language diagnostic code, sorted lexicographically by code.
pub static CODES: &[DiagnosticCode] = &[
    diagnostic!("E0001", "Unexpected token", Parse),
    diagnostic!("E0002", "Invalid syntax", Parse),
    diagnostic!("E0003", "Reserved keyword", Parse),
    diagnostic!("E0004", "Non-exhaustive match", Pattern),
    diagnostic!("E0034", "Multiple applicable items", Name),
    diagnostic!("E0057", "Wrong callback parameter count", Type),
    diagnostic!("E0061", "Wrong argument count", Type),
    diagnostic!("E0063", "Missing object field", Type),
    diagnostic!("E0069", "Invalid return", ControlFlow),
    diagnostic!("E0107", "Wrong generic argument count", Type),
    diagnostic!("E0268", "Invalid continue", ControlFlow),
    diagnostic!("E0269", "Invalid break", ControlFlow),
    diagnostic!(
        "E0277",
        "Trait or capability requirement not satisfied",
        Type
    ),
    diagnostic!("E0282", "Type annotations needed", Type),
    diagnostic!("E0308", "Mismatched types", Type),
    diagnostic!("E0309", "Invalid regular expression flag", Validation),
    diagnostic!(
        "E0310",
        "Object literal needs an interface annotation",
        Type
    ),
    diagnostic!("E0315", "Invalid assignment target", Type),
    diagnostic!("E0316", "Invalid destructuring assignment", Type),
    diagnostic!("E0368", "Invalid compound assignment", Type),
    diagnostic!("E0369", "Unsupported binary operation", Type),
    diagnostic!(
        "E0381",
        "Use of possibly uninitialized variable",
        ControlFlow
    ),
    diagnostic!("E0382", "Use of moved value", Ownership),
    diagnostic!("E0384", "Assignment to immutable binding", Ownership),
    diagnostic!("E0412", "Unknown type", Name),
    diagnostic!("E0425", "Unknown name", Name),
    diagnostic!("E0428", "Duplicate definition", Name),
    diagnostic!("E0432", "Unresolved import", Module),
    diagnostic!("E0433", "Unresolved module or type", Module),
    diagnostic!("E0434", "Test framework outside a test file", Module),
    diagnostic!(
        "E0435",
        "Invalid value in a constant expression",
        Validation
    ),
    diagnostic!(
        "E0436",
        "Functional array operation has no return value",
        Type
    ),
    diagnostic!("E0500", "Assignment to immutable captured value", Ownership),
    diagnostic!("E0502", "Conflicting borrow", Ownership),
    diagnostic!("E0505", "Move while borrowed", Ownership),
    diagnostic!("E0506", "Assignment while borrowed", Ownership),
    diagnostic!("E0529", "Invalid pattern", Pattern),
    diagnostic!("E0571", "Invalid break value", ControlFlow),
    diagnostic!("E0572", "Invalid continue target", ControlFlow),
    diagnostic!("E0580", "Invalid function declaration", Type),
    diagnostic!("E0583", "Module file not found", Module),
    diagnostic!("E0599", "Unknown method", Name),
    diagnostic!("E0601", "Missing entry point", Module),
    diagnostic!("E0605", "Invalid type cast", Type),
    diagnostic!("E0606", "Index out of bounds", RuntimeSafety),
    diagnostic!("E0608", "Cannot index this value", Type),
    diagnostic!("E0609", "Unknown field", Name),
    diagnostic!("E0618", "Called non-function value", Type),
    diagnostic!("E0658", "Unsupported language feature", Type),
    diagnostic!("E0701", "Invalid enum representation", Enum),
    diagnostic!("E0702", "Mixed enum member types", Enum),
    diagnostic!("E0703", "Mixed automatic and explicit enum values", Enum),
    diagnostic!("E0705", "Enum member value out of range", Enum),
    diagnostic!("E0706", "Value does not fit its type", Type),
    diagnostic!("E0707", "Invalid numeric limit", Type),
    diagnostic!("E0708", "Invalid character literal", Type),
    diagnostic!("E0716", "Forced optional unwrap", Type),
    diagnostic!("E0717", "Invalid template format specifier", Type),
    diagnostic!("E0747", "Invalid compile-time array argument", Type),
    diagnostic!("E0790", "Invalid array match pattern", Pattern),
    diagnostic!("E0791", "Multiple array rest patterns", Pattern),
    diagnostic!("E0792", "Array rest pattern is not last", Pattern),
    diagnostic!("E0793", "Invalid array rest binding", Pattern),
    diagnostic!("E0794", "Value not representable as unknown", Type),
    diagnostic!("E0795", "Invalid typeof category", Type),
    diagnostic!(
        "E1355",
        "Invalid compile-time evaluation target",
        Validation
    ),
    diagnostic!("E1356", "Compile-time evaluation failed", Validation),
    diagnostic!("E2300", "Duplicate HTTP route", Module),
    diagnostic!("E2353", "Unknown object property", Type),
    diagnostic!("E2493", "Tuple index out of range", RuntimeSafety),
    diagnostic!("E2540", "Assignment to readonly value", Ownership),
    diagnostic!("E2541", "Recursive interface definition", Type),
    diagnostic!("E2542", "Invalid interface implementation", Type),
    diagnostic!("E2543", "Invalid type alias", Type),
    diagnostic!("E2741", "Missing required object property", Type),
];

pub fn codes() -> &'static [DiagnosticCode] {
    CODES
}

pub fn find(code: &str) -> Option<&'static DiagnosticCode> {
    CODES
        .binary_search_by_key(&code, |diagnostic| diagnostic.code)
        .ok()
        .map(|index| &CODES[index])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_unique_well_formed_and_sorted() {
        for pair in CODES.windows(2) {
            assert!(
                pair[0].code < pair[1].code,
                "codes must be unique and sorted"
            );
        }
        for diagnostic in CODES {
            let bytes = diagnostic.code.as_bytes();
            assert_eq!(
                bytes.len(),
                5,
                "{} must have five characters",
                diagnostic.code
            );
            assert_eq!(bytes[0], b'E', "{} must start with E", diagnostic.code);
            assert!(bytes[1..].iter().all(u8::is_ascii_digit));
            assert!(!diagnostic.title.is_empty());
        }
    }

    #[test]
    fn lookup_finds_registered_codes_only() {
        assert_eq!(
            find("E0308").map(|diagnostic| diagnostic.title),
            Some("Mismatched types")
        );
        assert!(find("E9999").is_none());
        assert!(find("no-unused-vars").is_none());
    }
}
