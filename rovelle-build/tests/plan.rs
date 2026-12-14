//! Acceptance tests for stage 1 of build analysis: deterministic planning of
//! an `ActionGraph` from action records.

use std::collections::BTreeSet;

use rovelle_build::{plan, Action, PlanError};

/// Builds an action record from string slices.
fn action(id: &str, deps: &[&str]) -> Action {
    Action::new(id).with_deps(deps.iter().copied())
}

/// Asserts the planning succeeded with exactly `expected`, every id once.
fn assert_planned_exactly_once(planned: &Result<Vec<String>, PlanError>, expected: &[&str]) {
    let order = planned.as_ref().expect("expected a successful plan");
    assert_eq!(order.as_slice(), expected, "plan diverged from expectation");
    let unique: BTreeSet<&str> = order.iter().map(String::as_str).collect();
    assert_eq!(unique.len(), order.len(), "plan contains duplicate ids");
}

/// The acceptance graph: `compile -> {bundle, test} -> release`.
fn shared_dependency_records() -> Vec<Action> {
    vec![
        action("release", &["bundle", "test"]),
        action("test", &["compile"]),
        action("bundle", &["compile"]),
        action("compile", &[]),
    ]
}

#[test]
fn plans_empty_input_to_empty_plan() {
    let planned = plan(Vec::new());
    assert_planned_exactly_once(&planned, &[]);
}

#[test]
fn plans_single_action() {
    let planned = plan(vec![action("only", &[])]);
    assert_planned_exactly_once(&planned, &["only"]);
}

#[test]
fn plans_shared_dependency_graph_in_lexicographic_order() {
    let planned = plan(shared_dependency_records());
    assert_planned_exactly_once(&planned, &["compile", "bundle", "test", "release"]);
}

#[test]
fn input_order_does_not_affect_plan() {
    let first = plan(shared_dependency_records());
    let second = plan(shared_dependency_records().into_iter().rev());
    let third = plan(vec![
        action("compile", &[]),
        action("release", &["bundle", "test"]),
        action("bundle", &["compile"]),
        action("test", &["compile"]),
    ]);
    assert_planned_exactly_once(&first, &["compile", "bundle", "test", "release"]);
    let first_order = first.unwrap();
    let second_order = second.unwrap();
    let third_order = third.unwrap();
    assert_eq!(first_order, second_order);
    assert_eq!(second_order, third_order);
}

#[test]
fn duplicate_action_id_yields_duplicate_action_error() {
    let planned = plan(vec![
        action("beta", &[]),
        action("alpha", &[]),
        action("alpha", &[]),
        action("zulu", &[]),
    ]);
    let Err(error) = planned else {
        panic!("expected DuplicateAction, got a plan");
    };
    assert!(
        matches!(error, PlanError::DuplicateAction { .. }),
        "expected DuplicateAction, got {error:?}"
    );
    let PlanError::DuplicateAction { id } = &error else {
        unreachable!("matches! above pinned the variant");
    };
    assert_eq!(id, "alpha", "the smallest duplicated id must be reported");
    assert!(
        error.to_string().contains("alpha"),
        "Display must mention the id"
    );
}

#[test]
fn unknown_dependency_yields_unknown_dependency_error() {
    let planned = plan(vec![action("bundle", &["compile", "lint"])]);
    let Err(error) = planned else {
        panic!("expected UnknownDependency, got a plan");
    };
    let PlanError::UnknownDependency { action, dependency } = &error else {
        panic!("expected UnknownDependency, got {error:?}");
    };
    assert_eq!(action, "bundle");
    assert_eq!(dependency, "compile");
    let display = error.to_string();
    assert!(
        display.contains("bundle") && display.contains("compile"),
        "Display must mention both fields: {display}"
    );
}

#[test]
fn error_kinds_are_distinct() {
    // The graph carries both a duplicate id ("alpha") and an unknown
    // dependency ("gamma" -> "phantom"): duplicate-id validation runs first.
    let planned = plan(vec![
        action("alpha", &[]),
        action("alpha", &[]),
        action("gamma", &["phantom"]),
    ]);
    let Err(PlanError::DuplicateAction { id }) = planned else {
        panic!("expected DuplicateAction to win, got {planned:?}");
    };
    assert_eq!(id, "alpha");
}

#[test]
fn validation_errors_are_deterministic_across_input_order() {
    let build_records = || vec![action("beta", &["phantom"]), action("alpha", &["missing"])];
    let first = plan(build_records());
    let second = plan(build_records().into_iter().rev());
    let first_error = first.unwrap_err();
    let second_error = second.unwrap_err();
    assert_eq!(first_error, second_error);
    let PlanError::UnknownDependency { action, dependency } = first_error else {
        panic!("expected UnknownDependency, got {first_error:?}");
    };
    // The smallest (action, dependency) pair wins regardless of input order.
    assert_eq!(action, "alpha");
    assert_eq!(dependency, "missing");
}

#[test]
fn duplicate_dependency_reference_is_counted_once() {
    let planned = plan(vec![action("b", &["a", "a"]), action("a", &[])]);
    assert_planned_exactly_once(&planned, &["a", "b"]);

    // A repeated reference to one *missing* dependency collapses to a single
    // candidate pair before the unknown-dependency check (rule 2 before rule
    // 1's dependency scan), so the reported pair is unambiguous.
    let planned = plan(vec![action("b", &["phantom", "phantom"])]);
    let Err(PlanError::UnknownDependency { action, dependency }) = planned else {
        panic!("expected UnknownDependency, got {planned:?}");
    };
    assert_eq!(action, "b");
    assert_eq!(dependency, "phantom");
}

#[test]
fn cycle_yields_cycle_error_without_partial_plan() {
    let planned = plan(vec![
        action("a", &["b"]),
        action("b", &["c"]),
        action("c", &["a"]),
        action("e", &["a"]),
    ]);
    let Err(PlanError::Cycle { cycle, blocked }) = planned else {
        panic!("expected Cycle, got {planned:?}");
    };
    assert_eq!(
        cycle,
        ["a", "b", "c", "a"],
        "cycle path starts and ends at a"
    );
    assert_eq!(blocked, ["e"], "only the downstream action is blocked");
    for member in &cycle {
        assert!(
            !blocked.contains(member),
            "cycle and blocked must be disjoint"
        );
    }
}

#[test]
fn self_dependency_yields_single_node_cycle() {
    let planned = plan(vec![action("a", &["a"])]);
    let Err(PlanError::Cycle { cycle, blocked }) = planned else {
        panic!("expected Cycle, got {planned:?}");
    };
    assert_eq!(cycle, ["a", "a"], "self-dependency is a one-node cycle");
    assert!(blocked.is_empty(), "nothing else exists to block");
}

#[test]
fn cycle_selection_is_deterministic_across_input_order() {
    let build_records = || {
        vec![
            action("a", &["b"]),
            action("b", &["a"]),
            action("c", &["d"]),
            action("d", &["c"]),
            action("e", &["c"]),
        ]
    };
    let first = plan(build_records());
    let second = plan(build_records().into_iter().rev());
    let Err(PlanError::Cycle { cycle, blocked }) = first else {
        panic!("expected Cycle, got {first:?}");
    };
    assert_eq!(
        cycle,
        ["a", "b", "a"],
        "the cycle at the smallest id is reported"
    );
    assert_eq!(blocked, ["c", "d", "e"]);
    let Err(PlanError::Cycle {
        cycle: reversed_cycle,
        blocked: reversed_blocked,
    }) = second
    else {
        panic!("expected Cycle, got {second:?}");
    };
    assert_eq!(cycle, reversed_cycle);
    assert_eq!(blocked, reversed_blocked);
}

#[test]
fn plans_disconnected_graph_with_all_components() {
    // Independent components: the isolated `{b}`, the pair `{a, c}` where
    // `c` depends on `a`, and the chain `{d -> e}` where `e` depends on `d`.
    let planned = plan(vec![
        action("b", &[]),
        action("c", &["a"]),
        action("a", &[]),
        action("e", &["d"]),
        action("d", &[]),
    ]);
    assert_planned_exactly_once(&planned, &["a", "b", "c", "d", "e"]);
}

#[test]
fn plans_linear_chain_of_10000_actions() {
    // A recursive implementation would stack-overflow on this depth, so the
    // test also pins the fully iterative algorithm (rule 5).
    const CHAIN_LENGTH: usize = 10_000;
    let records: Vec<Action> = (0..CHAIN_LENGTH)
        .map(|index| {
            let id = format!("n{index:05}");
            if index == 0 {
                action(&id, &[])
            } else {
                let previous = format!("n{:05}", index - 1);
                action(&id, &[previous.as_str()])
            }
        })
        .collect();

    let planned = plan(records);
    let order = planned.as_ref().expect("expected a successful plan");
    assert_eq!(order.len(), CHAIN_LENGTH);
    for (index, id) in order.iter().enumerate() {
        assert_eq!(id, &format!("n{index:05}"), "element-wise order must hold");
    }
    assert_eq!(order.first().map(String::as_str), Some("n00000"));
    assert_eq!(order.last().map(String::as_str), Some("n09999"));
}
