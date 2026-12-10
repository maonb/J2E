use std::collections::HashMap;
use std::path::{Path, PathBuf};

use j2e_kicad::sexpr::SExpr;
use j2e_kicad::{
    export_kicad_sch_str_with_options, import_kicad_sch_sync, parse_sexpr,
    serialize_mao_preserving_comments, sync_kicad_companion_project, KiCadExportOptions,
};
use j2e_parts::PartResolver;
use j2e_sch_layout::{layout_schematic_with_options, LayoutOptions};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "j2e_roundtrip_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("failed to create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn uid_matched_roundtrip_sync_preserves_semantics_and_applies_kicad_edits() {
    let guard = TempDirGuard::new("uid_matched");
    let parts_dir = guard.path.join("parts");
    std::fs::create_dir_all(&parts_dir).expect("create parts dir");

    let part_content = r#"
mao_part: "0.1"
name: "dual_opamp"
units:
  1:
    title: "OpAmp A"
    power_in:
      - { num: "8", name: "VCC" }
    power_gnd:
      - { num: "4", name: "GND" }
    inputs:
      - { num: "3", name: "IN1P" }
    outputs:
      - { num: "1", name: "OUT1" }
  2:
    title: "OpAmp B"
    inputs:
      - { num: "5", name: "IN2P" }
    outputs:
      - { num: "7", name: "OUT2" }
    nc:
      - { num: "9", name: "NC_AUX" }
"#;
    std::fs::write(parts_dir.join("dual_opamp.mao.part"), part_content)
        .expect("write part file");

    let mao_content = r#"
# header comment
mao: "0.1"
project: "test_sync"

# parts comment
parts:
  U1:
    uid: "11111111-1111-4111-8111-111111111101"
    type: "ic"
    lib: "local:dual_opamp"
    role: "Analog_Frontend"
    no_connect:
      - "NC_AUX"
  R1:
    uid: "11111111-1111-4111-8111-111111111102"
    type: "res"
    val: "10k"
    pkg: "0402"
    role: "Feedback_Resistor"
  R2:
    uid: "11111111-1111-4111-8111-111111111103"
    type: "res"
    val: "20k"
    pkg: "0402"
    role: "Bias_Resistor"

rails:
  VCC_3V3:
    voltage: "3.3V"
  GND:
    reference: true

nets:
  - "U1.OUT1 --[FB_NODE, sensitive:true]--> R1.1"
  - "R1.2 --[MID_NODE]--> R2.1"
  - "R2.2 --> rail(GND)"
  - "rail(VCC_3V3) --> U1.VCC"
  - "U1.GND --> rail(GND)"
  - "U1.IN1P --> rail(GND)"
  - "U1.IN2P --> rail(GND)"

constraints:
  - type: "match_length"
    target: "R1"
    params:
      pin: "R1.1"
      max_length: "5mm"
"#;

    let mao_path = guard.path.join("test_sync.mao");
    std::fs::write(&mao_path, mao_content).expect("write mao file");

    let (doc, stmts) = j2e_core::parse_mao_str(mao_content).expect("parse mao");
    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);
    let resolver = PartResolver::for_mao_path(&mao_path);
    let resolved_parts = resolver.resolve_netlist_parts(&netlist);
    let scene = layout_schematic_with_options(
        &netlist,
        &HashMap::new(),
        &LayoutOptions {
            resolved_parts: resolved_parts.clone(),
            ..Default::default()
        },
    );

    let options = KiCadExportOptions {
        resolved_parts: resolved_parts.clone(),
        scene: Some(scene),
    };
    let exported = export_kicad_sch_str_with_options(&netlist, &options).expect("export");

    assert!(exported.contains("(instances"), "missing instances");
    assert!(exported.contains("(no_connect"), "missing no_connect");
    assert!(exported.contains("\"8\""), "missing pin 8");
    assert!(exported.contains("\"9\""), "missing pin 9");
    assert!(exported.contains("(unit 1)"), "missing unit 1");
    assert!(exported.contains("(unit 2)"), "missing unit 2");

    // Extract R1's lib_id and pin positions from lib_symbols
    let root = parse_sexpr(&exported).expect("parse exported");
    let lib_symbols = root.find_child("lib_symbols").expect("lib_symbols");
    
    // Find R1's lib_id from placed symbols
    let mut r1_lib_id = None;
    for sym in root.children_by_tag("symbol") {
        for prop in sym.children_by_tag("property") {
            if let Some(items) = prop.as_list() {
                if items.get(1).and_then(|n| n.as_str()) == Some("Reference")
                    && items.get(2).and_then(|n| n.as_str()) == Some("R1")
                {
                    if let Some(lib_id_node) = sym.find_child("lib_id") {
                        if let Some(lib_id) = lib_id_node.as_list().and_then(|l| l.get(1).and_then(|n| n.as_str())) {
                            r1_lib_id = Some(lib_id.to_string());
                        }
                    }
                }
            }
        }
    }
    let r1_lib_id = r1_lib_id.expect("R1 lib_id");

    // Find pin positions for R1's lib_id in lib_symbols
    let mut pin1_lx = 0.0;
    let mut pin1_ly = 0.0;
    let mut pin2_lx = 0.0;
    let mut pin2_ly = 0.0;
    let mut found_pin1 = false;
    let mut found_pin2 = false;
    
    for sym in lib_symbols.children_by_tag("symbol") {
        if let Some(items) = sym.as_list() {
            if let Some(lib_id) = items.get(1).and_then(|n| n.as_str()) {
                if lib_id == r1_lib_id {
                    // Collect pins from this symbol
                    let mut pins = Vec::new();
                    fn collect_pins(node: &SExpr, out: &mut Vec<(String, f64, f64)>) {
                        if let Some(children) = node.as_list() {
                            for child in children.iter().skip(1) {
                                if child.tag() == Some("pin") {
                                    if let Some(at) = child.find_child("at").and_then(SExpr::as_list) {
                                        let lx = at.get(1).and_then(SExpr::as_f64).unwrap_or(0.0);
                                        let ly = at.get(2).and_then(SExpr::as_f64).unwrap_or(0.0);
                                        let number = child
                                            .find_child("number")
                                            .and_then(|n| n.as_list()?.get(1)?.as_str())
                                            .unwrap_or("")
                                            .to_string();
                                        out.push((number, lx, ly));
                                    }
                                } else if child.tag() == Some("symbol") {
                                    collect_pins(child, out);
                                }
                            }
                        }
                    }
                    collect_pins(sym, &mut pins);
                    
                    for (num, lx, ly) in &pins {
                        if num == "1" {
                            pin1_lx = *lx;
                            pin1_ly = *ly;
                            found_pin1 = true;
                        } else if num == "2" {
                            pin2_lx = *lx;
                            pin2_ly = *ly;
                            found_pin2 = true;
                        }
                    }
                }
            }
        }
    }
    assert!(found_pin1, "Pin 1 not found for R1");
    assert!(found_pin2, "Pin 2 not found for R1");

    // Compute R3 pin positions in schematic coordinates
    // KiCad lib_symbols Y is Y-up, schematic Y is Y-down
    // pin_x = sx + lx, pin_y = sy - ly
    let r3_sx = 304.8;
    let r3_sy = 152.4;
    let r3_pin1_x = r3_sx + pin1_lx;
    let r3_pin1_y = r3_sy - pin1_ly;
    let r3_pin2_x = r3_sx + pin2_lx;
    let r3_pin2_y = r3_sy - pin2_ly;

    // Simulate human edits
    let mut edited = exported.clone();
    
    // Change R1's Value "10k" -> "4.7k"
    edited = edited.replace("\"10k\"", "\"4.7k\"");
    
    // Rename R1's Reference "R1" -> "R_FB" (keeping UUID intact)
    edited = edited.replace("\"R1\"", "\"R_FB\"");
    
    // Compute R3 wire endpoints relative to R3's pin coordinates
    let r3_lbl_x = r3_pin1_x - 5.08;
    let r3_lbl_y = r3_pin1_y;
    let r3_gnd_x = r3_pin2_x + 5.08;
    let r3_gnd_y = r3_pin2_y;

    // Append R3 before the closing ) of (kicad_sch ...)
    let r3_block = format!(
        r##"
  (symbol
    (lib_id "{}")
    (at {} {} 0)
    (unit 1)
    (in_bom yes)
    (on_board yes)
    (uuid "11111111-1111-4111-8111-111111111199")
    (property "Reference" "R3" (at {} {} 0))
    (property "Value" "1k" (at {} {} 0))
    (property "Footprint" "0402" (at {} {} 0))
    (instances
      (project "test_sync"
        (path "/root_uuid"
          (reference "R3")
          (unit 1)
        )
      )
    )
  )
  (wire
    (pts
      (xy {} {})
      (xy {} {})
    )
    (stroke (width 0) (type default))
    (uuid "wire-r3-1")
  )
  (label "FB_NODE"
    (at {} {} 180)
    (effects (font (size 1.27 1.27)))
    (uuid "lbl-r3-fb")
  )
  (wire
    (pts
      (xy {} {})
      (xy {} {})
    )
    (stroke (width 0) (type default))
    (uuid "wire-r3-2")
  )
  (symbol
    (lib_id "power:GND")
    (at {} {} 0)
    (unit 1)
    (in_bom yes)
    (on_board yes)
    (uuid "pwr-r3-gnd")
    (property "Reference" "#PWR099" (at {} {} 0))
    (property "Value" "GND" (at {} {} 0))
  )
"##,
        r1_lib_id,
        r3_sx, r3_sy,
        r3_sx, r3_sy - 10.16,
        r3_sx, r3_sy + 10.16,
        r3_sx, r3_sy,
        r3_pin1_x, r3_pin1_y,
        r3_lbl_x, r3_lbl_y,
        r3_lbl_x, r3_lbl_y,
        r3_pin2_x, r3_pin2_y,
        r3_gnd_x, r3_gnd_y,
        r3_gnd_x, r3_gnd_y,
        r3_gnd_x, r3_gnd_y + 2.54,
        r3_gnd_x, r3_gnd_y - 2.54
    );
    
    // Insert before the last )
    let last_paren_pos = edited.rfind(')').expect("find last paren");
    edited.insert_str(last_paren_pos, &r3_block);

    assert_ne!(edited, exported, "Edited content should differ from exported");

    let merged = import_kicad_sch_sync(&doc, &edited).expect("sync");
    let serialized = serialize_mao_preserving_comments(&merged, Some(mao_content)).expect("serialize");

    // Assertions
    assert!(merged.parts.contains_key("R_FB"), "R_FB should exist");
    assert!(!merged.parts.contains_key("R1"), "R1 should not exist");
    
    let r_fb = &merged.parts["R_FB"];
    assert_eq!(r_fb.uid.as_deref(), Some("11111111-1111-4111-8111-111111111102"));
    assert_eq!(r_fb.role.as_deref(), Some("Feedback_Resistor"));
    assert_eq!(r_fb.val.as_deref(), Some("4.7k"));
    
    assert!(merged.parts.contains_key("R3"), "R3 should exist");
    let r3 = &merged.parts["R3"];
    assert_eq!(r3.val.as_deref(), Some("1k"));
    
    let u1 = &merged.parts["U1"];
    assert_eq!(u1.lib.as_deref(), Some("local:dual_opamp"));
    assert_eq!(u1.role.as_deref(), Some("Analog_Frontend"));
    assert!(u1.no_connect.contains(&"NC_AUX".to_string()), "NC_AUX should be in no_connect");
    
    assert!(!merged.constraints.is_empty(), "constraints should exist");
    assert_eq!(merged.constraints[0].target, "R_FB");
    assert_eq!(
        merged.constraints[0].params.get("pin").map(String::as_str),
        Some("R_FB.1")
    );
    
    // Re-parse serialized .mao
    let (reparsed_doc, reparsed_stmts) = j2e_core::parse_mao_str(&serialized).expect("reparse");
    assert!(reparsed_doc.parts.contains_key("R_FB"), "Reparsed doc should contain R_FB");
    let reparsed_netlist = j2e_core::netlist::compile_netlist(&reparsed_doc, &reparsed_stmts);
    
    let fb_node = reparsed_netlist.nets.get("FB_NODE").expect("FB_NODE net");
    assert_eq!(fb_node.attrs.get("sensitive").map(String::as_str), Some("true"));
    
    let fb_pins: Vec<String> = fb_node.pins.iter().map(|p| format!("{}.{}", p.part, p.pin)).collect();
    assert!(fb_pins.contains(&"R3.1".to_string()), "FB_NODE should contain R3.1");
    assert!(fb_pins.contains(&"R_FB.1".to_string()), "FB_NODE should contain R_FB.1");
    assert!(fb_pins.contains(&"U1.OUT1".to_string()), "FB_NODE should contain U1.OUT1");
    
    assert!(serialized.contains("# header comment"), "header comment preserved");
    assert!(serialized.contains("# parts comment"), "parts comment preserved");
}

fn assert_grid_1_27(file: &str, kind: &str, x: f64, y: f64) {
    for (coord, val) in [("x", x), ("y", y)] {
        let grid_val = val / 1.27;
        let diff = (grid_val - grid_val.round()).abs();
        assert!(
            diff < 1e-4,
            "File {}, {} {} coord off grid: {} = {}",
            file,
            kind,
            coord,
            val,
            diff
        );
    }
}

#[test]
fn strict_1_27mm_grid_alignment_audit_all_examples_and_mcu_mocks() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let examples_dir = manifest_dir.join("../../examples");
    
    let files = [
        "01_led_blink.mao",
        "02_buck_3v3.mao",
        "03_usb_mcu.mao",
        "mocks/valid_64pin_mcu_banks.mao",
        "mocks/valid_100pin_mcu_full_pins.mao",
    ];
    
    for file in &files {
        let path = examples_dir.join(file);
        let (doc, stmts) = j2e_core::parse_mao_file(&path).expect("parse mao file");
        let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);
        let resolver = PartResolver::for_mao_path(&path);
        let resolved_parts = resolver.resolve_netlist_parts(&netlist);
        let scene = layout_schematic_with_options(
            &netlist,
            &HashMap::new(),
            &LayoutOptions {
                resolved_parts: resolved_parts.clone(),
                ..Default::default()
            },
        );
        let options = KiCadExportOptions {
            resolved_parts,
            scene: Some(scene),
        };
        let exported = export_kicad_sch_str_with_options(&netlist, &options).expect("export");
        let root = parse_sexpr(&exported).expect("parse exported");
        
        let mut symbol_count = 0;
        let mut wire_count = 0;
        
        // Check symbols
        for sym in root.children_by_tag("symbol") {
            if let Some(at) = sym.find_child("at").and_then(SExpr::as_list) {
                let x = at.get(1).and_then(SExpr::as_f64).expect("x coord");
                let y = at.get(2).and_then(SExpr::as_f64).expect("y coord");
                symbol_count += 1;
                assert_grid_1_27(file, "symbol", x, y);
            }
        }
        
        // Check wires
        for wire in root.children_by_tag("wire") {
            if let Some(pts) = wire.find_child("pts") {
                for xy in pts.children_by_tag("xy") {
                    if let Some(items) = xy.as_list() {
                        let x = items.get(1).and_then(SExpr::as_f64).expect("x coord");
                        let y = items.get(2).and_then(SExpr::as_f64).expect("y coord");
                        wire_count += 1;
                        assert_grid_1_27(file, "wire", x, y);
                    }
                }
            }
        }
        
        // Check labels
        for tag in ["label", "global_label", "hierarchical_label"] {
            for lbl in root.children_by_tag(tag) {
                if let Some(at) = lbl.find_child("at").and_then(SExpr::as_list) {
                    let x = at.get(1).and_then(SExpr::as_f64).expect("x coord");
                    let y = at.get(2).and_then(SExpr::as_f64).expect("y coord");
                    assert_grid_1_27(file, tag, x, y);
                }
            }
        }
        
        // Check no_connect
        for nc in root.children_by_tag("no_connect") {
            if let Some(at) = nc.find_child("at").and_then(SExpr::as_list) {
                let x = at.get(1).and_then(SExpr::as_f64).expect("x coord");
                let y = at.get(2).and_then(SExpr::as_f64).expect("y coord");
                assert_grid_1_27(file, "no_connect", x, y);
            }
        }
        
        assert!(symbol_count >= 1, "File {} should have at least 1 symbol", file);
        assert!(wire_count >= 1, "File {} should have at least 1 wire", file);
    }
}

#[test]
fn companion_project_sync_creates_kicad_project_files() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mao_path = manifest_dir.join("../../examples/mocks/valid_64pin_mcu_banks.mao");
    
    let (doc, stmts) = j2e_core::parse_mao_file(&mao_path).expect("parse mao file");
    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);
    let resolver = PartResolver::for_mao_path(&mao_path);
    let resolved_parts = resolver.resolve_netlist_parts(&netlist);
    let scene = layout_schematic_with_options(
        &netlist,
        &HashMap::new(),
        &LayoutOptions {
            resolved_parts: resolved_parts.clone(),
            ..Default::default()
        },
    );
    let options = KiCadExportOptions {
        resolved_parts,
        scene: Some(scene),
    };
    
    let guard = TempDirGuard::new("companion_sync");
    let result = sync_kicad_companion_project(&mao_path, &netlist, &options, Some(&guard.path))
        .expect("sync companion project");
    
    let stem = "valid_64pin_mcu_banks";
    let sch_path = guard.path.join(format!("{}.kicad_sch", stem));
    let pro_path = guard.path.join(format!("{}.kicad_pro", stem));
    let sym_tbl_path = guard.path.join("sym-lib-table");
    let fp_tbl_path = guard.path.join("fp-lib-table");
    
    assert!(sch_path.exists(), "kicad_sch should exist");
    assert!(pro_path.exists(), "kicad_pro should exist");
    assert!(sym_tbl_path.exists(), "sym-lib-table should exist");
    assert!(fp_tbl_path.exists(), "fp-lib-table should exist");
    
    let pro_content = std::fs::read_to_string(&pro_path).expect("read pro file");
    let pro_value: serde_yaml::Value = serde_yaml::from_str(&pro_content).expect("parse pro yaml");
    assert!(pro_value.is_mapping(), "pro yaml should be a mapping");
    assert!(pro_content.contains("valid_64pin_mcu_banks.kicad_pro"), "pro should contain filename");
    
    let sch_content = std::fs::read_to_string(&sch_path).expect("read sch file");
    let sch_root = parse_sexpr(&sch_content).expect("parse sch");
    assert_eq!(sch_root.tag(), Some("kicad_sch"), "sch root should be kicad_sch");
    assert!(sch_content.contains("(instances "), "sch should contain instances");
    assert!(sch_content.contains("(no_connect "), "sch should contain no_connect");
    
    // Verify the result paths match
    assert_eq!(result.sch_path, sch_path);
    assert_eq!(result.pro_path, pro_path);
}
