use std::collections::HashMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use j2e_core::ast::{PartDef, PinInfo};
use j2e_core::netlist::Netlist;

use crate::defaults::resolve_smart_default;
use crate::kicad_sym::{discover_kicad_symbol_dirs, load_kicad_symbol};
use crate::mao_part::load_mao_part_file;
use crate::model::ResolvedPart;

/// Multi-source component resolver (`local:`, `kicad:`, `mpn:`, Smart Passive Defaults).
#[derive(Debug, Clone)]
pub struct PartResolver {
    pub kicad_symbol_dirs: Vec<PathBuf>,
    pub part_dirs: Vec<PathBuf>,
}

impl Default for PartResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl PartResolver {
    pub fn new() -> Self {
        Self {
            kicad_symbol_dirs: discover_kicad_symbol_dirs(),
            part_dirs: Vec::new(),
        }
    }

    /// Build a resolver rooted at the directory of a `.mao` file (`<dir>`, `<dir>/parts`, `<dir>/../parts`).
    pub fn for_mao_path(mao_path: &Path) -> Self {
        let mut resolver = Self::new();
        if let Some(dir) = mao_path.parent() {
            let candidates = [
                dir.to_path_buf(),
                dir.join("parts"),
                dir.join("mocks").join("parts"),
            ];
            for c in candidates {
                if c.is_dir() && !resolver.part_dirs.contains(&c) {
                    resolver.part_dirs.push(c);
                }
            }
            if let Some(parent) = dir.parent() {
                let p_parts = parent.join("parts");
                if p_parts.is_dir() && !resolver.part_dirs.contains(&p_parts) {
                    resolver.part_dirs.push(p_parts);
                }
            }
        }
        resolver
    }

    pub fn add_part_dir(&mut self, dir: impl Into<PathBuf>) {
        let p = dir.into();
        if !self.part_dirs.contains(&p) {
            self.part_dirs.push(p);
        }
    }

    pub fn add_kicad_dir(&mut self, dir: impl Into<PathBuf>) {
        let p = dir.into();
        if !self.kicad_symbol_dirs.contains(&p) {
            self.kicad_symbol_dirs.push(p);
        }
    }

    /// Resolve a `PartDef` by `lib:` URI or Smart Passive Default fallback.
    pub fn resolve_part(&self, refdes: &str, part: &PartDef) -> Option<ResolvedPart> {
        let Some(uri) = part.lib.as_deref() else {
            return resolve_smart_default(refdes, part);
        };

        if let Some(name) = uri.strip_prefix("local:") {
            let file_name = if name.ends_with(".mao.part") {
                name.to_string()
            } else {
                format!("{name}.mao.part")
            };
            for dir in &self.part_dirs {
                let path = dir.join(&file_name);
                if path.is_file() {
                    if let Ok(resolved) = load_mao_part_file(&path) {
                        return Some(resolved);
                    }
                }
            }
            return None;
        }

        if let Some(rest) = uri.strip_prefix("kicad:") {
            if let Some((lib_name, sym_name)) = rest.split_once(':') {
                if let Ok(resolved) = load_kicad_symbol(lib_name, sym_name, &self.kicad_symbol_dirs)
                {
                    return Some(resolved);
                }
                // Fallback for standard `kicad:Device:*` passives when KiCad isn't installed locally.
                if lib_name == "Device" {
                    let mut synth = part.clone();
                    synth.part_type = match sym_name {
                        "R" => Some("res".to_string()),
                        "C" => Some("cap".to_string()),
                        "L" => Some("ind".to_string()),
                        "D" => Some("diode".to_string()),
                        "LED" => Some("led".to_string()),
                        "Q_NMOS_GSD" => Some("nfet".to_string()),
                        "Q_PMOS_GSD" => Some("pfet".to_string()),
                        _ => synth.part_type,
                    };
                    return resolve_smart_default(refdes, &synth);
                }
            }
            return None;
        }

        if let Some(mpn_query) = uri.strip_prefix("mpn:") {
            for dir in &self.part_dirs {
                let Ok(entries) = std::fs::read_dir(dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.to_str().is_some_and(|s| s.ends_with(".mao.part")) {
                        if let Ok(resolved) = load_mao_part_file(&path) {
                            if resolved
                                .mpn
                                .as_deref()
                                .is_some_and(|m| m.eq_ignore_ascii_case(mpn_query))
                            {
                                return Some(resolved);
                            }
                        }
                    }
                }
            }
            return None;
        }

        None
    }

    /// Resolve all resolvable parts in a `Netlist` keyed by `refdes`.
    pub fn resolve_netlist_parts(&self, netlist: &Netlist) -> HashMap<String, ResolvedPart> {
        let mut out = HashMap::new();
        for (refdes, part) in &netlist.parts {
            if let Some(resolved) = self.resolve_part(refdes, part) {
                out.insert(refdes.clone(), resolved);
            }
        }
        out
    }

    /// Build a pin catalog (`refdes -> Vec<PinInfo>`) ready for `j2e_core::run_erc_with_catalog`.
    pub fn build_erc_catalog(&self, netlist: &Netlist) -> IndexMap<String, Vec<PinInfo>> {
        let mut catalog = IndexMap::new();
        for (refdes, part) in &netlist.parts {
            if let Some(resolved) = self.resolve_part(refdes, part) {
                catalog.insert(refdes.clone(), resolved.to_erc_pin_infos());
            }
        }
        catalog
    }
}
