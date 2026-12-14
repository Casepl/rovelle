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
