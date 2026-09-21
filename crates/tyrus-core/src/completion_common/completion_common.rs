//! Static completion data shared by every editor-facing tool (the Language
//! Server and the REPL).
//!
//! A member table that exists only in a single tool drifts apart from the
//! others over time, so completion surfaces consume the tables defined here
//! instead of redefining them. `keywords` is the same single-source pattern for
//! the language lexicon.

/// A member of the built-in `console` namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsoleMember {
    /// Member name as typed after `console.` (for example `log`).
    pub name: &'static str,
    /// Short human description shown next to the completion.
    pub description: &'static str,
}

/// An ambient global output function available without an import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintFunction {
    /// Function name as typed at a call site.
    pub name: &'static str,
    /// Short human description shown next to the completion.
    pub description: &'static str,
}

/// Members of the built-in `console` namespace, in display order.
pub const CONSOLE_MEMBERS: &[ConsoleMember] = &[
    ConsoleMember {
        name: "log",
        description: "write to stdout",
    },
    ConsoleMember {
        name: "error",
        description: "write to stderr",
    },
    ConsoleMember {
        name: "warn",
        description: "write a warning to stderr",
    },
];

/// Ambient output functions, in display order.
pub const PRINT_FUNCTIONS: &[PrintFunction] = &[
    PrintFunction {
        name: "print",
        description: "write a line to stdout",
    },
    PrintFunction {
        name: "printError",
        description: "write an error line to stderr",
    },
    PrintFunction {
        name: "printWarn",
        description: "write a warning line to stderr",
    },
    PrintFunction {
        name: "printRaw",
        description: "write to stdout without a newline",
    },
    PrintFunction {
        name: "printCR",
        description: "update the current stdout line",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_members_are_documented_and_ordered() {
        let names: Vec<&str> = CONSOLE_MEMBERS.iter().map(|member| member.name).collect();
        assert_eq!(names, vec!["log", "error", "warn"]);
        for member in CONSOLE_MEMBERS {
            assert!(
                !member.description.is_empty(),
                "{} lacks a description",
                member.name
            );
        }
    }

    #[test]
    fn print_functions_are_documented_and_ordered() {
        let names: Vec<&str> = PRINT_FUNCTIONS
            .iter()
            .map(|function| function.name)
            .collect();
        assert_eq!(
            names,
            vec!["print", "printError", "printWarn", "printRaw", "printCR"]
        );
        for function in PRINT_FUNCTIONS {
            assert!(
                !function.description.is_empty(),
                "{} lacks a description",
                function.name
            );
        }
    }
}
