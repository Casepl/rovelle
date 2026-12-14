use std::fmt;

/// Typed planning failure returned by [`plan`](crate::plan).
///
/// The enum is `#[non_exhaustive]` so later stages can add variants without
/// breaking callers: `match` arms need a wildcard.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// Two or more records share this identifier.
    DuplicateAction {
        /// The smallest duplicated identifier (byte-wise lexicographic
        /// order), so the payload never depends on input order.
        id: String,
    },
    /// `action` references `dependency`, which is not among the action ids.
    UnknownDependency {
        /// The action holding the dangling reference.
        action: String,
        /// The referenced identifier missing from the action set.
        dependency: String,
    },
    /// The graph contains a dependency cycle.
    Cycle {
        /// Ordered cycle path whose first and last id are equal
        /// (self-dependency: `["a", "a"]`).
        cycle: Vec<String>,
        /// Lexicographically sorted actions that cannot run because of the
        /// cycle; disjoint from the cycle members. Kept separate from
        /// `cycle` so error data and blocked-action diagnostics stay
        /// distinguishable.
        blocked: Vec<String>,
    },
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::DuplicateAction { id } => {
                write!(f, "duplicate action identifier: `{id}`")
            }
            PlanError::UnknownDependency { action, dependency } => {
                write!(
                    f,
                    "action `{action}` depends on unknown action `{dependency}`"
                )
            }
            PlanError::Cycle { cycle, blocked } => {
                write!(f, "dependency cycle: {}", cycle.join(" -> "))?;
                if blocked.is_empty() {
                    write!(f, "; no additional actions are blocked")
                } else {
                    write!(f, "; blocked actions: {}", blocked.join(", "))
                }
            }
        }
    }
}

impl std::error::Error for PlanError {}
