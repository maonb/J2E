pub mod export;
pub mod import;
pub mod sexpr;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use j2e_core::ast::MaoDocument;
use j2e_core::netlist::Netlist;

pub use export::{
    export_kicad_sch_str, export_kicad_sch_str_with_options, sync_kicad_companion_project,
    CompanionSyncResult, KiCadExportOptions,
};
pub use import::{
    import_kicad_sch_str, import_kicad_sch_sync, serialize_mao,
    serialize_mao_preserving_comments,
};
pub use sexpr::{parse_sexpr, KicadError, SExpr};

fn extract_child_sheetfiles(input: &str) -> Vec<String> {
    let Ok(root) = parse_sexpr(input) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for sheet in root.children_by_tag("sheet") {
        for prop in sheet.children_by_tag("property") {
            if let Some(items) = prop.as_list() {
                if items.get(1).and_then(|n| n.as_str()) == Some("Sheetfile") {
                    if let Some(sf) = items.get(2).and_then(|n| n.as_str()) {
                        if !sf.is_empty() && !files.contains(&sf.to_string()) {
                            files.push(sf.to_string());
                        }
                    }
                }
            }
        }
    }
    files
}

fn import_recursive(
    path: &Path,
    project_name: Option<&str>,
    visited: &mut HashSet<PathBuf>,
) -> Result<MaoDocument, KicadError> {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    visited.insert(canonical);

    let content = std::fs::read_to_string(path)?;
    let fallback_name = path.file_stem().and_then(|s| s.to_str());
    let mut doc = import_kicad_sch_str(&content, project_name.or(fallback_name))?;

    let child_files = extract_child_sheetfiles(&content);
    if !child_files.is_empty() {
        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        for sf in child_files {
            let child_path = base_dir.join(&sf);
            if !child_path.exists() {
                continue;
            }
            let child_canon =
                std::fs::canonicalize(&child_path).unwrap_or_else(|_| child_path.clone());
            if visited.contains(&child_canon) {
                continue;
            }
            let child_doc = import_recursive(&child_path, None, visited)?;
            for (rname, rdef) in child_doc.rails {
                doc.rails.entry(rname).or_insert(rdef);
            }
            for (pname, pdef) in child_doc.parts {
                doc.parts
                    .entry(pname)
                    .and_modify(|existing| {
                        for pin in &pdef.pins {
                            if !existing.pins.contains(pin) {
                                existing.pins.push(pin.clone());
                            }
                        }
                    })
                    .or_insert(pdef);
            }
            doc.nets.extend(child_doc.nets);
        }
        doc.description = Some(format!(
            "Imported multi-sheet KiCad schematic ({} total parts)",
            doc.parts.len()
        ));
    }

    Ok(doc)
}

/// Read a KiCad `.kicad_sch` file (automatically following hierarchical child sheets) into a `MaoDocument`.
pub fn import_kicad_sch_file(
    path: &Path,
    project_name: Option<&str>,
) -> Result<MaoDocument, KicadError> {
    let mut visited = HashSet::new();
    import_recursive(path, project_name, &mut visited)
}

/// Export a compiled `Netlist` to a `.kicad_sch` file on disk.
pub fn export_kicad_sch_file(netlist: &Netlist, path: &Path) -> Result<(), KicadError> {
    let content = export_kicad_sch_str(netlist)?;
    std::fs::write(path, content)?;
    Ok(())
}
