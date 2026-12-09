use std::collections::HashMap;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

use crate::ast::{ConstraintDef, Endpoint, MaoDocument, PartDef, RailDef, WireOp, WireStatement};

/// A concrete component pin reference (`REF.PIN`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PinRef {
    pub part: String,
    pub pin: String,
}

impl std::fmt::Display for PinRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.part, self.pin)
    }
}

/// A resolved electrical net in the compiled netlist.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedNet {
    pub name: String,
    pub is_rail: bool,
    pub pins: Vec<PinRef>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub attrs: IndexMap<String, String>,
}

/// Structural issue captured during netlist compilation (surfaced by ERC).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileIssue {
    pub code: String,
    pub message: String,
    pub statement_index: Option<usize>,
}

/// Compiled, electrically resolved netlist graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Netlist {
    pub mao_version: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub rails: IndexMap<String, RailDef>,
    pub parts: IndexMap<String, PartDef>,
    pub nets: IndexMap<String, ResolvedNet>,
    pub constraints: Vec<ConstraintDef>,
    #[serde(skip)]
    pub referenced_rails: IndexSet<String>,
    #[serde(skip)]
    pub compile_issues: Vec<CompileIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum NodeKey {
    Pin(PinRef),
    Rail(String),
    NamedNet(String),
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new() -> Self {
        Self { parent: Vec::new() }
    }

    fn make_set(&mut self) -> usize {
        let id = self.parent.len();
        self.parent.push(id);
        id
    }

    fn find(&mut self, x: usize) -> usize {
        if self.parent[x] != x {
            let root = self.find(self.parent[x]);
            self.parent[x] = root;
        }
        self.parent[x]
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

fn expand_bus_range(part: &str, prefix: &str, start: u32, end: u32) -> Vec<PinRef> {
    let indices: Vec<u32> = if start <= end {
        (start..=end).collect()
    } else {
        (end..=start).rev().collect()
    };
    indices
        .into_iter()
        .map(|i| PinRef {
            part: part.to_string(),
            pin: format!("{prefix}{i}"),
        })
        .collect()
}

fn expand_single_endpoint(
    ep: &Endpoint,
    referenced_rails: &mut IndexSet<String>,
) -> Vec<NodeKey> {
    match ep {
        Endpoint::Pin { part, pin } => vec![NodeKey::Pin(PinRef {
            part: part.clone(),
            pin: pin.clone(),
        })],
        Endpoint::PinGroup { part, pins } => pins
            .iter()
            .map(|p| {
                NodeKey::Pin(PinRef {
                    part: part.clone(),
                    pin: p.clone(),
                })
            })
            .collect(),
        Endpoint::BusRange {
            part,
            prefix,
            start,
            end,
        } => expand_bus_range(part, prefix, *start, *end)
            .into_iter()
            .map(NodeKey::Pin)
            .collect(),
        Endpoint::Rail(name) => {
            referenced_rails.insert(name.clone());
            vec![NodeKey::Rail(name.clone())]
        }
    }
}

struct NodeTable {
    uf: UnionFind,
    node_to_id: HashMap<NodeKey, usize>,
    id_to_node: Vec<NodeKey>,
}

impl NodeTable {
    fn new() -> Self {
        Self {
            uf: UnionFind::new(),
            node_to_id: HashMap::new(),
            id_to_node: Vec::new(),
        }
    }

    fn intern(&mut self, key: NodeKey) -> usize {
        if let Some(&id) = self.node_to_id.get(&key) {
            id
        } else {
            let id = self.uf.make_set();
            self.node_to_id.insert(key.clone(), id);
            self.id_to_node.push(key);
            id
        }
    }

    fn union(&mut self, a: usize, b: usize) {
        self.uf.union(a, b);
    }

    fn find(&mut self, x: usize) -> usize {
        self.uf.find(x)
    }
}

/// Compile a parsed `MaoDocument` and its `WireStatement`s into a resolved `Netlist`.
pub fn compile_netlist(doc: &MaoDocument, statements: &[WireStatement]) -> Netlist {
    let mut table = NodeTable::new();
    let mut node_attrs: HashMap<usize, IndexMap<String, String>> = HashMap::new();
    let mut referenced_rails: IndexSet<String> = IndexSet::new();
    let mut compile_issues: Vec<CompileIssue> = Vec::new();

    let mut unnamed_bus_counter: usize = 0;

    for stmt in statements {
        let mut left = &stmt.first;
        for hop in &stmt.hops {
            let right = &hop.target;
            match &hop.op {
                WireOp::Single { name, attrs } => {
                    let mut keys = expand_single_endpoint(left, &mut referenced_rails);
                    keys.extend(expand_single_endpoint(right, &mut referenced_rails));
                    if let Some(net_name) = name {
                        keys.push(NodeKey::NamedNet(net_name.clone()));
                    }
                    if let Some((first_key, rest_keys)) = keys.split_first() {
                        let first_id = table.intern(first_key.clone());
                        for k in rest_keys {
                            let id = table.intern(k.clone());
                            table.union(first_id, id);
                        }
                        if !attrs.is_empty() {
                            let entry = node_attrs.entry(first_id).or_default();
                            for (k, v) in attrs {
                                entry.insert(k.clone(), v.clone());
                            }
                        }
                    }
                }
                WireOp::Bus { name, attrs } => {
                    let left_pins = match left {
                        Endpoint::BusRange {
                            part,
                            prefix,
                            start,
                            end,
                        } => Some(expand_bus_range(part, prefix, *start, *end)),
                        Endpoint::PinGroup { part, pins } => Some(
                            pins.iter()
                                .map(|p| PinRef {
                                    part: part.clone(),
                                    pin: p.clone(),
                                })
                                .collect(),
                        ),
                        _ => None,
                    };
                    let right_pins = match right {
                        Endpoint::BusRange {
                            part,
                            prefix,
                            start,
                            end,
                        } => Some(expand_bus_range(part, prefix, *start, *end)),
                        Endpoint::PinGroup { part, pins } => Some(
                            pins.iter()
                                .map(|p| PinRef {
                                    part: part.clone(),
                                    pin: p.clone(),
                                })
                                .collect(),
                        ),
                        _ => None,
                    };

                    match (left_pins, right_pins) {
                        (Some(lp), Some(rp)) => {
                            if lp.len() != rp.len() {
                                compile_issues.push(CompileIssue {
                                    code: "ERC004".to_string(),
                                    message: format!(
                                        "Bus width mismatch in nets[{}]: left has {} pins, right has {} pins",
                                        stmt.index,
                                        lp.len(),
                                        rp.len()
                                    ),
                                    statement_index: Some(stmt.index),
                                });
                            } else {
                                let bus_base = match name {
                                    Some(n) => n.clone(),
                                    None => {
                                        unnamed_bus_counter += 1;
                                        format!("BUS_{unnamed_bus_counter:02}")
                                    }
                                };
                                for (i, (p_l, p_r)) in lp.into_iter().zip(rp.into_iter()).enumerate()
                                {
                                    let net_name = format!("{bus_base}_{i}");
                                    let id_l = table.intern(NodeKey::Pin(p_l));
                                    let id_r = table.intern(NodeKey::Pin(p_r));
                                    let id_n = table.intern(NodeKey::NamedNet(net_name));
                                    table.union(id_n, id_l);
                                    table.union(id_n, id_r);
                                    let entry = node_attrs.entry(id_n).or_default();
                                    entry.insert("bus".to_string(), bus_base.clone());
                                    for (k, v) in attrs {
                                        entry.insert(k.clone(), v.clone());
                                    }
                                }
                            }
                        }
                        _ => {
                            compile_issues.push(CompileIssue {
                                code: "ERC004".to_string(),
                                message: format!(
                                    "Bus operator `==>` in nets[{}] requires bus range or pin group endpoints on both sides",
                                    stmt.index
                                ),
                                statement_index: Some(stmt.index),
                            });
                        }
                    }
                }
            }
            left = right;
        }
    }

    // Group all nodes by their union-find root, preserving encounter order.
    struct ComponentGroup {
        rails: IndexSet<String>,
        named_nets: IndexSet<String>,
        pins: IndexSet<PinRef>,
        attrs: IndexMap<String, String>,
    }

    let mut groups: IndexMap<usize, ComponentGroup> = IndexMap::new();
    let total_nodes = table.id_to_node.len();
    for id in 0..total_nodes {
        let root = table.find(id);
        let node = &table.id_to_node[id];
        let group = groups.entry(root).or_insert_with(|| ComponentGroup {
            rails: IndexSet::new(),
            named_nets: IndexSet::new(),
            pins: IndexSet::new(),
            attrs: IndexMap::new(),
        });
        match node {
            NodeKey::Pin(p) => {
                group.pins.insert(p.clone());
            }
            NodeKey::Rail(r) => {
                group.rails.insert(r.clone());
            }
            NodeKey::NamedNet(n) => {
                group.named_nets.insert(n.clone());
            }
        }
        if let Some(a) = node_attrs.get(&id) {
            for (k, v) in a {
                group.attrs.insert(k.clone(), v.clone());
            }
        }
    }

    let mut nets: IndexMap<String, ResolvedNet> = IndexMap::new();
    let mut auto_net_counter: usize = 0;

    for (_, group) in groups {
        let is_rail = !group.rails.is_empty();
        let net_name = if let Some(rail_name) = group.rails.first() {
            rail_name.clone()
        } else if let Some(explicit_name) = group.named_nets.first() {
            explicit_name.clone()
        } else {
            auto_net_counter += 1;
            format!("NET_{auto_net_counter:03}")
        };

        let pins: Vec<PinRef> = group.pins.into_iter().collect();
        nets.insert(
            net_name.clone(),
            ResolvedNet {
                name: net_name,
                is_rail,
                pins,
                attrs: group.attrs,
            },
        );
    }

    Netlist {
        mao_version: doc.mao.clone(),
        project: doc.project.clone(),
        description: doc.description.clone(),
        rails: doc.rails.clone(),
        parts: doc.parts.clone(),
        nets,
        constraints: doc.constraints.clone(),
        referenced_rails,
        compile_issues,
    }
}
