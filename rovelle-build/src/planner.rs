use std::collections::{BTreeMap, BTreeSet};

use crate::action::Action;
use crate::error::PlanError;

/// Validates the actions and returns the execution order, or a typed error.
///
/// Determinism: the result never depends on the order of `actions`.
///
/// - On success, every id appears exactly once. Among simultaneously
///   available actions (all dependencies already emitted) the
///   lexicographically smallest id is scheduled first (byte-wise UTF-8
///   order, [`String::cmp`]).
/// - On failure, at most one error is reported, chosen deterministically:
///   duplicate ids first (smallest duplicated id), then unknown
///   dependencies (smallest `(action, dependency)` pair), then cycles.
///   Errors carry no partial plan.
/// - Repeating a reference to the same dependency is allowed and counted
///   once; it never changes the result or the reported error.
///
/// The algorithm is fully iterative, so graphs of any depth are planned
/// without growing the call stack.
///
/// # Examples
///
/// ```
/// use rovelle_build::{plan, Action, PlanError};
///
/// let order = plan(vec![
///     Action::new("release").with_deps(["bundle", "test"]),
///     Action::new("bundle").with_deps(["compile"]),
///     Action::new("test").with_deps(["compile"]),
///     Action::new("compile"),
/// ])
/// .unwrap();
/// assert_eq!(order, ["compile", "bundle", "test", "release"]);
///
/// let cyclic = plan(vec![Action::new("a").with_deps(["a"])]);
/// assert!(matches!(cyclic, Err(PlanError::Cycle { .. })));
/// ```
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
        .map(|record| {
            (
                record.id.clone(),
                record.dependencies.iter().cloned().collect(),
            )
        })
        .collect()
}

/// Orders the graph with Kahn's algorithm over a `BTreeSet` ready set: every
/// step emits the lexicographically smallest action whose dependencies are all
/// already emitted (rule 3).
///
/// Fully iterative — no recursion in any phase (rule 5).
fn topological_order(graph: &BTreeMap<String, BTreeSet<String>>) -> Result<Vec<String>, PlanError> {
    let mut indegree: BTreeMap<&str, usize> = graph.keys().map(|id| (id.as_str(), 0)).collect();
    let mut dependents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, deps) in graph {
        for dep in deps {
            *indegree
                .get_mut(id.as_str())
                .expect("self-consistent graph") += 1;
            dependents
                .entry(dep.as_str())
                .or_default()
                .push(id.as_str());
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
        let emitted: BTreeSet<&str> = order.iter().map(String::as_str).collect();
        // `graph.keys()` is sorted, so `leftover` is sorted too; `blocked`
        // below inherits that order.
        let leftover: Vec<&str> = graph
            .keys()
            .map(String::as_str)
            .filter(|id| !emitted.contains(id))
            .collect();
        let (cycle, blocked) = extract_cycle(graph, &leftover);
        return Err(PlanError::Cycle { cycle, blocked });
    }
    Ok(order)
}

/// Extracts the first back-edge cycle reachable from the smallest leftover id
/// (rule 4).
///
/// Iterative DFS with an explicit stack and WHITE/GRAY/BLACK coloring;
/// neighbors are visited in sorted order, so the reported cycle never depends
/// on input order (rule 5: no recursion anywhere).
///
/// The cycle is the ordered GRAY path from the back-edge target to the current
/// node with the target repeated at the end. `blocked` is the sorted leftover
/// minus the cycle members — disjoint from the cycle by construction.
fn extract_cycle(
    graph: &BTreeMap<String, BTreeSet<String>>,
    leftover: &[&str],
) -> (Vec<String>, Vec<String>) {
    const WHITE: u8 = 0;
    const GRAY: u8 = 1;
    const BLACK: u8 = 2;

    let mut color: BTreeMap<&str, u8> = graph.keys().map(|id| (id.as_str(), WHITE)).collect();
    let mut path: Vec<&str> = Vec::new();
    let mut stack: Vec<(&str, std::vec::IntoIter<&str>)> = Vec::new();

    let sorted_deps = |node: &str| -> std::vec::IntoIter<&str> {
        graph[node]
            .iter()
            .map(String::as_str)
            .collect::<Vec<&str>>()
            .into_iter()
    };

    let start = leftover[0];
    color.insert(start, GRAY);
    path.push(start);
    stack.push((start, sorted_deps(start)));

    while let Some((node, mut neighbors)) = stack.pop() {
        match neighbors.next() {
            Some(neighbor) => {
                stack.push((node, neighbors));
                match color[neighbor] {
                    GRAY => {
                        // Back edge: the GRAY path from the target to the
                        // current node plus the target is the cycle.
                        let position = path
                            .iter()
                            .position(|&id| id == neighbor)
                            .expect("a GRAY node is always on the current path");
                        let cycle_members: BTreeSet<&str> =
                            path[position..].iter().copied().collect();
                        let mut cycle: Vec<String> = path[position..]
                            .iter()
                            .map(|id| (*id).to_string())
                            .collect();
                        cycle.push(neighbor.to_string());
                        let blocked: Vec<String> = leftover
                            .iter()
                            .copied()
                            .filter(|id| !cycle_members.contains(id))
                            .map(|id| id.to_string())
                            .collect();
                        return (cycle, blocked);
                    }
                    WHITE => {
                        color.insert(neighbor, GRAY);
                        path.push(neighbor);
                        stack.push((neighbor, sorted_deps(neighbor)));
                    }
                    _ => {} // BLACK: fully explored, nothing to revisit.
                }
            }
            None => {
                color.insert(node, BLACK);
                path.pop();
            }
        }
    }

    unreachable!("a non-empty leftover always contains a cycle reachable from its smallest id");
}
