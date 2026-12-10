use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use indexmap::IndexMap;
use j2e_core::ast::{MaoDocument, PartDef, RailDef};
use j2e_core::erc::ErcReport;
use j2e_core::netlist::{Netlist, PinRef};
use j2e_parts::{PartResolver, ResolvedPart};
use j2e_sch_layout::scene::{PartPlacementOverride, Point, SchematicScene};
use j2e_sch_layout::{layout_schematic_with_options, LayoutOptions};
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
    /// Click pin/wire/rail -> orthogonal preview -> click target to connect (`W`).
    Wire,
    /// Click any pin or wire to attach/rename a Net Label (`L`).
    Label,
    /// Click any pin to attach a Power/GND rail symbol (`P`).
    Power,
    /// Click anywhere on canvas to drop a new component (`A`).
    Place,
    /// Click any pin to toggle no_connect (×) marker (X).
    NoConnect,
}

/// Interactive snap endpoint for KiCad-grade Wire Mode (`W`).
#[derive(Debug, Clone, PartialEq)]
pub enum WireTarget {
    Pin(PinRef, Point),
    Rail(String, Point),
    Net(String, Point),
}

impl WireTarget {
    pub fn point(&self) -> Point {
        match self {
            WireTarget::Pin(_, pt) | WireTarget::Rail(_, pt) | WireTarget::Net(_, pt) => *pt,
        }
    }

    pub fn display_label(&self) -> String {
        match self {
            WireTarget::Pin(p, _) => p.to_string(),
            WireTarget::Rail(r, _) => format!("rail({r})"),
            WireTarget::Net(n, _) => format!("net({n})"),
        }
    }

    pub fn same_endpoint(&self, other: &Self) -> bool {
        match (self, other) {
            (WireTarget::Pin(a, _), WireTarget::Pin(b, _)) => a == b,
            (WireTarget::Rail(a, _), WireTarget::Rail(b, _)) => a == b,
            (WireTarget::Net(a, _), WireTarget::Net(b, _)) => a == b,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StandaloneRail {
    pub id: usize,
    pub rail_name: String,
    pub is_ground: bool,
    pub pos: Point,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum ClipboardItem {
    Part(PartClipboard),
    Rail {
        rail_name: String,
        is_ground: bool,
        source_pos: Option<Point>,
    },
}

#[derive(Debug, Clone)]
pub struct UndoSnapshot {
    pub doc: MaoDocument,
    pub overrides: HashMap<String, PartPlacementOverride>,
    pub standalone_rails: Vec<StandaloneRail>,
}

#[derive(Debug, Clone)]
pub struct PartClipboard {
    pub source_refdes: String,
    pub part: PartDef,
    pub rotation_steps: u8,
    pub source_center: Option<Point>,
}

pub struct StudioState {
    pub file_path: PathBuf,
    pub sibling_files: Vec<PathBuf>,
    pub last_mtime: Option<SystemTime>,
    pub last_poll_t: f64,
    pub reload_count: usize,
    pub load_error: Option<String>,
    pub status_msg: String,
    pub live_kicad_sync: bool,
    pub kicad_sync_status: Option<String>,
    pub last_kicad_mtime: Option<SystemTime>,
    pub last_saved_mao_raw: Option<String>,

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
    pub resolved_parts: HashMap<String, ResolvedPart>,
    pub fold_unused_pins: bool,
    pub pin_search: TextEdit,
    pub selected_unit: Option<String>,
    pub dragging_unit: Option<String>,
    pub hovered_unit: Option<String>,

    // Viewport & interactive cursor/drag state
    pub viewport_size: [f32; 2],
    pub pan: [f32; 2],
    pub pan_start: [f32; 2],
    pub zoom: f32,
    pub show_grid: bool,
    pub dark_mode: bool,
    pub tool: CanvasTool,
    pub cursor_screen: [f32; 2],
    pub cursor_in_canvas: bool,
    pub hovered_pin: Option<(PinRef, Point)>,
    pub hovered_wire_target: Option<WireTarget>,
    pub hovered_part: Option<String>,
    pub hovered_net: Option<String>,
    pub wire_start: Option<WireTarget>,
    pub wire_waypoints: Vec<Point>,
    pub wire_hv_first: bool,
    pub wire_started_this_press: bool,
    pub dragging_part: Option<String>,
    pub drag_part_origin: (f64, f64),
    pub drag_undo_pushed: bool,
    pub pan_active: bool,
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

    // Copy/Paste clipboard for parts
    pub clipboard: Option<ClipboardItem>,
    pub paste_count: usize,

    pub standalone_rails: Vec<StandaloneRail>,
    pub next_standalone_rail_id: usize,
    pub selected_standalone_rail: Option<usize>,
    pub hovered_standalone_rail: Option<usize>,
    pub dragging_standalone_rail: Option<usize>,
    pub drag_rail_origin: Point,
}

pub fn snap_to_grid(v: f64) -> f64 {
    (v / GRID_STEP).round() * GRID_STEP
}

pub fn is_ground_rail_name(name: &str) -> bool {
    matches!(
        name.to_uppercase().as_str(),
        "GND" | "AGND" | "DGND" | "PGND" | "VSS" | "GNDA" | "GNDD"
    )
}

/// Suggest the next free refdes by incrementing the trailing digits of `base_refdes`
/// (e.g. `R12` -> `R13`, `U1` -> `U2`, `LED` -> `LED2`).
pub fn next_available_refdes(doc: &MaoDocument, base_refdes: &str) -> String {
    let trimmed = base_refdes.trim();
    let digit_start = trimmed
        .char_indices()
        .rev()
        .take_while(|&(_, c)| c.is_ascii_digit())
        .last()
        .map(|(idx, _)| idx)
        .unwrap_or(trimmed.len());
    let (prefix, start_idx) = if digit_start < trimmed.len() {
        let p = &trimmed[..digit_start];
        let n = trimmed[digit_start..].parse::<usize>().unwrap_or(1);
        (p, n.saturating_add(1))
    } else {
        (trimmed, 2usize)
    };
    let mut idx = start_idx;
    loop {
        let candidate = format!("{prefix}{idx}");
        if !doc.parts.contains_key(&candidate) {
            return candidate;
        }
        idx += 1;
    }
}

/// Generate a UID that is guaranteed unique among all existing part UIDs in the document.
pub fn generate_unique_part_uid(doc: &MaoDocument, refdes: &str) -> String {
    for salt in 0usize.. {
        let candidate = j2e_core::generate_uid(&format!("part:{}:{refdes}:{salt}", doc.project));
        if !doc
            .parts
            .values()
            .any(|p| p.uid.as_deref() == Some(candidate.as_str()))
        {
            return candidate;
        }
    }
    unreachable!()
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

fn closest_point_on_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> (f64, Point) {
    let dx = bx - ax;
    let dy = by - ay;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        let d2 = (px - ax).powi(2) + (py - ay).powi(2);
        return (d2, Point::new(ax, ay));
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = ax + t * dx;
    let proj_y = ay + t * dy;
    let d2 = (px - proj_x).powi(2) + (py - proj_y).powi(2);
    (d2, Point::new(proj_x, proj_y))
}

fn dist_to_segment_sq(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    closest_point_on_segment(px, py, ax, ay, bx, by).0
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
            status_msg: "Ready · Keys: [W] Wire · [M] Move · [R] Rotate · [L] Label · [P] Power · [A] Place · [Del] Delete · [X] NC".to_string(),
            live_kicad_sync: true,
            kicad_sync_status: None,
            last_kicad_mtime: None,
            last_saved_mao_raw: None,
            doc: None,
            overrides: HashMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            dirty: false,
            netlist: None,
            erc: None,
            scene: None,
            resolved_parts: HashMap::new(),
            fold_unused_pins: false,
            pin_search: TextEdit::new(""),
            selected_unit: None,
            dragging_unit: None,
            hovered_unit: None,
            viewport_size: [980.0, 740.0],
            pan: [24.0, 20.0],
            pan_start: [24.0, 20.0],
            zoom: 1.0,
            show_grid: true,
            dark_mode: true,
            tool: CanvasTool::Select,
            cursor_screen: [0.0, 0.0],
            cursor_in_canvas: false,
            hovered_pin: None,
            hovered_wire_target: None,
            hovered_part: None,
            hovered_net: None,
            wire_start: None,
            wire_waypoints: Vec::new(),
            wire_hv_first: true,
            wire_started_this_press: false,
            dragging_part: None,
            drag_part_origin: (0.0, 0.0),
            drag_undo_pushed: false,
            pan_active: false,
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
            clipboard: None,
            paste_count: 0,
            standalone_rails: Vec::new(),
            next_standalone_rail_id: 1,
            selected_standalone_rail: None,
            hovered_standalone_rail: None,
            dragging_standalone_rail: None,
            drag_rail_origin: Point::new(0.0, 0.0),
        };
        s.reload_from_disk();
        s.fit_to_viewport();
        s.suggest_next_refdes();
        s
    }

    pub fn set_tool(&mut self, tool: CanvasTool) {
        self.tool = tool;
        self.wire_start = None;
        self.wire_waypoints.clear();
        self.wire_started_this_press = false;
        self.dragging_part = None;
        self.dragging_unit = None;
        self.dragging_standalone_rail = None;
        self.drag_undo_pushed = false;
        self.pan_active = false;
        self.status_msg = match tool {
            CanvasTool::Select => "Select [Esc] · Drag part to move, drag empty canvas or Middle-drag to pan, Scroll to zoom".to_string(),
            CanvasTool::Move => "Move [M] · Drag any component on grid (wires re-route live!)".to_string(),
            CanvasTool::Wire => "Wire [W] · Click Pin/Wire/Rail to connect · Click empty for corner · [Space] flip · [Bksp] undo corner".to_string(),
            CanvasTool::Label => format!("Label [L] · Click any Pin or Wire to label '{}'", self.active_label_edit.text.trim()),
            CanvasTool::Power => format!("Power [P] · Click any Pin to attach rail({})", self.active_power_rail),
            CanvasTool::Place => format!("Place [A] · Click canvas to drop {} ({}) · Right-click cancels", self.new_part_ref.text.trim(), self.new_part_type),
            CanvasTool::NoConnect => "NoConnect [X] · Click any Pin to toggle no_connect (×) marker".to_string(),
        };
    }

    pub fn cancel_wire(&mut self) {
        self.wire_start = None;
        self.wire_waypoints.clear();
        self.wire_started_this_press = false;
    }

    pub fn push_wire_waypoint(&mut self, target: Point) {
        let Some(start) = &self.wire_start else {
            return;
        };
        let last = self.wire_waypoints.last().copied().unwrap_or_else(|| start.point());
        if (last.x - target.x).abs() < 1.0 && (last.y - target.y).abs() < 1.0 {
            return;
        }
        let elbow = if self.wire_hv_first {
            Point::new(target.x, last.y)
        } else {
            Point::new(last.x, target.y)
        };
        if ((elbow.x - last.x).abs() > 1.0 || (elbow.y - last.y).abs() > 1.0)
            && ((elbow.x - target.x).abs() > 1.0 || (elbow.y - target.y).abs() > 1.0)
        {
            self.wire_waypoints.push(elbow);
        }
        self.wire_waypoints.push(target);
        self.status_msg = format!(
            "Added corner ({} pts) · Click target Pin/Wire/Rail · [Bksp] undo corner · Right-click cancels",
            self.wire_waypoints.len()
        );
    }

    pub fn pop_wire_waypoint(&mut self) {
        if self.wire_waypoints.pop().is_some() {
            self.status_msg = format!("Removed last corner ({} left)", self.wire_waypoints.len());
        } else if self.wire_start.is_some() {
            self.cancel_wire();
            self.status_msg = "Wire cancelled".to_string();
        }
    }

    pub fn toggle_wire_posture(&mut self) {
        self.wire_hv_first = !self.wire_hv_first;
        self.status_msg = if self.wire_hv_first {
            "Wire posture: Horizontal → Vertical [Space to flip]".to_string()
        } else {
            "Wire posture: Vertical → Horizontal [Space to flip]".to_string()
        };
    }

    pub fn switch_file(&mut self, path: PathBuf) {
        self.file_path = path;
        self.selected_net = None;
        self.selected_part = None;
        self.hovered_part = None;
        self.hovered_net = None;
        self.hovered_pin = None;
        self.hovered_wire_target = None;
        self.wire_start = None;
        self.wire_waypoints.clear();
        self.wire_started_this_press = false;
        self.dragging_part = None;
        self.drag_undo_pushed = false;
        self.pan_active = false;
        self.sidebar_page = 0;
        self.search_query = TextEdit::new("");
        self.selected_unit = None;
        self.dragging_unit = None;
        self.hovered_unit = None;
        self.pin_search = TextEdit::new("");
        self.reload_count = 0;
        self.dirty = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.overrides.clear();
        self.standalone_rails.clear();
        self.next_standalone_rail_id = 1;
        self.selected_standalone_rail = None;
        self.hovered_standalone_rail = None;
        self.dragging_standalone_rail = None;
        self.paste_count = 0;
        self.kicad_sync_status = None;
        self.last_kicad_mtime = None;
        self.last_saved_mao_raw = None;
        self.reload_from_disk();
        self.fit_to_viewport();
        self.suggest_next_refdes();
        self.status_msg = format!("Opened {}", self.file_path.display());
    }

    pub fn reload_from_disk(&mut self) {
        self.last_mtime = std::fs::metadata(&self.file_path)
            .and_then(|m| m.modified())
            .ok();
        self.last_saved_mao_raw = std::fs::read_to_string(&self.file_path).ok();
        let sch_path = self.companion_kicad_sch_path();
        self.last_kicad_mtime = if sch_path.exists() {
            std::fs::metadata(&sch_path).and_then(|m| m.modified()).ok()
        } else {
            None
        };
        match j2e_core::parse_mao_file(&self.file_path) {
            Ok((doc, statements)) => {
                let netlist = j2e_core::netlist::compile_netlist(&doc, &statements);
                let resolver = PartResolver::for_mao_path(&self.file_path);
                let resolved_parts = resolver.resolve_netlist_parts(&netlist);
                let catalog = resolver.build_erc_catalog(&netlist);
                let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);
                let options = LayoutOptions {
                    fold_unconnected_pins: self.fold_unused_pins,
                    split_multi_unit: true,
                    resolved_parts: resolved_parts.clone(),
                };
                let scene = layout_schematic_with_options(&netlist, &self.overrides, &options);
                self.doc = Some(doc);
                self.netlist = Some(netlist);
                self.erc = Some(report);
                self.scene = Some(scene);
                self.resolved_parts = resolved_parts;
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
        let resolver = PartResolver::for_mao_path(&self.file_path);
        let resolved_parts = resolver.resolve_netlist_parts(&netlist);
        let catalog = resolver.build_erc_catalog(&netlist);
        let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);
        let options = LayoutOptions {
            fold_unconnected_pins: self.fold_unused_pins,
            split_multi_unit: true,
            resolved_parts: resolved_parts.clone(),
        };
        let scene = layout_schematic_with_options(&netlist, &self.overrides, &options);
        self.netlist = Some(netlist);
        self.erc = Some(report);
        self.scene = Some(scene);
        self.resolved_parts = resolved_parts;
        self.load_error = None;
    }

    pub fn relayout_only(&mut self) {
        if let Some(nl) = &self.netlist {
            self.scene = Some(layout_schematic_with_options(
                nl,
                &self.overrides,
                &LayoutOptions {
                    fold_unconnected_pins: self.fold_unused_pins,
                    split_multi_unit: true,
                    resolved_parts: self.resolved_parts.clone(),
                },
            ));
        }
    }

    /// Recompile `.mao` into netlist + scene while keeping all existing components pinned
    /// at their current visual coordinates so adding a wire never causes parts to jump around.
    pub fn recompile_preserving_positions(&mut self) {
        let prev_centers: HashMap<String, Point> = self
            .scene
            .as_ref()
            .map(|sc| {
                sc.symbols
                    .iter()
                    .map(|sy| (sy.override_key().to_string(), sy.bounds.center()))
                    .collect()
            })
            .unwrap_or_default();

        self.recompile_from_doc();
        if prev_centers.is_empty() {
            return;
        }
        let mut adjusted = false;
        if let Some(scene) = &self.scene {
            for sym in &scene.symbols {
                let key = sym.override_key().to_string();
                if let Some(&prev_c) = prev_centers.get(&key) {
                    let new_c = sym.bounds.center();
                    let shift_x = prev_c.x - new_c.x;
                    let shift_y = prev_c.y - new_c.y;
                    if shift_x.abs() > 0.5 || shift_y.abs() > 0.5 {
                        let entry = self.overrides.entry(key).or_default();
                        entry.dx += shift_x;
                        entry.dy += shift_y;
                        adjusted = true;
                    }
                }
            }
        }
        if adjusted {
            self.relayout_only();
        }
    }

    pub fn push_undo(&mut self) {
        if let Some(doc) = &self.doc {
            self.undo_stack.push(UndoSnapshot {
                doc: doc.clone(),
                overrides: self.overrides.clone(),
                standalone_rails: self.standalone_rails.clone(),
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
                    standalone_rails: self.standalone_rails.clone(),
                });
            }
            self.doc = Some(prev.doc);
            self.overrides = prev.overrides;
            self.standalone_rails = prev.standalone_rails;
            self.dragging_standalone_rail = None;
            if self.selected_standalone_rail.is_some_and(|id| !self.standalone_rails.iter().any(|r| r.id == id)) {
                self.selected_standalone_rail = None;
            }
            self.next_standalone_rail_id = self.next_standalone_rail_id.max(
                self.standalone_rails.iter().map(|r| r.id + 1).max().unwrap_or(1)
            );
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
                    standalone_rails: self.standalone_rails.clone(),
                });
            }
            self.doc = Some(next.doc);
            self.overrides = next.overrides;
            self.standalone_rails = next.standalone_rails;
            self.dragging_standalone_rail = None;
            if self.selected_standalone_rail.is_some_and(|id| !self.standalone_rails.iter().any(|r| r.id == id)) {
                self.selected_standalone_rail = None;
            }
            self.next_standalone_rail_id = self.next_standalone_rail_id.max(
                self.standalone_rails.iter().map(|r| r.id + 1).max().unwrap_or(1)
            );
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
        let existing_disk = std::fs::read_to_string(&self.file_path).ok();
        let existing_raw = existing_disk
            .as_deref()
            .or(self.last_saved_mao_raw.as_deref());
        match j2e_kicad::serialize_mao_preserving_comments(doc, existing_raw) {
            Ok(yaml) => match std::fs::write(&self.file_path, &yaml) {
                Ok(_) => {
                    self.last_saved_mao_raw = Some(yaml);
                    self.last_mtime = std::fs::metadata(&self.file_path)
                        .and_then(|m| m.modified())
                        .ok();
                    self.overrides.clear();
                    self.recompile_from_doc();
                    self.fit_to_viewport();
                    self.dirty = false;
                    if self.live_kicad_sync {
                        if let Some(netlist) = &self.netlist {
                            let opts = j2e_kicad::KiCadExportOptions {
                                resolved_parts: self.resolved_parts.clone(),
                                scene: self.scene.clone(),
                            };
                            match j2e_kicad::sync_kicad_companion_project(
                                &self.file_path,
                                netlist,
                                &opts,
                                None,
                            ) {
                                Ok(res) => {
                                    self.last_kicad_mtime = std::fs::metadata(&res.sch_path)
                                        .and_then(|m| m.modified())
                                        .ok();
                                    let msg = "KiCad Synced ✓".to_string();
                                    self.kicad_sync_status = Some(msg.clone());
                                    self.status_msg = format!(
                                        "Saved {} · Regenerated deterministic layout · {msg}",
                                        self.file_path.display()
                                    );
                                }
                                Err(e) => {
                                    self.kicad_sync_status = Some("KiCad Sync Err".to_string());
                                    self.status_msg = format!(
                                        "Saved {} · KiCad sync error: {e}",
                                        self.file_path.display()
                                    );
                                }
                            }
                        }
                    } else {
                        self.status_msg = format!(
                            "Saved {} · Regenerated deterministic layout",
                            self.file_path.display()
                        );
                    }
                }
                Err(e) => self.status_msg = format!("Save error: {e}"),
            },
            Err(e) => self.status_msg = format!("Serialize error: {e}"),
        }
    }

    pub fn select_part(&mut self, refdes: Option<String>) {
        self.selected_net = None;
        self.selected_standalone_rail = None;
        self.selected_part = refdes.clone();
        self.selected_unit = refdes
            .as_ref()
            .and_then(|r| {
                self.scene
                    .as_ref()
                    .and_then(|sc| sc.symbols.iter().find(|s| &s.refdes == r))
                    .map(|s| s.override_key().to_string())
            })
            .or_else(|| refdes.clone());
        self.sync_selected_part_form();
    }

    pub fn select_part_unit(&mut self, refdes: Option<String>, unit_key: Option<String>) {
        self.selected_net = None;
        self.selected_standalone_rail = None;
        self.selected_part = refdes;
        self.selected_unit = unit_key;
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
        let key = self.selected_unit.clone().unwrap_or_else(|| refdes.clone());
        let entry = self.overrides.entry(key).or_default();
        entry.rotation_steps = (entry.rotation_steps + 1) % 4;
        let deg = entry.rotation_steps as u16 * 90;
        self.dirty = true;
        self.relayout_only();
        self.status_msg = format!("Rotated {refdes} to {deg}°");
    }

    /// Copy the currently selected part, standalone rail, or attached rail net to the clipboard (`Ctrl+C`).
    pub fn copy_selected(&mut self) -> bool {
        if let Some(refdes) = self.selected_part.clone() {
            let Some(part) = self.doc.as_ref().and_then(|d| d.parts.get(&refdes)) else {
                self.status_msg = format!("Part '{refdes}' not found in document");
                return false;
            };
            let mut part = part.clone();
            part.uid = None;
            let rotation_steps = self
                .overrides
                .get(&refdes)
                .map(|o| o.rotation_steps % 4)
                .unwrap_or(0);
            let source_center = self
                .scene
                .as_ref()
                .and_then(|sc| sc.symbols.iter().find(|s| s.refdes == refdes))
                .map(|s| s.bounds.center());
            self.clipboard = Some(ClipboardItem::Part(PartClipboard {
                source_refdes: refdes.clone(),
                part,
                rotation_steps,
                source_center,
            }));
            self.paste_count = 0;
            self.status_msg = format!("Copied part {refdes}");
            return true;
        }
        if let Some(id) = self.selected_standalone_rail {
            if let Some(sr) = self.standalone_rails.iter().find(|r| r.id == id).cloned() {
                self.clipboard = Some(ClipboardItem::Rail {
                    rail_name: sr.rail_name.clone(),
                    is_ground: sr.is_ground,
                    source_pos: Some(sr.pos),
                });
                self.paste_count = 0;
                self.status_msg = format!("Copied rail({})", sr.rail_name);
                return true;
            }
        }
        if let Some(net_name) = self.selected_net.clone() {
            let is_rail = self.doc.as_ref().is_some_and(|d| d.rails.contains_key(&net_name))
                || self
                    .netlist
                    .as_ref()
                    .and_then(|nl| nl.nets.get(&net_name))
                    .is_some_and(|n| n.is_rail);
            if is_rail {
                let is_ground = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.rails.get(&net_name))
                    .map(|r| r.reference)
                    .unwrap_or_else(|| is_ground_rail_name(&net_name));
                let source_pos = self
                    .scene
                    .as_ref()
                    .and_then(|sc| sc.rail_symbols.iter().find(|rs| rs.rail_name == net_name))
                    .map(|rs| rs.pos);
                self.clipboard = Some(ClipboardItem::Rail {
                    rail_name: net_name.clone(),
                    is_ground,
                    source_pos,
                });
                self.paste_count = 0;
                self.status_msg = format!("Copied rail({net_name})");
                return true;
            }
        }
        self.status_msg = "Select a component or Power/GND rail first to copy [Ctrl+C]".to_string();
        false
    }

    /// Copy the currently selected part (definition + rotation + position) to the clipboard (`Ctrl+C`).
    #[allow(dead_code)]
    pub fn copy_selected_part(&mut self) -> bool {
        self.copy_selected()
    }

    /// Paste the clipboard item at `target_world` (or offset from source position) (`Ctrl+V`).
    pub fn paste_part(&mut self, target_world: Option<(f64, f64)>) -> Option<String> {
        let Some(clip) = self.clipboard.clone() else {
            self.status_msg = "Clipboard is empty — copy a part first [Ctrl+C]".to_string();
            return None;
        };
        match clip {
            ClipboardItem::Part(clip) => {
                let Some(doc) = &self.doc else {
                    return None;
                };
                let new_ref = next_available_refdes(doc, &clip.source_refdes);
                let new_uid = generate_unique_part_uid(doc, &new_ref);
                self.push_undo();
                let mut part = clip.part.clone();
                part.uid = Some(new_uid);
                self.doc
                    .as_mut()
                    .unwrap()
                    .parts
                    .insert(new_ref.clone(), part);
                self.recompile_preserving_positions();
                self.paste_count += 1;
                let target_center = target_world
                    .map(|(wx, wy)| (snap_to_grid(wx), snap_to_grid(wy)))
                    .or_else(|| {
                        clip.source_center.map(|c| {
                            let off = 48.0 * self.paste_count as f64;
                            (snap_to_grid(c.x + off), snap_to_grid(c.y + off))
                        })
                    });
                if let Some((tx, ty)) = target_center {
                    if let Some(sym) = self
                        .scene
                        .as_ref()
                        .and_then(|sc| sc.symbols.iter().find(|s| s.refdes == new_ref))
                    {
                        let c = sym.bounds.center();
                        let dx = snap_to_grid(tx - c.x);
                        let dy = snap_to_grid(ty - c.y);
                        self.overrides.insert(
                            new_ref.clone(),
                            PartPlacementOverride {
                                dx,
                                dy,
                                rotation_steps: clip.rotation_steps,
                            },
                        );
                        self.relayout_only();
                    }
                } else if clip.rotation_steps != 0 {
                    self.overrides.insert(
                        new_ref.clone(),
                        PartPlacementOverride {
                            dx: 0.0,
                            dy: 0.0,
                            rotation_steps: clip.rotation_steps,
                        },
                    );
                    self.relayout_only();
                }
                self.dirty = true;
                self.select_part(Some(new_ref.clone()));
                self.status_msg = format!("Pasted part {new_ref}");
                Some(new_ref)
            }
            ClipboardItem::Rail {
                rail_name,
                is_ground,
                source_pos,
            } => {
                self.doc.as_ref()?;
                self.paste_count += 1;
                let (tx, ty) = target_world
                    .map(|(wx, wy)| (snap_to_grid(wx), snap_to_grid(wy)))
                    .or_else(|| {
                        source_pos.map(|p| {
                            let off = 48.0 * self.paste_count as f64;
                            (snap_to_grid(p.x + off), snap_to_grid(p.y + off))
                        })
                    })
                    .unwrap_or_else(|| {
                        let (wx, wy) = self.screen_to_world(
                            self.viewport_size[0].max(320.0) * 0.5,
                            self.viewport_size[1].max(240.0) * 0.5,
                        );
                        (snap_to_grid(wx), snap_to_grid(wy))
                    });
                if self.place_standalone_rail(&rail_name, tx, ty).is_some() {
                    let kind = if is_ground { "GND" } else { "PWR" };
                    self.status_msg = format!("Pasted standalone {kind} rail({rail_name})");
                    Some(rail_name)
                } else {
                    None
                }
            }
        }
    }

    /// Duplicate the currently selected part, standalone rail, or attached rail net in place (`Ctrl+D`).
    pub fn duplicate_selected(&mut self) -> Option<String> {
        if self.copy_selected() {
            self.paste_part(None)
        } else {
            None
        }
    }

    /// Duplicate the currently selected part in place (`Ctrl+D`).
    pub fn duplicate_selected_part(&mut self) -> Option<String> {
        self.duplicate_selected()
    }

    /// Discard all interactive layout overrides and re-run the automatic layout (`Ctrl+L`).
    pub fn refresh_layout(&mut self) {
        let had_overrides = !self.overrides.is_empty();
        if had_overrides {
            self.push_undo();
            self.overrides.clear();
            self.dirty = true;
        }
        self.cancel_wire();
        self.dragging_part = None;
        self.dragging_standalone_rail = None;
        self.drag_undo_pushed = false;
        self.recompile_from_doc();
        self.fit_to_viewport();
        self.status_msg = if had_overrides {
            "Refreshed layout (cleared manual overrides)".to_string()
        } else {
            "Refreshed clean Auto-Layout".to_string()
        };
    }

    fn find_net_of_pin(&self, pin: &PinRef) -> Option<String> {
        let nl = self.netlist.as_ref()?;
        for (net_name, net) in &nl.nets {
            if net.pins.iter().any(|p| p == pin) {
                return Some(net_name.clone());
            }
        }
        None
    }

    fn find_anchor_pin_for_net(&self, net_name: &str, exclude: Option<&PinRef>) -> Option<PinRef> {
        let net = self.netlist.as_ref()?.nets.get(net_name)?;
        net.pins
            .iter()
            .find(|p| exclude.is_none_or(|ex| *p != ex))
            .cloned()
    }

    /// Connect two pins interactively in Wire Mode (`W`).
    #[allow(dead_code)]
    pub fn connect_pins_wire(&mut self, from: PinRef, to: PinRef) {
        self.connect_wire_targets(
            WireTarget::Pin(from, Point::new(0.0, 0.0)),
            WireTarget::Pin(to, Point::new(0.0, 0.0)),
        );
    }

    /// KiCad-grade Wire Mode connection supporting Pin↔Pin, Pin↔Rail, Pin↔Wire (T-junction), and Net↔Net.
    pub fn connect_wire_targets(&mut self, from: WireTarget, to: WireTarget) {
        if from.same_endpoint(&to) {
            self.status_msg = "Cannot wire an endpoint to itself".to_string();
            return;
        }

        // Normalize a Net target that is actually a power rail into WireTarget::Rail.
        let normalize = |t: WireTarget| -> WireTarget {
            match t {
                WireTarget::Net(name, pt)
                    if self
                        .netlist
                        .as_ref()
                        .and_then(|nl| nl.nets.get(&name))
                        .is_some_and(|n| n.is_rail) =>
                {
                    WireTarget::Rail(name, pt)
                }
                other => other,
            }
        };
        let from = normalize(from);
        let to = normalize(to);

        let (expr, ensure_rail, consumed_rail, msg) = match (from, to) {
            (WireTarget::Pin(p1, _), WireTarget::Pin(p2, _)) => {
                if let (Some(n1), Some(n2)) = (self.find_net_of_pin(&p1), self.find_net_of_pin(&p2)) {
                    if n1 == n2 {
                        self.status_msg = format!("{p1} and {p2} are already connected on net '{n1}'");
                        return;
                    }
                }
                (
                    format!("{p1} --> {p2}"),
                    None,
                    None,
                    format!("Wired {p1} --> {p2}"),
                )
            }
            (WireTarget::Pin(pin, _), WireTarget::Rail(rail, pt))
            | (WireTarget::Rail(rail, pt), WireTarget::Pin(pin, _)) => {
                if self.find_net_of_pin(&pin).as_deref() == Some(rail.as_str()) {
                    self.status_msg = format!("{pin} is already connected to rail({rail})");
                    return;
                }
                (
                    format!("{pin} --> rail({rail})"),
                    Some(rail.clone()),
                    Some((rail.clone(), pt)),
                    format!("Wired {pin} --> rail({rail})"),
                )
            }
            (WireTarget::Pin(pin, _), WireTarget::Net(net_name, _))
            | (WireTarget::Net(net_name, _), WireTarget::Pin(pin, _)) => {
                if self.find_net_of_pin(&pin).as_deref() == Some(net_name.as_str()) {
                    self.status_msg = format!("{pin} is already on net '{net_name}'");
                    return;
                }
                let Some(anchor) = self.find_anchor_pin_for_net(&net_name, Some(&pin)) else {
                    self.status_msg = format!("Net '{net_name}' has no anchor pin to tap");
                    return;
                };
                let expr = if net_name.starts_with("NET_") {
                    format!("{pin} --> {anchor}")
                } else {
                    format!("{pin} --[{net_name}]--> {anchor}")
                };
                (expr, None, None, format!("Tapped {pin} onto net '{net_name}'"))
            }
            (WireTarget::Net(net_name, _), WireTarget::Rail(rail, pt))
            | (WireTarget::Rail(rail, pt), WireTarget::Net(net_name, _)) => {
                let Some(anchor) = self.find_anchor_pin_for_net(&net_name, None) else {
                    self.status_msg = format!("Net '{net_name}' has no pin to connect to rail({rail})");
                    return;
                };
                (
                    format!("{anchor} --> rail({rail})"),
                    Some(rail.clone()),
                    Some((rail.clone(), pt)),
                    format!("Connected net '{net_name}' --> rail({rail})"),
                )
            }
            (WireTarget::Net(n1, _), WireTarget::Net(n2, _)) => {
                let Some(a1) = self.find_anchor_pin_for_net(&n1, None) else {
                    return;
                };
                let Some(a2) = self.find_anchor_pin_for_net(&n2, Some(&a1)) else {
                    return;
                };
                let expr = if !n1.starts_with("NET_") {
                    format!("{a1} --[{n1}]--> {a2}")
                } else if !n2.starts_with("NET_") {
                    format!("{a1} --[{n2}]--> {a2}")
                } else {
                    format!("{a1} --> {a2}")
                };
                (expr, None, None, format!("Merged nets '{n1}' + '{n2}'"))
            }
            (WireTarget::Rail(r1, _), WireTarget::Rail(r2, _)) => {
                self.status_msg = format!("Cannot short two power rails ({r1} <-> {r2}) directly");
                return;
            }
        };

        self.push_undo();
        if let Some(doc) = &mut self.doc {
            if let Some(rail) = ensure_rail {
                let is_ref = is_ground_rail_name(&rail);
                doc.rails.entry(rail).or_insert_with(|| RailDef {
                    voltage: None,
                    tolerance: None,
                    max_current: None,
                    reference: is_ref,
                });
            }
            doc.nets.push(expr);
        }
        if let Some((rail_name, pt)) = consumed_rail {
            self.standalone_rails.retain(|sr| {
                !(sr.rail_name == rail_name
                    && (sr.pos.x - pt.x).abs() < 1.0
                    && (sr.pos.y - pt.y).abs() < 1.0)
            });
            if self
                .selected_standalone_rail
                .is_some_and(|id| !self.standalone_rails.iter().any(|r| r.id == id))
            {
                self.selected_standalone_rail = None;
            }
            if self
                .hovered_standalone_rail
                .is_some_and(|id| !self.standalone_rails.iter().any(|r| r.id == id))
            {
                self.hovered_standalone_rail = None;
            }
        }
        self.dirty = true;
        self.recompile_preserving_positions();
        self.status_msg = msg;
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
        self.recompile_preserving_positions();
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
        self.recompile_preserving_positions();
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
            let is_ref = is_ground_rail_name(&rail);
            doc.rails.entry(rail.clone()).or_insert_with(|| RailDef {
                voltage: None,
                tolerance: None,
                max_current: None,
                reference: is_ref,
            });
            doc.nets.push(format!("{pin} --> rail({rail})"));
        }
        self.dirty = true;
        self.recompile_preserving_positions();
        self.status_msg = format!("Connected {pin} --> rail({rail})");
    }

    /// Place a standalone Power/GND rail symbol at a clicked canvas world coordinate.
    pub fn place_standalone_rail(&mut self, rail_name: &str, wx: f64, wy: f64) -> Option<usize> {
        let rail_name = rail_name.trim();
        if rail_name.is_empty() || self.doc.is_none() {
            return None;
        }
        let is_ground = self
            .doc
            .as_ref()
            .and_then(|d| d.rails.get(rail_name))
            .map(|r| r.reference)
            .unwrap_or_else(|| is_ground_rail_name(rail_name));
        self.push_undo();
        if let Some(doc) = &mut self.doc {
            doc.rails
                .entry(rail_name.to_string())
                .or_insert_with(|| RailDef {
                    voltage: None,
                    tolerance: None,
                    max_current: None,
                    reference: is_ground,
                });
        }
        let id = self.next_standalone_rail_id;
        self.next_standalone_rail_id += 1;
        self.standalone_rails.push(StandaloneRail {
            id,
            rail_name: rail_name.to_string(),
            is_ground,
            pos: Point::new(snap_to_grid(wx), snap_to_grid(wy)),
        });
        self.selected_part = None;
        self.selected_net = None;
        self.selected_standalone_rail = Some(id);
        self.dirty = true;
        self.recompile_preserving_positions();
        self.status_msg = format!("Placed standalone rail({rail_name}) · Use [W] Wire to connect");
        Some(id)
    }

    /// Place a new component directly at a clicked canvas world coordinate (`A` mode).
    pub fn place_part_at_world(&mut self, wx: f64, wy: f64) {
        let target_x = snap_to_grid(wx);
        let target_y = snap_to_grid(wy);
        let Some(refdes) = self.add_new_part() else {
            return;
        };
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

    /// Delete currently selected standalone rail, Part, or Net (`Del`).
    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected_standalone_rail {
            if let Some(pos) = self.standalone_rails.iter().position(|sr| sr.id == id) {
                self.push_undo();
                let removed = self.standalone_rails.remove(pos);
                self.selected_standalone_rail = None;
                if self.hovered_standalone_rail == Some(id) {
                    self.hovered_standalone_rail = None;
                }
                if self.dragging_standalone_rail == Some(id) {
                    self.dragging_standalone_rail = None;
                }
                self.dirty = true;
                self.status_msg = format!("Deleted standalone rail({})", removed.rail_name);
                return;
            }
            self.selected_standalone_rail = None;
        }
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
            self.recompile_preserving_positions();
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
        if let Some(sc) = &self.scene {
            let keys: Vec<String> = sc
                .symbols
                .iter()
                .filter(|s| s.refdes == refdes)
                .map(|s| s.override_key().to_string())
                .collect();
            for k in keys {
                self.overrides.remove(&k);
            }
        }
        self.selected_part = None;
        self.selected_unit = None;
        self.dirty = true;
        self.recompile_from_doc();
        self.suggest_next_refdes();
        self.status_msg = format!("Deleted part {refdes}");
    }

    /// Suggest the next free refdes and refresh the wire expression WITHOUT touching
    /// the user's custom value/package fields (used by `add_new_part` so a custom
    /// `val`/`pkg` is not clobbered by the type defaults).
    pub fn suggest_next_refdes_keep_val(&mut self) {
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
        let first_rail = self
            .doc
            .as_ref()
            .and_then(|d| d.rails.keys().next().cloned())
            .unwrap_or_else(|| "GND".to_string());
        self.new_wire_expr = TextEdit::new(format!("{suggested}.1 --> rail({first_rail})"));
    }

    pub fn suggest_next_refdes(&mut self) {
        self.suggest_next_refdes_keep_val();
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
    }

    pub fn add_new_part(&mut self) -> Option<String> {
        let refdes = self.new_part_ref.text.trim().to_string();
        if refdes.is_empty() {
            self.status_msg = "Refdes cannot be empty".to_string();
            return None;
        }
        if self.doc.as_ref().is_some_and(|d| d.parts.contains_key(&refdes)) {
            self.status_msg = format!("Part '{refdes}' already exists");
            return None;
        }
        if self.doc.is_none() {
            self.status_msg = "No document loaded".to_string();
            return None;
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
            let uid = generate_unique_part_uid(doc, &refdes);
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
                    no_connect: Vec::new(),
                    attrs: IndexMap::new(),
                },
            );
        }
        self.dirty = true;
        self.recompile_preserving_positions();
        self.select_part(Some(refdes.clone()));
        self.suggest_next_refdes_keep_val();
        self.status_msg = format!("Added part {refdes}");
        Some(refdes)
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
        self.recompile_preserving_positions();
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
        self.recompile_preserving_positions();
    }

    pub fn add_new_rail(&mut self) {
        let name = self.new_rail_name.text.trim().to_string();
        if name.is_empty() {
            return;
        }
        let volt = self.new_rail_volt.text.trim().to_string();
        let is_ref = is_ground_rail_name(&name);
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
                let matching: Vec<_> =
                    scene.symbols.iter().filter(|s| s.refdes == pin_ref.part).collect();
                let mut found = false;
                for sym in &matching {
                    if let Some(p) = sym.pins.iter().find(|p| p.name == pin_ref.pin) {
                        include(p.tip_pt.x, p.tip_pt.y);
                        found = true;
                    }
                }
                if !found {
                    if let Some(sym) = matching.first() {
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
        if let Some((p, pin)) = target.split_once('.') {
            if self
                .netlist
                .as_ref()
                .is_some_and(|nl| nl.parts.contains_key(p))
            {
                self.focus_pin(p, pin);
                return;
            }
        }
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

    pub fn toggle_fold_unused_pins(&mut self) {
        self.fold_unused_pins = !self.fold_unused_pins;
        self.relayout_only();
        self.status_msg = if self.fold_unused_pins {
            "Folded unused pins".to_string()
        } else {
            "Unfolded unused pins".to_string()
        };
    }

    pub fn toggle_pin_no_connect(&mut self, part: &str, pin: &str) {
        if !self
            .doc
            .as_ref()
            .is_some_and(|doc| doc.parts.contains_key(part))
        {
            return;
        }
        let resolved_pin = self
            .resolved_parts
            .get(part)
            .and_then(|rp| rp.find_pin(pin))
            .cloned();
        self.push_undo();
        let doc = self.doc.as_mut().expect("checked above");
        let part_entry = &mut doc.parts[part];
        let before = part_entry.no_connect.len();
        part_entry
            .no_connect
            .retain(|nc| nc != pin && !resolved_pin.as_ref().is_some_and(|rp| rp.matches(nc)));
        let removed = part_entry.no_connect.len() < before;
        if removed {
            self.status_msg = format!("Cleared no-connect on {part}.{pin}");
        } else {
            part_entry.no_connect.push(pin.to_string());
            self.status_msg = format!("Marked {part}.{pin} as no-connect");
        }
        self.dirty = true;
        self.recompile_preserving_positions();
    }

    pub fn focus_pin(&mut self, part: &str, pin: &str) {
        let mut found: Option<(String, Point)> = None;
        if let Some(scene) = &self.scene {
            for sym in &scene.symbols {
                if sym.refdes != part {
                    continue;
                }
                if let Some(p) = sym
                    .pins
                    .iter()
                    .find(|p| p.name == pin || p.number.as_deref() == Some(pin))
                {
                    found = Some((sym.override_key().to_string(), p.tip_pt));
                    break;
                }
            }
        }
        match found {
            Some((unit_key, pt)) => {
                self.select_part_unit(Some(part.to_string()), Some(unit_key));
                if self.zoom < 0.90 {
                    self.zoom = 0.90;
                }
                self.center_on_world(pt.x, pt.y);
                self.status_msg = format!("Focused pin {part}.{pin}");
            }
            None => {
                self.select_part_unit(Some(part.to_string()), None);
                if let Some(center) = self
                    .scene
                    .as_ref()
                    .and_then(|sc| sc.symbols.iter().find(|sy| sy.refdes == part))
                    .map(|sy| sy.bounds.center())
                {
                    self.center_on_world(center.x, center.y);
                }
                self.status_msg = format!("Pin {part}.{pin} is folded; centered on {part}");
            }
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

    /// Snap to the nearest component pin tip within 14px screen radius (KiCad pin-snap!).
    pub fn hit_test_pin(&self, sx: f32, sy: f32) -> Option<(PinRef, Point)> {
        let scene = self.scene.as_ref()?;
        let max_dist_sq = 14.0_f32 * 14.0_f32;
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

    /// Hit-test standalone Power/GND rail symbols within 18px screen radius.
    pub fn hit_test_standalone_rail(&self, sx: f32, sy: f32) -> Option<usize> {
        let max_dist_sq = 18.0_f32 * 18.0_f32;
        let mut best: Option<(f32, usize)> = None;
        for sr in &self.standalone_rails {
            let [rx, ry] = self.world_to_screen(sr.pos.x, sr.pos.y);
            let d2 = (rx - sx).powi(2) + (ry - sy).powi(2);
            if d2 <= max_dist_sq && best.as_ref().is_none_or(|b| d2 < b.0) {
                best = Some((d2, sr.id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// Snap to the nearest Power/GND rail symbol (standalone or routed) within 16px screen radius.
    pub fn hit_test_rail_symbol(&self, sx: f32, sy: f32) -> Option<(String, Point)> {
        let max_dist_sq = 16.0_f32 * 16.0_f32;
        let mut best: Option<(f32, String, Point)> = None;
        for sr in &self.standalone_rails {
            let [rx, ry] = self.world_to_screen(sr.pos.x, sr.pos.y);
            let d2 = (rx - sx).powi(2) + (ry - sy).powi(2);
            if d2 <= max_dist_sq && best.as_ref().is_none_or(|b| d2 < b.0) {
                best = Some((d2, sr.rail_name.clone(), sr.pos));
            }
        }
        if let Some(scene) = &self.scene {
            for rs in &scene.rail_symbols {
                let [rx, ry] = self.world_to_screen(rs.pos.x, rs.pos.y);
                let d2 = (rx - sx).powi(2) + (ry - sy).powi(2);
                if d2 <= max_dist_sq && best.as_ref().is_none_or(|b| d2 < b.0) {
                    best = Some((d2, rs.rail_name.clone(), rs.pos));
                }
            }
        }
        best.map(|(_, name, pt)| (name, pt))
    }

    /// Hit-test orthogonal wires within 10px screen distance, returning net name + exact projected world point.
    pub fn hit_test_wire_point(&self, sx: f32, sy: f32) -> Option<(String, Point)> {
        let (wx, wy) = self.screen_to_world(sx, sy);
        let tol_world = (10.0 / self.zoom.max(0.1)) as f64;
        let tol_sq = tol_world * tol_world;
        let scene = self.scene.as_ref()?;
        let mut best: Option<(f64, String, Point)> = None;
        for wire in &scene.wires {
            for seg in wire.points.windows(2) {
                let (d2, proj) = closest_point_on_segment(wx, wy, seg[0].x, seg[0].y, seg[1].x, seg[1].y);
                if d2 <= tol_sq && best.as_ref().is_none_or(|b| d2 < b.0) {
                    best = Some((d2, wire.net.clone(), proj));
                }
            }
        }
        best.map(|(_, net, pt)| (net, pt))
    }

    /// Priority KiCad snap for Wire Mode: 1) Pin tip, 2) Power/GND rail symbol, 3) Existing wire (T-junction).
    pub fn hit_test_wire_target(&self, sx: f32, sy: f32) -> Option<WireTarget> {
        if let Some((pin, pt)) = self.hit_test_pin(sx, sy) {
            return Some(WireTarget::Pin(pin, pt));
        }
        if let Some((rail, pt)) = self.hit_test_rail_symbol(sx, sy) {
            return Some(WireTarget::Rail(rail, pt));
        }
        if let Some((net, pt)) = self.hit_test_wire_point(sx, sy) {
            let is_rail = self
                .netlist
                .as_ref()
                .and_then(|nl| nl.nets.get(&net))
                .is_some_and(|n| n.is_rail);
            return Some(if is_rail {
                WireTarget::Rail(net, pt)
            } else {
                WireTarget::Net(net, pt)
            });
        }
        None
    }

    pub fn hit_test_symbol_unit(&self, sx: f32, sy: f32) -> Option<(String, String)> {
        let (wx, wy) = self.screen_to_world(sx, sy);
        let scene = self.scene.as_ref()?;
        for sym in &scene.symbols {
            if wx >= sym.bounds.x - 8.0
                && wx <= sym.bounds.right() + 8.0
                && wy >= sym.bounds.y - 8.0
                && wy <= sym.bounds.bottom() + 8.0
            {
                return Some((sym.refdes.clone(), sym.override_key().to_string()));
            }
        }
        None
    }

    pub fn hit_test_symbol(&self, sx: f32, sy: f32) -> Option<String> {
        self.hit_test_symbol_unit(sx, sy)
            .map(|(r, _)| r)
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

    /// Path of the companion KiCad schematic: `<mao_dir>/kicad/<stem>.kicad_sch`.
    pub fn companion_kicad_sch_path(&self) -> PathBuf {
        let mao_dir = self
            .file_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let stem = self
            .file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_string)
            .or_else(|| self.netlist.as_ref().map(|nl| nl.project.clone()))
            .or_else(|| self.doc.as_ref().map(|d| d.project.clone()))
            .unwrap_or_else(|| "schematic".to_string());
        mao_dir.join("kicad").join(format!("{stem}.kicad_sch"))
    }

    /// Import edits made in the companion KiCad schematic back into the `.mao` document.
    pub fn sync_from_kicad(&mut self) -> Result<bool, String> {
        let sch_path = self.companion_kicad_sch_path();
        if !sch_path.exists() {
            return Ok(false);
        }
        let kicad_content = std::fs::read_to_string(&sch_path)
            .map_err(|e| format!("Failed to read {}: {e}", sch_path.display()))?;
        let existing_doc = self
            .doc
            .clone()
            .ok_or_else(|| "No document loaded".to_string())?;
        let merged = j2e_kicad::import_kicad_sch_sync(&existing_doc, &kicad_content)
            .map_err(|e| format!("KiCad import failed: {e}"))?;
        self.push_undo();
        self.doc = Some(merged);
        self.dirty = true;
        self.recompile_from_doc();
        self.sync_selected_part_form();
        self.last_kicad_mtime = std::fs::metadata(&sch_path)
            .and_then(|m| m.modified())
            .ok();
        self.kicad_sync_status = Some("Synced ← KiCad".to_string());
        self.status_msg = format!("Synced from KiCad: {}", sch_path.display());
        Ok(true)
    }

    /// Poll for external changes to the `.mao` file or the companion KiCad schematic.
    pub fn poll_external_changes(&mut self) -> bool {
        if self.dirty {
            return false;
        }
        let current_mtime = std::fs::metadata(&self.file_path)
            .and_then(|m| m.modified())
            .ok();
        if current_mtime.is_some() && current_mtime != self.last_mtime {
            self.reload_from_disk();
            self.status_msg = format!("Auto-reloaded (#{})", self.reload_count);
            return true;
        }
        if self.live_kicad_sync {
            let sch_path = self.companion_kicad_sch_path();
            if sch_path.exists() {
                if let Ok(mtime) = std::fs::metadata(&sch_path).and_then(|m| m.modified()) {
                    if self.last_kicad_mtime.is_none_or(|prev| mtime > prev) {
                        match self.sync_from_kicad() {
                            Ok(true) => return true,
                            Ok(false) => {}
                            Err(e) => {
                                self.kicad_sync_status = Some("KiCad Sync Err".to_string());
                                self.status_msg = format!("KiCad sync error: {e}");
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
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

        // 6. Save to temp file and verify ZERO-XY invariant + stable UIDs + NO sidecar JSON
        let tmp_path = std::env::temp_dir().join("j2e_zero_xy_test.mao");
        let sidecar_path = tmp_path.with_file_name("j2e_zero_xy_test.j2e-layout.json");
        let _ = std::fs::remove_file(&sidecar_path);
        st.file_path = tmp_path.clone();
        st.save_to_disk();
        let saved = std::fs::read_to_string(&tmp_path).expect("saved .mao");
        assert!(!sidecar_path.exists(), "NO .j2e-layout.json sidecar should be created");
        assert!(st.overrides.is_empty(), "ephemeral overrides should be cleared after save");

        // Reload in a fresh StudioState and confirm deterministic layout (empty overrides)
        let reloaded = StudioState::load(tmp_path.clone());
        assert!(reloaded.overrides.is_empty(), "reloaded state must start with empty overrides");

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

    #[test]
    fn wire_posture_flip_and_tool_reset_clean_state() {
        let mut st = load_led_state();
        assert!(st.wire_hv_first);
        st.toggle_wire_posture();
        assert!(!st.wire_hv_first);
        st.toggle_wire_posture();
        assert!(st.wire_hv_first);

        st.dragging_part = Some("R1".to_string());
        st.drag_undo_pushed = true;
        st.pan_active = true;
        st.wire_started_this_press = true;
        st.set_tool(CanvasTool::Select);
        assert!(st.dragging_part.is_none());
        assert!(!st.drag_undo_pushed);
        assert!(!st.pan_active);
        assert!(!st.wire_started_this_press);
    }

    #[test]
    fn kicad_wire_t_junction_rail_waypoints_and_duplicate_guard() {
        let mut st = load_led_state();
        // Place a new resistor R2
        st.new_part_type = "res";
        st.suggest_next_refdes();
        let r2 = st.new_part_ref.text.clone();
        st.add_new_part();

        // 1. Tap R2.1 onto existing named net LED_ANODE (T-junction)
        let before_nets = st.doc.as_ref().unwrap().nets.len();
        st.connect_wire_targets(
            WireTarget::Pin(PinRef { part: r2.clone(), pin: "1".to_string() }, Point::new(0.0, 0.0)),
            WireTarget::Net("LED_ANODE".to_string(), Point::new(100.0, 100.0)),
        );
        assert_eq!(st.doc.as_ref().unwrap().nets.len(), before_nets + 1);
        assert!(st.netlist.as_ref().unwrap().nets["LED_ANODE"]
            .pins
            .iter()
            .any(|p| p.part == r2 && p.pin == "1"));

        // 2. Duplicate connection onto LED_ANODE is safely ignored
        let count_after_tap = st.doc.as_ref().unwrap().nets.len();
        st.connect_wire_targets(
            WireTarget::Pin(PinRef { part: r2.clone(), pin: "1".to_string() }, Point::new(0.0, 0.0)),
            WireTarget::Net("LED_ANODE".to_string(), Point::new(100.0, 100.0)),
        );
        assert_eq!(st.doc.as_ref().unwrap().nets.len(), count_after_tap);

        // 3. Connect R2.2 directly to GND rail symbol
        st.connect_wire_targets(
            WireTarget::Pin(PinRef { part: r2.clone(), pin: "2".to_string() }, Point::new(0.0, 0.0)),
            WireTarget::Rail("GND".to_string(), Point::new(50.0, 50.0)),
        );
        assert!(st.doc.as_ref().unwrap().nets.iter().any(|n| n.contains(&format!("{r2}.2 --> rail(GND)"))));

        // 4. Waypoints push & pop
        st.wire_start = Some(WireTarget::Pin(PinRef { part: r2, pin: "1".to_string() }, Point::new(0.0, 0.0)));
        st.push_wire_waypoint(Point::new(120.0, 72.0));
        assert_eq!(st.wire_waypoints.len(), 2); // elbow + corner
        st.pop_wire_waypoint();
        assert_eq!(st.wire_waypoints.len(), 1);
        st.cancel_wire();
        assert!(st.wire_start.is_none());
        assert!(st.wire_waypoints.is_empty());
    }

    fn symbol_center(st: &StudioState, refdes: &str) -> Point {
        st.scene
            .as_ref()
            .unwrap()
            .symbols
            .iter()
            .find(|s| s.refdes == refdes)
            .unwrap()
            .bounds
            .center()
    }

    #[test]
    fn copy_paste_and_duplicate_preserve_zero_xy_and_unique_uids() {
        let mut st = load_led_state();
        let r1_orig = symbol_center(&st, "R1");
        let d1_orig = symbol_center(&st, "D1");

        st.select_part(Some("R1".to_string()));
        st.rotate_selected_part();
        assert_eq!(st.overrides["R1"].rotation_steps, 1);

        assert!(st.copy_selected_part());
        assert_eq!(st.paste_count, 0);

        let r2 = st.paste_part(None).expect("paste R2");
        assert_eq!(r2, "R2");
        assert_eq!(st.paste_count, 1);
        assert_eq!(st.overrides["R2"].rotation_steps, 1);
        let doc = st.doc.as_ref().unwrap();
        assert!(doc.parts["R2"].uid.is_some());
        assert_ne!(doc.parts["R2"].uid, doc.parts["R1"].uid);
        assert_eq!(doc.parts["R2"].val, doc.parts["R1"].val);
        assert_eq!(doc.parts["R2"].pkg, doc.parts["R1"].pkg);
        assert_eq!(doc.parts["R2"].pins, doc.parts["R1"].pins);
        assert!((symbol_center(&st, "R1").x - r1_orig.x).abs() < 1e-3);
        assert!((symbol_center(&st, "D1").x - d1_orig.x).abs() < 1e-3);

        let r3 = st.paste_part(Some((408.0, 240.0))).expect("paste R3");
        assert_eq!(r3, "R3");
        let r3_c = symbol_center(&st, "R3");
        assert!((r3_c.x - 408.0).abs() <= GRID_STEP * 0.5 + 1e-3);
        assert!((r3_c.y - 240.0).abs() <= GRID_STEP * 0.5 + 1e-3);
        let doc = st.doc.as_ref().unwrap();
        assert_ne!(doc.parts["R3"].uid, doc.parts["R1"].uid);
        assert_ne!(doc.parts["R3"].uid, doc.parts["R2"].uid);

        st.select_part(Some("D1".to_string()));
        let d2 = st.duplicate_selected_part().expect("duplicate D1");
        assert_eq!(d2, "D2");
        assert_eq!(st.paste_count, 1);
        assert_ne!(st.doc.as_ref().unwrap().parts["D2"].uid, st.doc.as_ref().unwrap().parts["D1"].uid);

        // Save and verify Zero-XY invariant (no sidecar JSON)
        let tmp_path = std::env::temp_dir().join("j2e_copy_paste_zero_xy_test.mao");
        let sidecar_path = tmp_path.with_file_name("j2e_copy_paste_zero_xy_test.j2e-layout.json");
        let _ = std::fs::remove_file(&sidecar_path);
        st.file_path = tmp_path.clone();
        st.save_to_disk();
        assert!(!sidecar_path.exists(), "NO .j2e-layout.json sidecar should be created");
        let saved = std::fs::read_to_string(&tmp_path).expect("saved .mao");
        assert!(saved.contains("uid:"));
        assert!(!saved.contains("dx:"));
        assert!(!saved.contains("dy:"));
        assert!(!saved.contains("rotation_steps:"));
        let _ = std::fs::remove_file(&tmp_path);
        let _ = std::fs::remove_file(&sidecar_path);

        // switch_file resets paste_count
        let led_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/01_led_blink.mao");
        st.switch_file(led_path);
        assert_eq!(st.paste_count, 0);
    }

    #[test]
    fn place_part_duplicate_refdes_does_not_teleport_existing_part() {
        let mut st = load_led_state();
        let r1_orig = symbol_center(&st, "R1");
        let d1_orig = symbol_center(&st, "D1");
        assert!(!st.dirty);
        assert!(st.undo_stack.is_empty());

        st.new_part_ref = TextEdit::new("R1");
        st.place_part_at_world(600.0, 400.0);
        assert!(!st.overrides.contains_key("R1"));
        assert!(!st.dirty);
        assert!(st.undo_stack.is_empty());
        assert!((symbol_center(&st, "R1").x - r1_orig.x).abs() < 1e-3);
        assert!((symbol_center(&st, "R1").y - r1_orig.y).abs() < 1e-3);

        st.new_part_type = "res";
        st.suggest_next_refdes();
        st.new_part_val = TextEdit::new("4.7k");
        st.new_part_pkg = TextEdit::new("0603");
        st.place_part_at_world(480.0, 240.0);
        assert_eq!(st.doc.as_ref().unwrap().parts["R2"].val.as_deref(), Some("4.7k"));
        assert_eq!(st.doc.as_ref().unwrap().parts["R2"].pkg.as_deref(), Some("0603"));
        assert_eq!(st.new_part_ref.text, "R3");
        assert_eq!(st.new_part_val.text, "4.7k");
        assert_eq!(st.new_part_pkg.text, "0603");
        assert!((symbol_center(&st, "R1").x - r1_orig.x).abs() < 1e-3);
        assert!((symbol_center(&st, "D1").x - d1_orig.x).abs() < 1e-3);
    }

    #[test]
    fn wire_connect_and_dsl_preserve_existing_part_positions() {
        let mut st = load_led_state();
        st.new_part_type = "res";
        st.suggest_next_refdes();
        st.add_new_part();
        st.add_new_part();

        let r1_c = symbol_center(&st, "R1");
        let d1_c = symbol_center(&st, "D1");
        let r2_c = symbol_center(&st, "R2");
        let r3_c = symbol_center(&st, "R3");

        st.new_wire_expr = TextEdit::new("R2.1 --[SIG_A]--> R3.1");
        st.add_new_wire();
        st.active_label_edit = TextEdit::new("SIG_B");
        st.attach_label_to_pin(PinRef { part: "R2".into(), pin: "2".into() });
        st.active_label_edit = TextEdit::new("SIG_C");
        st.rename_net_label("SIG_A");
        st.active_power_rail = "GND".to_string();
        st.attach_power_to_pin(PinRef { part: "R3".into(), pin: "2".into() });
        st.selected_part = None;
        st.selected_net = Some("SIG_C".to_string());
        st.delete_selected();
        let last_idx = st.doc.as_ref().unwrap().nets.len() - 1;
        st.delete_wire_at(last_idx);

        for (name, orig) in [("R1", r1_c), ("D1", d1_c), ("R2", r2_c), ("R3", r3_c)] {
            let now = symbol_center(&st, name);
            assert!((now.x - orig.x).abs() < 1e-3 && (now.y - orig.y).abs() < 1e-3, "{name} jumped");
        }
    }

    #[test]
    fn refresh_layout_clears_overrides_refits_and_avoids_noop_dirty() {
        let mut st = load_led_state();
        assert!(!st.dirty);
        assert!(st.undo_stack.is_empty());
        assert!(st.overrides.is_empty());

        st.wire_start = Some(WireTarget::Pin(
            PinRef { part: "R1".into(), pin: "1".into() },
            Point::new(0.0, 0.0),
        ));
        st.dragging_part = Some("R1".to_string());
        st.drag_undo_pushed = true;

        st.refresh_layout();
        assert!(!st.dirty);
        assert!(st.undo_stack.is_empty());
        assert!(st.wire_start.is_none());
        assert!(st.dragging_part.is_none());
        assert!(!st.drag_undo_pushed);

        st.select_part(Some("R1".to_string()));
        st.rotate_selected_part();
        st.dirty = false;
        let undo_len = st.undo_stack.len();

        st.refresh_layout();
        assert!(st.overrides.is_empty());
        assert!(st.dirty);
        assert_eq!(st.undo_stack.len(), undo_len + 1);

        st.undo();
        assert_eq!(st.overrides.get("R1").map(|o| o.rotation_steps), Some(1));
    }

    #[test]
    fn standalone_rail_place_copy_paste_wire_and_strict_zero_xy() {
        let mut st = load_led_state();

        // 1. Place standalone GND and VCC_3V3 on empty canvas
        let gnd_id = st.place_standalone_rail("GND", 240.0, 168.0).expect("place GND");
        let vcc_id = st.place_standalone_rail("VCC_3V3", 312.0, 120.0).expect("place VCC_3V3");
        assert_eq!(st.standalone_rails.len(), 2);
        assert!(st.doc.as_ref().unwrap().rails.contains_key("GND"));
        assert!(st.doc.as_ref().unwrap().rails["GND"].reference);
        assert!(st.doc.as_ref().unwrap().rails.contains_key("VCC_3V3"));
        assert!(!st.doc.as_ref().unwrap().rails["VCC_3V3"].reference);
        assert_eq!(st.selected_standalone_rail, Some(vcc_id));

        // 2a. Copy selected standalone rail & paste at (360.0, 240.0)
        assert!(st.copy_selected());
        let pasted_name = st.paste_part(Some((360.0, 240.0))).expect("paste standalone rail");
        assert_eq!(pasted_name, "VCC_3V3");
        assert_eq!(st.standalone_rails.len(), 3);
        let pasted_rail = st.standalone_rails.last().unwrap().clone();
        assert_eq!(pasted_rail.rail_name, "VCC_3V3");
        assert_eq!(pasted_rail.pos, Point::new(360.0, 240.0));

        // 2b. Select an attached rail net & copy/paste into standalone rail
        st.selected_standalone_rail = None;
        st.selected_part = None;
        st.selected_net = Some("GND".to_string());
        assert!(st.copy_selected());
        let pasted_gnd = st.paste_part(Some((432.0, 288.0))).expect("paste attached GND rail");
        assert_eq!(pasted_gnd, "GND");
        assert_eq!(st.standalone_rails.len(), 4);

        // 3. Wire an unconnected pin to the standalone GND rail -> consumes standalone anchor
        st.new_part_type = "res";
        st.suggest_next_refdes();
        let r2 = st.new_part_ref.text.clone();
        st.add_new_part();
        let gnd_pos = st
            .standalone_rails
            .iter()
            .find(|r| r.id == gnd_id)
            .unwrap()
            .pos;
        st.connect_wire_targets(
            WireTarget::Pin(PinRef { part: r2.clone(), pin: "2".to_string() }, Point::new(0.0, 0.0)),
            WireTarget::Rail("GND".to_string(), gnd_pos),
        );
        assert!(st
            .doc
            .as_ref()
            .unwrap()
            .nets
            .iter()
            .any(|n| n.contains(&format!("{r2}.2 --> rail(GND)"))));
        assert!(!st.standalone_rails.iter().any(|r| r.id == gnd_id));
        assert_eq!(st.standalone_rails.len(), 3);

        // 4. Undo/Redo restores standalone rails properly
        st.undo();
        assert!(st.standalone_rails.iter().any(|r| r.id == gnd_id));
        assert_eq!(st.standalone_rails.len(), 4);
        st.redo();
        assert!(!st.standalone_rails.iter().any(|r| r.id == gnd_id));
        assert_eq!(st.standalone_rails.len(), 3);

        // 5. Save to temp .mao -> strict Zero-XY in .mao, NO sidecar JSON, semantic rails preserved in doc.rails
        let tmp_path = std::env::temp_dir().join("j2e_standalone_rail_zero_xy_test.mao");
        let sidecar_path = tmp_path.with_file_name("j2e_standalone_rail_zero_xy_test.j2e-layout.json");
        let _ = std::fs::remove_file(&sidecar_path);
        st.file_path = tmp_path.clone();
        st.save_to_disk();
        assert!(tmp_path.exists(), "saved .mao should exist");
        assert!(!sidecar_path.exists(), "NO .j2e-layout.json sidecar should be created");
        let saved = std::fs::read_to_string(&tmp_path).expect("saved .mao");
        assert!(!saved.contains("dx:"));
        assert!(!saved.contains("dy:"));
        assert!(!saved.contains("x:"));
        assert!(!saved.contains("y:"));
        assert!(!saved.contains("standalone_rails"));
        assert!(st.doc.as_ref().unwrap().rails.contains_key("VCC_3V3"));
        assert!(saved.contains("VCC_3V3"));

        let reloaded = StudioState::load(tmp_path.clone());
        assert!(reloaded.overrides.is_empty());
        assert!(reloaded.standalone_rails.is_empty());
        assert!(reloaded.doc.as_ref().unwrap().rails.contains_key("VCC_3V3"));

        let _ = std::fs::remove_file(&tmp_path);
        let _ = std::fs::remove_file(&sidecar_path);
    }

    #[test]
    fn toggle_pin_no_connect_updates_doc_layout_focus_fold_and_zero_xy() {
        let mut pins: Vec<String> = vec!["VDD".into(), "GND".into()];
        for i in 0..30 {
            pins.push(format!("PA{i}"));
        }
        let pins_yaml = pins
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let mao = format!(
            r#"mao: "0.1"
project: "Studio_FullPin_NC_Test"
rails:
  VCC_3V3: {{ voltage: "3.3V" }}
  GND: {{ reference: true }}
parts:
  U1:
    type: "ic"
    role: "MCU"
    pins: [{pins_yaml}]
  R1:
    type: "res"
    val: "10k"
    pins: ["1", "2"]
nets:
  - rail(VCC_3V3) --> U1.VDD
  - U1.GND --> rail(GND)
  - U1.PA0 --> R1.1
  - R1.2 --> rail(GND)
"#
        );

        let tmp_path = std::env::temp_dir().join("j2e_studio_full_pin_nc_test.mao");
        std::fs::write(&tmp_path, mao).expect("write temp mao");

        let mut st = StudioState::load(tmp_path.clone());
        assert!(!st.fold_unused_pins);
        let u1_units: Vec<_> = st
            .scene
            .as_ref()
            .unwrap()
            .symbols
            .iter()
            .filter(|s| s.refdes == "U1")
            .collect();
        assert!(u1_units.len() >= 2, "32-pin IC should auto-bank into U1A, U1B...");
        let total_u1_pins: usize = u1_units.iter().map(|s| s.pins.len()).sum();
        assert_eq!(total_u1_pins, 32, "100% of pins must be visible by default");

        let u1a_c = u1_units[0].bounds.center();
        let u1b_c = u1_units[1].bounds.center();

        st.toggle_pin_no_connect("U1", "PA1");
        assert!(st.dirty);
        assert_eq!(st.doc.as_ref().unwrap().parts["U1"].no_connect, vec!["PA1"]);
        let pa1_nc = st
            .scene
            .as_ref()
            .unwrap()
            .symbols
            .iter()
            .filter(|s| s.refdes == "U1")
            .flat_map(|s| s.pins.iter())
            .find(|p| p.name == "PA1")
            .unwrap()
            .is_no_connect;
        assert!(pa1_nc);

        let u1_units_after: Vec<_> = st
            .scene
            .as_ref()
            .unwrap()
            .symbols
            .iter()
            .filter(|s| s.refdes == "U1")
            .collect();
        assert!((u1_units_after[0].bounds.center().x - u1a_c.x).abs() < 1e-3);
        assert!((u1_units_after[1].bounds.center().x - u1b_c.x).abs() < 1e-3);

        st.undo();
        assert!(st.doc.as_ref().unwrap().parts["U1"].no_connect.is_empty());
        st.redo();
        assert_eq!(st.doc.as_ref().unwrap().parts["U1"].no_connect, vec!["PA1"]);
        st.toggle_pin_no_connect("U1", "PA1");
        assert!(st.doc.as_ref().unwrap().parts["U1"].no_connect.is_empty());

        st.toggle_fold_unused_pins();
        assert!(st.fold_unused_pins);
        let folded_count: usize = st
            .scene
            .as_ref()
            .unwrap()
            .symbols
            .iter()
            .filter(|s| s.refdes == "U1")
            .map(|s| s.pins.len())
            .sum();
        assert!(folded_count < 32);
        st.toggle_fold_unused_pins();
        assert!(!st.fold_unused_pins);

        st.focus_pin("U1", "PA25");
        assert_eq!(st.selected_part.as_deref(), Some("U1"));
        assert!(st.selected_unit.is_some());

        st.toggle_pin_no_connect("U1", "PA1");
        st.save_to_disk();
        let saved = std::fs::read_to_string(&tmp_path).expect("read saved mao");
        assert!(saved.contains("no_connect:"));
        assert!(!saved.contains("dx:"));
        assert!(!saved.contains("dy:"));
        assert!(!saved.contains("x:"));
        assert!(!saved.contains("y:"));
        let _ = std::fs::remove_file(&tmp_path);
    }

    #[test]
    fn comment_preserving_save_and_live_kicad_companion_sync() {
        let dir = std::env::temp_dir().join(format!(
            "j2e_studio_kicad_sync_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let mao = r#"# Header comment
mao: "0.1"
project: "KiCadSyncTest"
rails:
  GND: { reference: true }
# Parts comment
parts:
  R1:
    type: "res"
    val: "10k"
    role: "Pull-up"
    pins: ["1", "2"]
constraints:
  - type: decouple
    target: R1
    params:
      max_distance: 2mm
nets:
  - R1.1 --> rail(GND)
"#;
        let mao_path = dir.join("kicadsynctest.mao");
        std::fs::write(&mao_path, mao).expect("write temp mao");

        let mut st = StudioState::load(mao_path.clone());
        assert!(st.doc.is_some());
        assert!(st.live_kicad_sync);
        assert!(st.last_saved_mao_raw.as_deref().is_some_and(|raw| raw.contains("# Header comment")));

        st.save_to_disk();

        let kicad_dir = dir.join("kicad");
        let sch_path = kicad_dir.join("kicadsynctest.kicad_sch");
        assert!(sch_path.exists(), "companion .kicad_sch should exist at {sch_path:?}");
        assert!(kicad_dir.join("kicadsynctest.kicad_pro").exists(), ".kicad_pro should exist");
        assert!(kicad_dir.join("sym-lib-table").exists(), "sym-lib-table should exist");
        assert!(kicad_dir.join("fp-lib-table").exists(), "fp-lib-table should exist");
        assert_eq!(st.kicad_sync_status.as_deref(), Some("KiCad Synced ✓"));
        assert!(st.last_kicad_mtime.is_some());

        let saved = std::fs::read_to_string(&mao_path).expect("read saved mao");
        assert!(saved.contains("# Header comment"), "header comment must be preserved");
        assert!(saved.contains("# Parts comment"), "parts comment must be preserved");
        assert!(!saved.contains("dx:"), "Zero-XY invariant violated: found dx");
        assert!(!saved.contains("dy:"), "Zero-XY invariant violated: found dy");
        assert!(!saved.contains("x:"), "Zero-XY invariant violated: found x");
        assert!(!saved.contains("y:"), "Zero-XY invariant violated: found y");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reverse_sync_from_kicad_preserves_role_constraints_and_comments() {
        let dir = std::env::temp_dir().join(format!(
            "j2e_studio_kicad_reverse_sync_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let mao = r#"# Header comment
mao: "0.1"
project: "KiCadReverseSyncTest"
rails:
  GND: { reference: true }
# Parts comment
parts:
  R1:
    type: "res"
    val: "10k"
    role: "Pull-up"
    pins: ["1", "2"]
constraints:
  - type: decouple
    target: R1
    params:
      max_distance: 2mm
nets:
  - R1.1 --> rail(GND)
"#;
        let mao_path = dir.join("kicadreversesynctest.mao");
        std::fs::write(&mao_path, mao).expect("write temp mao");

        let mut st = StudioState::load(mao_path.clone());
        st.save_to_disk();
        assert_eq!(st.kicad_sync_status.as_deref(), Some("KiCad Synced ✓"));

        let sch_path = dir.join("kicad").join("kicadreversesynctest.kicad_sch");
        let sch = std::fs::read_to_string(&sch_path).expect("read generated kicad_sch");
        assert!(
            sch.contains("(property \"Value\" \"10k\""),
            "generated .kicad_sch should contain R1 Value 10k"
        );
        let modified = sch.replace("(property \"Value\" \"10k\"", "(property \"Value\" \"4.7k\"");
        assert_ne!(modified, sch, "Value edit must change the .kicad_sch");
        std::fs::write(&sch_path, &modified).expect("write modified kicad_sch");

        let synced = st.sync_from_kicad().expect("sync_from_kicad should succeed");
        assert!(synced);
        assert!(st.dirty);
        assert_eq!(st.kicad_sync_status.as_deref(), Some("Synced ← KiCad"));

        let doc = st.doc.as_ref().unwrap();
        assert_eq!(doc.parts["R1"].val.as_deref(), Some("4.7k"));
        assert_eq!(doc.parts["R1"].role.as_deref(), Some("Pull-up"));
        assert_eq!(doc.constraints[0].target, "R1");

        st.save_to_disk();
        let saved = std::fs::read_to_string(&mao_path).expect("read saved mao");
        assert!(saved.contains("# Header comment"), "header comment must survive round-trip");
        assert!(saved.contains("# Parts comment"), "parts comment must survive round-trip");
        assert!(saved.contains("4.7k"), "synced value must be persisted");
        assert!(saved.contains("Pull-up"), "role must be preserved");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
