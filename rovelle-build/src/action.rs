/// A single build action: a unique identifier plus the identifiers of actions
/// that must execute before it.
///
/// Dependencies are referenced by [`Action::id`]; a reference to an id that is
/// not among the planned actions makes [`plan`](crate::plan) fail with
/// [`PlanError::UnknownDependency`](crate::PlanError::UnknownDependency).
/// Repeating a reference to the same dependency is allowed and counted once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// Unique identifier of this action. Duplicate identifiers make
    /// [`plan`](crate::plan) fail with
    /// [`PlanError::DuplicateAction`](crate::PlanError::DuplicateAction).
    pub id: String,
    /// Identifiers of actions that must execute before this one. May contain
    /// duplicates; they are deduplicated before planning.
    pub dependencies: Vec<String>,
}

impl Action {
    /// Creates an action without dependencies.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            dependencies: Vec::new(),
        }
    }

    /// Sets the dependencies of this action, consuming and returning it.
    pub fn with_deps(mut self, deps: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.dependencies = deps.into_iter().map(Into::into).collect();
        self
    }
}
