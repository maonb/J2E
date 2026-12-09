use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use indexmap::IndexMap;
use j2e_core::ast::{MaoDocument, PartDef, RailDef};
use j2e_core::erc::ErcReport;
use j2e_core::netlist::{Netlist, PinRef};
use j2e_sch_layout::scene::{PartPlacementOverride, Point, SchematicScene};
use rune::TextEdit;

pub const GRID_STEP: f64 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Nets,
    Parts,
    Edit,
    Erc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetFilter {
    All,
    Rail,
    HighSpeed,
    Signal,
}

/// KiCad-style schematic editing tool modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasTool {
    /// Select parts/wires, click-drag empty canvas to pan (`Esc`).
    Select,
    /// Drag any component on grid with live orthogonal wire re-routing (`M`).
    Move,
    /// Click pin -> orthogonal preview -> click second pin to draw wire (`W`).
    Wire,
    /// Click any pin or wire to attach/rename a Net Label (`L`).
    Label,
    /// Click any pin to attach a Power/GND rail symbol (`P`).
    Power,
    /// Click anywhere on canvas to drop a new component (`A`).
    Place,
}

#[derive(Debug, Clone)]
pub struct UndoSnapshot {
    pub doc: MaoDocument,
    pub overrides: HashMap<String, PartPlacementOverride>,
}

pub struct StudioState {
    pub file_path: PathBuf,
    pub sibling_files: Vec<PathBuf>,
    pub last_mtime: Option<SystemTime>,
    pub last_poll_t: f64,
    pub reload_count: usize,
    pub load_error: Option<String>,
    pub status_msg: String,

    // Editable circuit model + Undo/Redo
    pub doc: Option<MaoDocument>,
    pub overrides: HashMap<String, PartPlacementOverride>,
    pub undo_stack: Vec<UndoSnapshot>,
    pub redo_stack: Vec<UndoSnapshot>,
    pub dirty: bool,

    // Compiled readouts
    pub netlist: Option<Netlist>,
    pub erc: Option<ErcReport>,
    pub scene: Option<SchematicScene>,

    // Viewport & interactive cursor/drag state
    pub viewport_size: [f32; 2],
    pub pan: [f32; 2],
    pub pan_start: [f32; 2],
    pub zoom: f32,
    pub show_grid: bool,
    pub dark_mode: bool,
    pub tool: CanvasTool,
    pub cursor_screen: [f32; 2],
    pub hovered_pin: Option<(PinRef, Point)>,
    pub hovered_part: Option<String>,
    pub hovered_net: Option<String>,
    pub wire_start_pin: Option<(PinRef, Point)>,
    pub dragging_part: Option<String>,
    pub drag_part_origin: (f64, f64),
    pub input_focused: bool,

    // Selection & Sidebar
    pub selected_net: Option<String>,
    pub selected_part: Option<String>,
    pub active_tab: SidebarTab,
    pub net_filter: NetFilter,
    pub search_query: TextEdit,
    pub sidebar_page: usize,

    // Active KiCad tool quick-bar parameters
    pub active_label_edit: TextEdit,
    pub active_power_rail: String,

    // Selected-part editor form fields
    pub edit_part_val: TextEdit,
    pub edit_part_pkg: TextEdit,
    pub edit_part_role: TextEdit,
    pub edit_part_lib: TextEdit,

    // Add-part & Add-wire & Add-rail builder form fields
    pub new_part_type: &'static str,
    pub new_part_ref: TextEdit,
    pub new_part_val: TextEdit,
    pub new_part_pkg: TextEdit,
    pub new_wire_expr: TextEdit,
    pub new_rail_name: TextEdit,
    pub new_rail_volt: TextEdit,
}

pub fn snap_to_grid(v: f64) -> f64 {
    (v / GRID_STEP).round() * GRID_STEP
}

pub fn layout_sidecar_path(mao_path: &Path) -> PathBuf {
    let stem = mao_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("circuit");
    mao_path.with_file_name(format!("{stem}.j2e-layout.json"))
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// Token-boundary check for a pin reference like `R1.1` so `R1.1` never matches `R1.10`.
pub fn stmt_contains_pin(stmt: &str, pin_str: &str) -> bool {
    if pin_str.is_empty() {
        return false;
    }
    let bytes = stmt.as_bytes();
    let mut offset = 0;
    while let Some(pos) = stmt[offset..].find(pin_str) {
        let start = offset + pos;
        let end = start + pin_str.len();
        let before_ok = start == 0 || (!is_ident_char(bytes[start - 1]) && bytes[start - 1] != b'.');
        let after_ok = end == bytes.len() || (!is_ident_char(bytes[end]) && bytes[end] != b'.');
        if before_ok && after_ok {
            return true;
        }
        offset = start + 1;
    }
    false
}

/// Token-boundary check for a component refdes prefix like `U1.` so `U1.` never matches `XU1.`.
pub fn stmt_contains_part(stmt: &str, refdes: &str) -> bool {
    if refdes.is_empty() {
        return false;
    }
    let needle = format!("{refdes}.");
    let bytes = stmt.as_bytes();
    let mut offset = 0;
    while let Some(pos) = stmt[offset..].find(&needle) {
        let start = offset + pos;
        let before_ok = start == 0 || !is_ident_char(bytes[start - 1]);
        if before_ok {
            return true;
        }
        offset = start + 1;
    }
    false
}

/// Exact net-name check inside `--[NET_NAME]-->` or `--[NET_NAME, ...]-->` so `VCC` never matches `VCC_3V3`.
pub fn stmt_has_net_label(stmt: &str, net_name: &str) -> bool {
    let mut rest = stmt;
    while let Some(start) = rest.find("--[") {
        let after = &rest[start + 3..];
        if let Some(end) = after.find("]-->") {
            let meta = &after[..end];
            let primary = meta.split(',').next().map(str::trim).unwrap_or("");
            if primary == net_name {
                return true;
            }
            rest = &after[end + 4..];
        } else {
            break;
        }
    }
    false
}

fn dist_to_segment_sq(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = bx - ax;
    let dy = by - ay;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return (px - ax).powi(2) + (py - ay).powi(2);
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = ax + t * dx;
    let proj_y = ay + t * dy;
    (px - proj_x).powi(2) + (py - proj_y).powi(2)
}

impl StudioState {
    pub fn load(path: PathBuf) -> Self {
        let siblings = discover_sibling_mao_files(&path);
        let mut s = Self {
            file_path: path,
            sibling_files: siblings,
            last_mtime: None,
            last_poll_t: 0.0,
            reload_count: 0,
            load_error: None,
            status_msg: "Ready · Keys: [W] Wire · [M] Move · [R] Rotate · [L] Label · [P] Power · [A] Place · [Del] Delete".to_string(),
            doc: None,
            overrides: HashMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            dirty: false,
            netlist: None,
            erc: None,
            scene: None,
            viewport_size: [980.0, 740.0],
            pan: [24.0, 20.0],
            pan_start: [24.0, 20.0],
            zoom: 1.0,
            show_grid: true,
            dark_mode: true,
            tool: CanvasTool::Select,
            cursor_screen: [0.0, 0.0],
            hovered_pin: None,
            hovered_part: None,
            hovered_net: None,
            wire_start_pin: None,
            dragging_part: None,
            drag_part_origin: (0.0, 0.0),
            input_focused: false,
            selected_net: None,
            selected_part: None,
            active_tab: SidebarTab::Nets,
            net_filter: NetFilter::All,
            search_query: TextEdit::new(""),
            sidebar_page: 0,
            active_label_edit: TextEdit::new("SIG_1"),
            active_power_rail: "GND".to_string(),
            edit_part_val: TextEdit::new(""),
            edit_part_pkg: TextEdit::new(""),
            edit_part_role: TextEdit::new(""),
            edit_part_lib: TextEdit::new(""),
            new_part_type: "res",
            new_part_ref: TextEdit::new("R10"),
            new_part_val: TextEdit::new("10k"),
            new_part_pkg: TextEdit::new("0402"),
            new_wire_expr: TextEdit::new("R10.1 --[NEW_SIG]--> rail(GND)"),
            new_rail_name: TextEdit::new("VCC_1V8"),
            new_rail_volt: TextEdit::new("1.8V"),
        };
        s.reload_from_disk();
        s.fit_to_viewport();
        s.suggest_next_refdes();
        s
    }

    pub fn set_tool(&mut self, tool: CanvasTool) {
        self.tool = tool;
        self.wire_start_pin = None;
        self.dragging_part = None;
        self.status_msg = match tool {
            CanvasTool::Select => "Select [Esc] · Drag part to move, drag empty canvas to pan, scroll to zoom".to_string(),
            CanvasTool::Move => "Move [M] · Drag any component on grid (wires re-route live!)".to_string(),
            CanvasTool::Wire => "Wire [W] · Click start pin, then destination pin (Right-click / Esc cancels)".to_string(),
            CanvasTool::Label => format!("Label [L] · Click any Pin or Wire to label '{}'", self.active_label_edit.text.trim()),
            CanvasTool::Power => format!("Power [P] · Click any Pin to attach rail({})", self.active_power_rail),
            CanvasTool::Place => format!("Place [A] · Click canvas to drop {} ({}) · Right-click cancels", self.new_part_ref.text.trim(), self.new_part_type),
        };
    }

    pub fn load_sidecar_overrides(&mut self) {
        let sidecar = layout_sidecar_path(&self.file_path);
        if let Ok(raw) = std::fs::read_to_string(&sidecar) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, PartPlacementOverride>>(&raw) {
                self.overrides = map;
            }
        }
    }

    pub fn switch_file(&mut self, path: PathBuf) {
        self.file_path = path;
        self.selected_net = None;
        self.selected_part = None;
        self.hovered_part = None;
        self.hovered_net = None;
        self.hovered_pin = None;
        self.wire_start_pin = None;
        self.sidebar_page = 0;
        self.search_query = TextEdit::new("");
        self.reload_count = 0;
        self.dirty = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.overrides.clear();
        self.load_sidecar_overrides();
        self.reload_from_disk();
        self.fit_to_viewport();
        self.suggest_next_refdes();
        self.status_msg = format!("Opened {}", self.file_path.display());
    }

    pub fn reload_from_disk(&mut self) {
        if self.overrides.is_empty() && self.reload_count == 0 {
            self.load_sidecar_overrides();
        }
        self.last_mtime = std::fs::metadata(&self.file_path)
            .and_then(|m| m.modified())
            .ok();
        match j2e_core::parse_mao_file(&self.file_path) {
            Ok((doc, statements)) => {
                let netlist = j2e_core::netlist::compile_netlist(&doc, &statements);
                let report = j2e_core::erc::run_erc(&netlist);
                let scene = j2e_sch_layout::layout_schematic_with_overrides(&netlist, &self.overrides);
                self.doc = Some(doc);
                self.netlist = Some(netlist);
                self.erc = Some(report);
                self.scene = Some(scene);
                self.load_error = None;
                self.dirty = false;
                self.reload_count += 1;
            }
            Err(err) => {
                self.load_error = Some(err.to_string());
            }
        }
    }

    pub fn recompile_from_doc(&mut self) {
        let Some(doc) = &self.doc else {
            return;
        };
        let mut statements = Vec::with_capacity(doc.nets.len());
        for (idx, raw) in doc.nets.iter().enumerate() {
            match j2e_core::wiring::parse_wire_statement(idx, raw) {
                Ok(stmt) => statements.push(stmt),
                Err(err) => {
                    self.load_error = Some(err.to_string());
                    return;
                }
            }
        }
        let netlist = j2e_core::netlist::compile_netlist(doc, &statements);
        let report = j2e_core::erc::run_erc(&netlist);
        let scene = j2e_sch_layout::layout_schematic_with_overrides(&netlist, &self.overrides);
        self.netlist = Some(netlist);
        self.erc = Some(report);
        self.scene = Some(scene);
        self.load_error = None;
    }

    pub fn relayout_only(&mut self) {
        if let Some(nl) = &self.netlist {
            self.scene = Some(j2e_sch_layout::layout_schematic_with_overrides(nl, &self.overrides));
        }
    }

    pub fn push_undo(&mut self) {
        if let Some(doc) = &self.doc {
            self.undo_stack.push(UndoSnapshot {
                doc: doc.clone(),
                overrides: self.overrides.clone(),
            });
            if self.undo_stack.len() > 60 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            if let Some(curr_doc) = self.doc.take() {
                self.redo_stack.push(UndoSnapshot {
                    doc: curr_doc,
                    overrides: self.overrides.clone(),
                });
            }
            self.doc = Some(prev.doc);
            self.overrides = prev.overrides;
            self.dirty = true;
            self.recompile_from_doc();
            self.sync_selected_part_form();
            self.status_msg = format!("Undo ({} left)", self.undo_stack.len());
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            if let Some(curr_doc) = self.doc.take() {
                self.undo_stack.push(UndoSnapshot {
                    doc: curr_doc,
                    overrides: self.overrides.clone(),
                });
            }
            self.doc = Some(next.doc);
            self.overrides = next.overrides;
            self.dirty = true;
            self.recompile_from_doc();
            self.sync_selected_part_form();
            self.status_msg = format!("Redo ({} left)", self.redo_stack.len());
        }
    }

    pub fn save_to_disk(&mut self) {
        // Ensure every sheet & component has a stable UID before saving (Zero-XY invariant: never write XY!).
        if let Some(doc) = &mut self.doc {
            if doc.sheet_uid.is_none() {
                doc.sheet_uid = Some(j2e_core::generate_uid(&format!("sheet:{}", doc.project)));
            }
            let proj = doc.project.clone();
            for (refdes, part) in doc.parts.iter_mut() {
                if part.uid.is_none() {
                    part.uid = Some(j2e_core::generate_uid(&format!("part:{proj}:{refdes}")));
                }
            }
        }
        let Some(doc) = &self.doc else {
            return;
        };
        match j2e_kicad::serialize_mao(doc) {
            Ok(yaml) => match std::fs::write(&self.file_path, yaml) {
                Ok(_) => {
                    self.last_mtime = std::fs::metadata(&self.file_path)
                        .and_then(|m| m.modified())
                        .ok();
                    // Persist interactive visual layout overrides in a separate sidecar JSON
                    // so `.mao` stays strictly Zero-XY while preserving user arrangement.
                    let sidecar = layout_sidecar_path(&self.file_path);
                    let layout_note = if !self.overrides.is_empty() {
                        if let Ok(json) = serde_json::to_string_pretty(&self.overrides) {
                            let _ = std::fs::write(&sidecar, json);
                        }
                        " (+ layout sidecar)"
                    } else {
                        if sidecar.exists() {
                            let _ = std::fs::remove_file(&sidecar);
                        }
                        ""
                    };
                    self.dirty = false;
                    self.status_msg = format!("Saved -> {}{layout_note}", self.file_path.display());
                }
                Err(e) => self.status_msg = format!("Save error: {e}"),
            },
            Err(e) => self.status_msg = format!("Serialize error: {e}"),
        }
    }

    pub fn select_part(&mut self, refdes: Option<String>) {
        self.selected_net = None;
        self.selected_part = refdes;
        self.sync_selected_part_form();
    }

    pub fn sync_selected_part_form(&mut self) {
        if let Some(refdes) = &self.selected_part {
            if let Some(part) = self.doc.as_ref().and_then(|d| d.parts.get(refdes)) {
                self.edit_part_val = TextEdit::new(part.val.as_deref().unwrap_or(""));
                self.edit_part_pkg = TextEdit::new(part.pkg.as_deref().unwrap_or(""));
                self.edit_part_role = TextEdit::new(part.role.as_deref().unwrap_or(""));
                self.edit_part_lib = TextEdit::new(part.lib.as_deref().unwrap_or(""));
            }
        }
    }

    /// Rotate currently selected component 90° CW and live re-route all connected wires (`R`).
    pub fn rotate_selected_part(&mut self) {
        let Some(refdes) = self.selected_part.clone() else {
            self.status_msg = "Select a component first to rotate [R]".to_string();
            return;
        };
        self.push_undo();
        let entry = self.overrides.entry(refdes.clone()).or_default();
        entry.rotation_steps = (entry.rotation_steps + 1) % 4;
        let deg = entry.rotation_steps as u16 * 90;
        self.dirty = true;
        self.relayout_only();
        self.status_msg = format!("Rotated {refdes} to {deg}°");
    }

    /// Connect two pins interactively in Wire Mode (`W`).
    pub fn connect_pins_wire(&mut self, from: PinRef, to: PinRef) {
        if from == to {
            self.status_msg = "Cannot wire a pin to itself".to_string();
            return;
        }
        let expr = format!("{from} --> {to}");
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            doc.nets.push(expr.clone());
        }
        self.dirty = true;
        self.recompile_from_doc();
        self.status_msg = format!("Wired {from} --> {to}");
    }

    /// Attach or rename a Net Label on a pin (`L` mode).
    pub fn attach_label_to_pin(&mut self, pin: PinRef) {
        let label = self.active_label_edit.text.trim().to_string();
        if label.is_empty() {
            self.status_msg = "Enter a Net Label name first".to_string();
            return;
        }
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            let pin_str = pin.to_string();
            // If an existing wire statement already references this pin with `-->`, upgrade it to `--[LABEL]-->`.
            let mut updated = false;
            for stmt in &mut doc.nets {
                if stmt_contains_pin(stmt, &pin_str) && stmt.contains("-->") && !stmt.contains("rail(") {
                    if let Some(start) = stmt.find("--[") {
                        if let Some(end) = stmt[start..].find("]-->") {
                            let old_meta = &stmt[start + 3..start + end];
                            let new_meta = if let Some((_, rest)) = old_meta.split_once(',') {
                                format!("{label},{rest}")
                            } else {
                                label.clone()
                            };
                            stmt.replace_range(start + 3..start + end, &new_meta);
                            updated = true;
                            break;
                        }
                    } else if let Some(pos) = stmt.find("-->") {
                        stmt.replace_range(pos..pos + 3, &format!("--[{label}]-->"));
                        updated = true;
                        break;
                    }
                }
            }
            if !updated {
                // Attach pin directly to the named net (so clicking a second pin with the same label merges them!).
                doc.nets.push(format!("{pin_str} --[{label}]--> {pin_str}"));
            }
        }
        self.dirty = true;
        self.selected_net = Some(label.clone());
        self.recompile_from_doc();
        self.status_msg = format!("Labeled {pin} as [{label}]");
    }

    /// Rename an entire existing signal net clicked on canvas in Label Mode (`L`).
    pub fn rename_net_label(&mut self, old_net: &str) {
        let new_label = self.active_label_edit.text.trim().to_string();
        if new_label.is_empty() || new_label == old_net {
            return;
        }
        let target_pins: Vec<PinRef> = self
            .netlist
            .as_ref()
            .and_then(|nl| nl.nets.get(old_net))
            .map(|n| n.pins.clone())
            .unwrap_or_default();
        if target_pins.is_empty() {
            return;
        }
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            let mut renamed = false;
            for stmt in &mut doc.nets {
                if stmt_has_net_label(stmt, old_net) {
                    if let Some(start) = stmt.find("--[") {
                        if let Some(end) = stmt[start..].find("]-->") {
                            let old_meta = &stmt[start + 3..start + end];
                            let new_meta = if let Some((_, rest)) = old_meta.split_once(',') {
                                format!("{new_label},{rest}")
                            } else {
                                new_label.clone()
                            };
                            stmt.replace_range(start + 3..start + end, &new_meta);
                            renamed = true;
                        }
                    }
                }
            }
            if !renamed {
                // Unnamed net (`NET_001`): upgrade its statement connecting `target_pins[0]`
                let p0 = target_pins[0].to_string();
                for stmt in &mut doc.nets {
                    if stmt_contains_pin(stmt, &p0) && stmt.contains("-->") && !stmt.contains("--[") && !stmt.contains("rail(") {
                        *stmt = stmt.replacen("-->", &format!("--[{new_label}]-->"), 1);
                        break;
                    }
                }
            }
        }
        self.dirty = true;
        self.selected_net = Some(new_label.clone());
        self.recompile_from_doc();
        self.status_msg = format!("Renamed net '{old_net}' -> '{new_label}'");
    }

    /// Attach a Power / GND rail symbol directly to a pin (`P` mode).
    pub fn attach_power_to_pin(&mut self, pin: PinRef) {
        let rail = self.active_power_rail.trim().to_string();
        if rail.is_empty() {
            return;
        }
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            let is_ref = matches!(rail.to_uppercase().as_str(), "GND" | "AGND" | "DGND" | "VSS");
            doc.rails.entry(rail.clone()).or_insert_with(|| RailDef {
                voltage: None,
                tolerance: None,
                max_current: None,
                reference: is_ref,
            });
            doc.nets.push(format!("{pin} --> rail({rail})"));
        }
        self.dirty = true;
        self.recompile_from_doc();
        self.status_msg = format!("Connected {pin} --> rail({rail})");
    }

    /// Place a new component directly at a clicked canvas world coordinate (`A` mode).
    pub fn place_part_at_world(&mut self, wx: f64, wy: f64) {
        let target_x = snap_to_grid(wx);
        let target_y = snap_to_grid(wy);
        let refdes = self.new_part_ref.text.trim().to_string();
        if refdes.is_empty() {
            return;
        }
        self.add_new_part();
        // Compute offset from auto-placed position to clicked target position!
        if let Some(sym) = self
            .scene
            .as_ref()
            .and_then(|sc| sc.symbols.iter().find(|s| s.refdes == refdes))
        {
            let c = sym.bounds.center();
            let dx = snap_to_grid(target_x - c.x);
            let dy = snap_to_grid(target_y - c.y);
            self.overrides.insert(
                refdes.clone(),
                PartPlacementOverride {
                    dx,
                    dy,
                    rotation_steps: 0,
                },
            );
            self.relayout_only();
            self.status_msg = format!("Placed {refdes} at ({target_x:.0}, {target_y:.0})");
        }
    }

    /// Delete currently selected Part or selected Net (`Del`).
    pub fn delete_selected(&mut self) {
        if self.selected_part.is_some() {
            self.delete_selected_part();
        } else if let Some(net_name) = self.selected_net.clone() {
            self.push_undo();
            if let Some(doc) = &mut self.doc {
                let needle_rail = format!("rail({net_name})");
                let before = doc.nets.len();
                doc.nets.retain(|n| !stmt_has_net_label(n, &net_name) && !n.contains(&needle_rail));
                if doc.nets.len() == before {
                    // Unnamed net: remove statements involving its pins
                    if let Some(pins) = self
                        .netlist
                        .as_ref()
                        .and_then(|nl| nl.nets.get(&net_name))
                        .map(|n| n.pins.clone())
                    {
                        if let Some(p0) = pins.first() {
                            let s0 = p0.to_string();
                            doc.nets.retain(|n| !(stmt_contains_pin(n, &s0) && !n.contains("--[") && !n.contains("rail(")));
                        }
                    }
                }
            }
            self.selected_net = None;
            self.dirty = true;
            self.recompile_from_doc();
            self.status_msg = format!("Deleted wires for net '{net_name}'");
        }
    }

    pub fn apply_selected_part_edits(&mut self) {
        let Some(refdes) = self.selected_part.clone() else {
            return;
        };
        let val = self.edit_part_val.text.trim().to_string();
        let pkg = self.edit_part_pkg.text.trim().to_string();
        let role = self.edit_part_role.text.trim().to_string();
        let lib = self.edit_part_lib.text.trim().to_string();

        self.push_undo();
        if let Some(doc) = &mut self.doc {
            if let Some(part) = doc.parts.get_mut(&refdes) {
                part.val = if val.is_empty() { None } else { Some(val) };
                part.pkg = if pkg.is_empty() { None } else { Some(pkg) };
                part.role = if role.is_empty() { None } else { Some(role) };
                part.lib = if lib.is_empty() { None } else { Some(lib) };
            }
        }
        self.dirty = true;
        self.recompile_from_doc();
        self.status_msg = format!("Updated part {refdes}");
    }

    pub fn delete_selected_part(&mut self) {
        let Some(refdes) = self.selected_part.clone() else {
            return;
        };
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            doc.parts.shift_remove(&refdes);
            doc.nets.retain(|n| !stmt_contains_part(n, &refdes));
        }
        self.overrides.remove(&refdes);
        self.selected_part = None;
        self.dirty = true;
        self.recompile_from_doc();
        self.suggest_next_refdes();
        self.status_msg = format!("Deleted part {refdes}");
    }

    pub fn suggest_next_refdes(&mut self) {
        let prefix = match self.new_part_type {
            "res" => "R",
            "cap" => "C",
            "ind" => "L",
            "diode" | "led" => "D",
            "ic" => "U",
            "conn" => "J",
            _ => "X",
        };
        let mut idx = 1usize;
        if let Some(doc) = &self.doc {
            while doc.parts.contains_key(&format!("{prefix}{idx}")) {
                idx += 1;
            }
        }
        let suggested = format!("{prefix}{idx}");
        self.new_part_ref = TextEdit::new(&suggested);
        let default_val = match self.new_part_type {
            "res" => "10k",
            "cap" => "100nF",
            "ind" => "4.7uH",
            "diode" => "1N4148",
            "led" => "Green",
            "ic" => "IC_NEW",
            "conn" => "HDR_4P",
            _ => "",
        };
        self.new_part_val = TextEdit::new(default_val);
        let first_rail = self
            .doc
            .as_ref()
            .and_then(|d| d.rails.keys().next().cloned())
            .unwrap_or_else(|| "GND".to_string());
        self.new_wire_expr = TextEdit::new(&format!("{suggested}.1 --> rail({first_rail})"));
    }

    pub fn add_new_part(&mut self) {
        let refdes = self.new_part_ref.text.trim().to_string();
        if refdes.is_empty() {
            self.status_msg = "Refdes cannot be empty".to_string();
            return;
        }
        if self.doc.as_ref().is_some_and(|d| d.parts.contains_key(&refdes)) {
            self.status_msg = format!("Part '{refdes}' already exists");
            return;
        }
        let val = self.new_part_val.text.trim().to_string();
        let pkg = self.new_part_pkg.text.trim().to_string();
        let pins = match self.new_part_type {
            "diode" | "led" => vec!["A".to_string(), "K".to_string()],
            "ic" => vec!["VCC".to_string(), "GND".to_string(), "IN".to_string(), "OUT".to_string()],
            "conn" => vec!["1".to_string(), "2".to_string(), "3".to_string(), "4".to_string()],
            _ => vec!["1".to_string(), "2".to_string()],
        };

        self.push_undo();
        if let Some(doc) = &mut self.doc {
            let uid = j2e_core::generate_uid(&format!("part:{}:{refdes}:{}", doc.project, doc.parts.len()));
            doc.parts.insert(
                refdes.clone(),
                PartDef {
                    uid: Some(uid),
                    part_type: Some(self.new_part_type.to_string()),
                    lib: None,
                    val: if val.is_empty() { None } else { Some(val) },
                    pkg: if pkg.is_empty() { None } else { Some(pkg) },
                    role: None,
                    pins,
                    attrs: IndexMap::new(),
                },
            );
        }
        self.dirty = true;
        self.recompile_from_doc();
        self.select_part(Some(refdes.clone()));
        self.suggest_next_refdes();
        self.status_msg = format!("Added part {refdes}");
    }

    pub fn add_new_wire(&mut self) {
        let expr = self.new_wire_expr.text.trim().to_string();
        if expr.is_empty() {
            return;
        }
        if let Err(err) = j2e_core::wiring::parse_wire_statement(0, &expr) {
            self.status_msg = format!("Wire syntax error: {err}");
            return;
        }
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            doc.nets.push(expr.clone());
        }
        self.dirty = true;
        self.recompile_from_doc();
        self.status_msg = format!("Added wire: {expr}");
    }

    pub fn delete_wire_at(&mut self, index: usize) {
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            if index < doc.nets.len() {
                let removed = doc.nets.remove(index);
                self.status_msg = format!("Removed wire: {removed}");
            }
        }
        self.dirty = true;
        self.recompile_from_doc();
    }

    pub fn add_new_rail(&mut self) {
        let name = self.new_rail_name.text.trim().to_string();
        if name.is_empty() {
            return;
        }
        let volt = self.new_rail_volt.text.trim().to_string();
        let is_ref = matches!(name.to_uppercase().as_str(), "GND" | "AGND" | "DGND" | "VSS");
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            doc.rails.insert(
                name.clone(),
                RailDef {
                    voltage: if volt.is_empty() { None } else { Some(volt) },
                    tolerance: None,
                    max_current: None,
                    reference: is_ref,
                },
            );
        }
        self.active_power_rail = name.clone();
        self.dirty = true;
        self.recompile_from_doc();
        self.status_msg = format!("Added rail {name}");
    }

    pub fn fit_to_viewport(&mut self) {
        let Some(scene) = &self.scene else {
            self.zoom = 1.0;
            self.pan = [24.0, 20.0];
            return;
        };
        let vp_w = self.viewport_size[0].max(320.0);
        let vp_h = self.viewport_size[1].max(240.0);
        let sw = (scene.width as f32).max(200.0);
        let sh = (scene.height as f32).max(200.0);
        let zx = (vp_w - 48.0) / sw;
        let zy = (vp_h - 48.0) / sh;
        let z = zx.min(zy).clamp(0.08, 1.35);
        self.zoom = z;
        self.pan = [
            ((vp_w - sw * z) * 0.5).max(16.0),
            ((vp_h - sh * z) * 0.5).max(16.0),
        ];
    }

    pub fn zoom_at(&mut self, factor: f32, screen_pt: [f32; 2]) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(0.08, 4.5);
        if (new_zoom - old_zoom).abs() < 1e-5 {
            return;
        }
        // Keep the world coordinate under `screen_pt` stationary.
        let wx = (screen_pt[0] - self.pan[0]) / old_zoom;
        let wy = (screen_pt[1] - self.pan[1]) / old_zoom;
        self.zoom = new_zoom;
        self.pan = [
            screen_pt[0] - wx * new_zoom,
            screen_pt[1] - wy * new_zoom,
        ];
    }

    pub fn zoom_center(&mut self, factor: f32) {
        let cx = self.viewport_size[0].max(320.0) * 0.5;
        let cy = self.viewport_size[1].max(240.0) * 0.5;
        self.zoom_at(factor, [cx, cy]);
    }

    pub fn center_on_world(&mut self, wx: f64, wy: f64) {
        let vp_w = self.viewport_size[0].max(320.0);
        let vp_h = self.viewport_size[1].max(240.0);
        if self.zoom < 0.75 {
            self.zoom = 0.90;
        }
        self.pan = [
            vp_w * 0.5 - wx as f32 * self.zoom,
            vp_h * 0.5 - wy as f32 * self.zoom,
        ];
    }

    /// Smoothly frame all wires, rail symbols, and connected pins belonging to `net_name`.
    pub fn center_on_net(&mut self, net_name: &str) {
        let Some(scene) = &self.scene else {
            return;
        };
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut include = |x: f64, y: f64| {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        };
        for w in &scene.wires {
            if w.net == net_name {
                for p in &w.points {
                    include(p.x, p.y);
                }
            }
        }
        for rs in &scene.rail_symbols {
            if rs.rail_name == net_name {
                include(rs.pos.x, rs.pos.y);
            }
        }
        if let Some(net) = self.netlist.as_ref().and_then(|nl| nl.nets.get(net_name)) {
            for pin_ref in &net.pins {
                if let Some(sym) = scene.symbols.iter().find(|s| s.refdes == pin_ref.part) {
                    if let Some(p) = sym.pins.iter().find(|p| p.name == pin_ref.pin) {
                        include(p.tip_pt.x, p.tip_pt.y);
                    } else {
                        let c = sym.bounds.center();
                        include(c.x, c.y);
                    }
                }
            }
        }
        if !min_x.is_finite() {
            return;
        }
        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;
        let bw = ((max_x - min_x) as f32).max(160.0);
        let bh = ((max_y - min_y) as f32).max(120.0);
        let vp_w = self.viewport_size[0].max(320.0);
        let vp_h = self.viewport_size[1].max(240.0);
        let zx = (vp_w * 0.72) / bw;
        let zy = (vp_h * 0.72) / bh;
        self.zoom = zx.min(zy).clamp(0.25, 1.35);
        self.pan = [
            vp_w * 0.5 - cx as f32 * self.zoom,
            vp_h * 0.5 - cy as f32 * self.zoom,
        ];
    }

    /// Click-to-locate handler for ERC diagnostics (supports part, `PART.PIN`, or net name).
    pub fn focus_erc_target(&mut self, target: &str) {
        let part_candidate = target.split('.').next().unwrap_or(target);
        if self
            .netlist
            .as_ref()
            .is_some_and(|nl| nl.parts.contains_key(part_candidate))
        {
            self.select_part(Some(part_candidate.to_string()));
            if let Some(center) = self
                .scene
                .as_ref()
                .and_then(|sc| sc.symbols.iter().find(|sy| sy.refdes == part_candidate))
                .map(|sy| sy.bounds.center())
            {
                self.center_on_world(center.x, center.y);
            }
            self.status_msg = format!("Located ERC target part {part_candidate}");
            return;
        }
        if self
            .netlist
            .as_ref()
            .is_some_and(|nl| nl.nets.contains_key(target))
        {
            self.selected_part = None;
            self.selected_net = Some(target.to_string());
            self.center_on_net(target);
            self.status_msg = format!("Located ERC target net '{target}'");
        }
    }

    pub fn export_svg_beside_file(&mut self) {
        let Some(scene) = &self.scene else {
            self.status_msg = "Nothing to export".to_string();
            return;
        };
        let out_path = self.file_path.with_extension("svg");
        let svg = j2e_sch_layout::render_svg(scene);
        match std::fs::write(&out_path, svg) {
            Ok(_) => self.status_msg = format!("Exported SVG -> {}", out_path.display()),
            Err(e) => self.status_msg = format!("SVG export error: {e}"),
        }
    }

    pub fn export_kicad_beside_file(&mut self) {
        let Some(nl) = &self.netlist else {
            self.status_msg = "Nothing to export".to_string();
            return;
        };
        let out_path = self.file_path.with_extension("kicad_sch");
        match j2e_kicad::export_kicad_sch_file(nl, &out_path) {
            Ok(_) => self.status_msg = format!("Exported KiCad -> {}", out_path.display()),
            Err(e) => self.status_msg = format!("KiCad export error: {e}"),
        }
    }

    pub fn world_to_screen(&self, x: f64, y: f64) -> [f32; 2] {
        [x as f32 * self.zoom + self.pan[0], y as f32 * self.zoom + self.pan[1]]
    }

    pub fn screen_to_world(&self, sx: f32, sy: f32) -> (f64, f64) {
        (
            ((sx - self.pan[0]) / self.zoom) as f64,
            ((sy - self.pan[1]) / self.zoom) as f64,
        )
    }

    /// Snap to the nearest component pin tip within 18px screen radius (KiCad pin-snap!).
    pub fn hit_test_pin(&self, sx: f32, sy: f32) -> Option<(PinRef, Point)> {
        let scene = self.scene.as_ref()?;
        let max_dist_sq = 18.0_f32 * 18.0_f32;
        let mut best: Option<(f32, PinRef, Point)> = None;
        for sym in &scene.symbols {
            for pin in &sym.pins {
                let [px, py] = self.world_to_screen(pin.tip_pt.x, pin.tip_pt.y);
                let d2 = (px - sx).powi(2) + (py - sy).powi(2);
                if d2 <= max_dist_sq && best.as_ref().is_none_or(|b| d2 < b.0) {
                    best = Some((
                        d2,
                        PinRef {
                            part: sym.refdes.clone(),
                            pin: pin.name.clone(),
                        },
                        pin.tip_pt,
                    ));
                }
            }
        }
        best.map(|(_, pr, pt)| (pr, pt))
    }

    pub fn hit_test_symbol(&self, sx: f32, sy: f32) -> Option<String> {
        let (wx, wy) = self.screen_to_world(sx, sy);
        let scene = self.scene.as_ref()?;
        for sym in &scene.symbols {
            if wx >= sym.bounds.x - 8.0
                && wx <= sym.bounds.right() + 8.0
                && wy >= sym.bounds.y - 8.0
                && wy <= sym.bounds.bottom() + 8.0
            {
                return Some(sym.refdes.clone());
            }
        }
        None
    }

    /// Hit-test orthogonal wires within 8px screen distance to select or label nets directly on canvas.
    pub fn hit_test_wire(&self, sx: f32, sy: f32) -> Option<String> {
        let (wx, wy) = self.screen_to_world(sx, sy);
        let tol_world = (9.0 / self.zoom.max(0.1)) as f64;
        let tol_sq = tol_world * tol_world;
        let scene = self.scene.as_ref()?;
        for wire in &scene.wires {
            for seg in wire.points.windows(2) {
                let d2 = dist_to_segment_sq(wx, wy, seg[0].x, seg[0].y, seg[1].x, seg[1].y);
                if d2 <= tol_sq {
                    return Some(wire.net.clone());
                }
            }
        }
        None
    }
}

pub fn discover_sibling_mao_files(current: &Path) -> Vec<PathBuf> {
    let dir = current
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("mao"))
        .collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_led_state() -> StudioState {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/01_led_blink.mao");
        StudioState::load(p)
    }

    #[test]
    fn kicad_wire_label_power_place_rotate_undo_redo_and_zero_xy_save() {
        let mut st = load_led_state();
        assert_eq!(st.doc.as_ref().unwrap().parts.len(), 2);

        // 1. Place new resistor at clicked world coordinate (A mode)
        st.new_part_type = "res";
        st.suggest_next_refdes();
        let new_ref = st.new_part_ref.text.clone();
        st.place_part_at_world(320.0, 200.0);
        assert!(st.doc.as_ref().unwrap().parts.contains_key(&new_ref));
        assert!(st.doc.as_ref().unwrap().parts[&new_ref].uid.is_some());

        // 2. Wire pin-to-pin (W mode)
        st.connect_pins_wire(
            PinRef { part: new_ref.clone(), pin: "1".to_string() },
            PinRef { part: "R1".to_string(), pin: "2".to_string() },
        );
        assert!(st.doc.as_ref().unwrap().nets.iter().any(|n| n.contains(&format!("{new_ref}.1 --> R1.2"))));

        // 3. Attach Power rail to pin (P mode)
        st.active_power_rail = "GND".to_string();
        st.attach_power_to_pin(PinRef { part: new_ref.clone(), pin: "2".to_string() });
        assert!(st.doc.as_ref().unwrap().nets.iter().any(|n| n.contains(&format!("{new_ref}.2 --> rail(GND)"))));

        // 4. Attach / rename Net Label (L mode)
        st.active_label_edit = TextEdit::new("LED_DRV_NET");
        st.rename_net_label("LED_ANODE");
        assert!(st.netlist.as_ref().unwrap().nets.contains_key("LED_DRV_NET"));

        // 5. Rotate selected part 90° (R mode) and Undo/Redo
        st.select_part(Some(new_ref.clone()));
        st.rotate_selected_part();
        assert_eq!(st.overrides[&new_ref].rotation_steps, 1);
        st.undo();
        assert_eq!(st.overrides.get(&new_ref).map(|o| o.rotation_steps).unwrap_or(0), 0);
        st.redo();
        assert_eq!(st.overrides[&new_ref].rotation_steps, 1);

        // 6. Save to temp file and verify ZERO-XY invariant + stable UIDs on every part & sheet
        let tmp_path = std::env::temp_dir().join("j2e_zero_xy_test.mao");
        let sidecar_path = layout_sidecar_path(&tmp_path);
        st.file_path = tmp_path.clone();
        st.save_to_disk();
        let saved = std::fs::read_to_string(&tmp_path).expect("saved .mao");
        assert!(sidecar_path.exists(), "sidecar layout json should persist overrides");

        // Reload in a fresh StudioState and confirm overrides are restored automatically
        let reloaded = StudioState::load(tmp_path.clone());
        assert_eq!(reloaded.overrides.get(&new_ref).map(|o| o.rotation_steps), Some(1));

        let _ = std::fs::remove_file(&tmp_path);
        let _ = std::fs::remove_file(&sidecar_path);

        assert!(saved.contains("sheet_uid:"), "saved .mao must contain sheet_uid");
        assert!(saved.contains("uid:"), "saved .mao must contain part uids");
        assert!(!saved.contains("dx:"), "Zero-XY invariant violated: found dx");
        assert!(!saved.contains("dy:"), "Zero-XY invariant violated: found dy");
        assert!(!saved.contains("rotation_steps:"), "Zero-XY invariant violated: found rotation_steps");
    }

    #[test]
    fn zoom_at_keeps_world_point_under_cursor() {
        let mut st = load_led_state();
        let cursor = [420.0, 260.0];
        let (wx_before, wy_before) = st.screen_to_world(cursor[0], cursor[1]);
        st.zoom_at(1.4, cursor);
        let (wx_after, wy_after) = st.screen_to_world(cursor[0], cursor[1]);
        assert!((wx_before - wx_after).abs() < 1e-3);
        assert!((wy_before - wy_after).abs() < 1e-3);
    }

    #[test]
    fn token_boundary_matching_avoids_prefix_collisions() {
        assert!(stmt_contains_pin("R1.1 --> U1.IN", "R1.1"));
        assert!(!stmt_contains_pin("R1.10 --> U1.IN", "R1.1"));
        assert!(!stmt_contains_pin("XR1.1 --> U1.IN", "R1.1"));

        assert!(stmt_has_net_label("R1.1 --[VCC]--> U1.VIN", "VCC"));
        assert!(stmt_has_net_label("R1.1 --[VCC, 50ohm]--> U1.VIN", "VCC"));
        assert!(!stmt_has_net_label("R1.1 --[VCC_3V3]--> U1.VIN", "VCC"));

        assert!(stmt_contains_part("U1.VIN --> rail(VCC)", "U1"));
        assert!(!stmt_contains_part("XU1.VIN --> rail(VCC)", "U1"));
    }

    #[test]
    fn center_on_net_and_focus_erc_target_work() {
        let mut st = load_led_state();
        st.focus_erc_target("R1.1");
        assert_eq!(st.selected_part.as_deref(), Some("R1"));
        st.focus_erc_target("LED_ANODE");
        assert_eq!(st.selected_net.as_deref(), Some("LED_ANODE"));
    }
}
