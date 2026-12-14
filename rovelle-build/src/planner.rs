use std::collections::{BTreeMap, BTreeSet};

use crate::action::Action;
use crate::error::PlanError;

/// Validates the actions and returns the execution order, or a typed error.
///
/// Deterministic: the result never depends on the order of `actions`.
pub fn plan<I>(actions: I) -> Result<Vec<String>, PlanError>
where
    I: IntoIterator<Item = Action>,
{
    let records: Vec<Action> = actions.into_iter().collect();
    validate_duplicate_ids(&records)?;
    let graph = dependency_graph(&records);
    validate_dependencies(&graph)?;
    topological_order(&graph)
}

/// Rejects records that share an identifier, reporting the smallest
/// duplicated id (byte-wise lexicographic order) so the payload never depends
/// on input order (rule 1).
fn validate_duplicate_ids(records: &[Action]) -> Result<(), PlanError> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for record in records {
        *counts.entry(record.id.as_str()).or_default() += 1;
    }
    for (id, count) in &counts {
        if *count > 1 {
            return Err(PlanError::DuplicateAction {
                id: (*id).to_string(),
            });
        }
    }
    Ok(())
}

/// Rejects references to identifiers outside the action set, reporting the
/// smallest `(action, dependency)` pair (rule 1).
///
/// Runs on the deduplicated dependency map, so repeated references to one
/// missing dependency collapse to a single candidate pair (rule 2).
fn validate_dependencies(graph: &BTreeMap<String, BTreeSet<String>>) -> Result<(), PlanError> {
    let known: BTreeSet<&str> = graph.keys().map(String::as_str).collect();
    let mut unknown: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (action, deps) in graph {
        for dep in deps {
            if !known.contains(dep.as_str()) {
                unknown.insert((action.as_str(), dep.as_str()));
            }
        }
    }
    match unknown.iter().next() {
        Some(&(action, dependency)) => Err(PlanError::UnknownDependency {
            action: action.to_string(),
            dependency: dependency.to_string(),
        }),
        None => Ok(()),
    }
}

/// Builds the deduplicated dependency map: every id maps to the sorted set of
/// its direct dependencies (duplicate references collapse here, rule 2).
fn dependency_graph(records: &[Action]) -> BTreeMap<String, BTreeSet<String>> {
    records
        .iter()
        .map(|record| (record.id.clone(), record.dependencies.iter().cloned().collect()))
        .collect()
}

/// Orders the graph with Kahn's algorithm over a `BTreeSet` ready set: every
/// step emits the lexicographically smallest action whose dependencies are all
/// already emitted (rule 3).
///
/// Fully iterative — no recursion in any phase (rule 5).
fn topological_order(
    graph: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Vec<String>, PlanError> {
    let mut indegree: BTreeMap<&str, usize> =
        graph.keys().map(|id| (id.as_str(), 0)).collect();
    let mut dependents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, deps) in graph {
        for dep in deps {
            *indegree.get_mut(id.as_str()).expect("self-consistent graph") += 1;
            dependents.entry(dep.as_str()).or_default().push(id.as_str());
        }
    }

    let mut ready: BTreeSet<&str> = indegree
        .iter()
        .filter(|&(_, &degree)| degree == 0)
        .map(|(&id, _)| id)
        .collect();

    let mut order = Vec::with_capacity(graph.len());
    while let Some(id) = ready.pop_first() {
        order.push(id.to_string());
        for dependent in dependents.get(id).into_iter().flatten() {
            let degree = indegree.get_mut(dependent).expect("self-consistent graph");
            *degree -= 1;
            if *degree == 0 {
                ready.insert(dependent);
            }
        }
    }

    if order.len() < graph.len() {
        // Leftover nodes are cyclic or downstream of a cycle.
        todo!("cycle extraction in Task 5");
    }
    Ok(order)
}
