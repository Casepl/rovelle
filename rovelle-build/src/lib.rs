//! `rovelle-build` — planning core of the Rovelle build platform (stage 1 of
//! build analysis).
//!
//! Stage 1 scope is **analysis only**: accept a collection of build actions
//! (unique identifiers plus dependency references), validate the resulting
//! graph, and return a deterministic execution order or a typed
//! [`PlanError`]. Execution, digests and cache keys, the versioned machine
//! graph format, `rovelle.toml`, `//path:target` addressing, and language
//! adapters are later stages (`docs/ARCHITECTURE.md` §6, `docs/DECISIONS.md`
//! Q61–Q73).
//!
//! # Example
//!
//! ```
//! use rovelle_build::{plan, Action};
//!
//! let order = plan(vec![
//!     Action::new("release").with_deps(["bundle", "test"]),
//!     Action::new("bundle").with_deps(["compile"]),
//!     Action::new("test").with_deps(["compile"]),
//!     Action::new("compile"),
//! ])
//! .unwrap();
//! assert_eq!(order, ["compile", "bundle", "test", "release"]);
//! ```

mod action;
mod error;
mod planner;

pub use action::Action;
pub use error::PlanError;
pub use planner::plan;
