use std::collections::BTreeSet;
use std::path::Path;

use j2e_core::ast::MaoDocument;
use j2e_core::erc::run_erc;
use j2e_core::netlist::Netlist;
use j2e_kicad::sexpr::SExpr;
use j2e_kicad::{
    export_kicad_sch_str, import_kicad_sch_str, parse_sexpr, serialize_mao, KicadError,
};

// ---------------------------------------------------------------------------
// 1. S-expression parser & printer
// ---------------------------------------------------------------------------

#[test]
fn sexpr_parse_nested_lists() {
    let input = "(a (b c) (d (e f) g))";
    let expr = parse_sexpr(input).expect("should parse");
    match &expr {
        SExpr::List(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0].as_str(), Some("a"));
            match &items[1] {
                SExpr::List(inner) => {
                    assert_eq!(inner.len(), 2);
                    assert_eq!(inner[0].as_str(), Some("b"));
                    assert_eq!(inner[1].as_str(), Some("c"));
                }
                _ => panic!("expected list"),
            }
            match &items[2] {
                SExpr::List(inner) => {
                    assert_eq!(inner.len(), 3);
                    assert_eq!(inner[0].as_str(), Some("d"));
                    match &inner[1] {
                        SExpr::List(inner2) => {
                            assert_eq!(inner2.len(), 2);
                            assert_eq!(inner2[0].as_str(), Some("e"));
                            assert_eq!(inner2[1].as_str(), Some("f"));
                        }
                        _ => panic!("expected nested list"),
                    }
                    assert_eq!(inner[2].as_str(), Some("g"));
                }
                _ => panic!("expected list"),
            }
        }
        _ => panic!("expected top-level list"),
    }
}

#[test]
fn sexpr_parse_quoted_string_with_escapes() {
    let input = r#"(name "hello \"world\" \n end")"#;
    let expr = parse_sexpr(input).expect("should parse");
    match &expr {
        SExpr::List(items) => {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].as_str(), Some("name"));
            match &items[1] {
                SExpr::Quoted(s) => {
                    assert_eq!(s, "hello \"world\" \n end");
                }
                _ => panic!("expected quoted string"),
            }
        }
        _ => panic!("expected list"),
    }
}

#[test]
fn sexpr_parse_floats() {
    let input = "(coords 2.54 -2.5 0.0)";
    let expr = parse_sexpr(input).expect("should parse");
    match &expr {
        SExpr::List(items) => {
            assert_eq!(items.len(), 4);
            assert_eq!(items[0].as_str(), Some("coords"));
            assert_eq!(items[1].as_f64(), Some(2.54));
            assert_eq!(items[2].as_f64(), Some(-2.5));
            assert_eq!(items[3].as_f64(), Some(0.0));
        }
        _ => panic!("expected list"),
    }
}

#[test]
fn sexpr_parse_error_unclosed_paren() {
    let result = parse_sexpr("(a b c");
    assert!(result.is_err());
    match result {
        Err(KicadError::SExprParse { pos, message }) => {
            assert!(pos > 0);
            assert!(message.contains("unclosed"));
        }
        _ => panic!("expected SExprParse error"),
    }
}

#[test]
fn sexpr_parse_error_trailing_tokens() {
    let result = parse_sexpr("(a b) c d");
    assert!(result.is_err());
    match result {
        Err(KicadError::SExprParse { pos, message }) => {
            assert!(pos > 0);
            assert!(message.contains("trailing"));
        }
        _ => panic!("expected SExprParse error"),
    }
}

#[test]
fn sexpr_print_roundtrip() {
    let input = "(root (child \"escaped \\\" quote\") 3.14)";
    let expr = parse_sexpr(input).expect("should parse");
    let printed = expr.to_kicad_string();
    let reparsed = parse_sexpr(&printed).expect("should reparse");
    assert_eq!(expr, reparsed);
}

// ---------------------------------------------------------------------------
// 2. KiCad Importer
// ---------------------------------------------------------------------------

const MINIMAL_KICAD_SCH: &str = r##"
(kicad_sch
  (version 20231120)
  (generator "test")
  (generator_version "0.1")
  (uuid "test-uuid")
  (paper "A4")
  (title_block
    (title "Test Schematic")
  )
  (lib_symbols
    (symbol
      "Resistor:R_Generic"
      (in_bom yes)
      (on_board yes)
      (symbol
        "R_Generic_0_1"
        (rectangle
          (start -5.08 2.54)
          (end 5.08 -2.54)
          (stroke (width 0.254) (type default))
          (fill (type background))
        )
      )
      (symbol
        "R_Generic_1_1"
        (pin passive line (at -7.62 0 0) (length 2.54)
          (name "1" (effects (font (size 1.27 1.27))))
          (number "1" (effects (font (size 1.27 1.27))))
        )
        (pin passive line (at 7.62 0 180) (length 2.54)
          (name "2" (effects (font (size 1.27 1.27))))
          (number "2" (effects (font (size 1.27 1.27))))
        )
      )
    )
    (symbol
      "power:GND"
      (power)
      (in_bom yes)
      (on_board yes)
      (symbol
        "GND_1_1"
        (pin power_in line (at 0 0 90) (length 0)
          (name "GND")
          (number "1")
        )
      )
    )
  )
  (symbol
    (lib_id "Resistor:R_Generic")
    (at 50.8 50.8 0)
    (unit 1)
    (in_bom yes)
    (on_board yes)
    (uuid "sym-r1")
    (property "Reference" "R1" (at 50.8 40.64 0))
    (property "Value" "10k" (at 50.8 60.96 0))
    (property "Footprint" "Resistor_SMD:R_0805" (at 50.8 50.8 0))
  )
  (symbol
    (lib_id "Resistor:R_Generic")
    (at 101.6 50.8 90)
    (unit 1)
    (in_bom yes)
    (on_board yes)
    (uuid "sym-r2")
    (property "Reference" "R2" (at 101.6 40.64 0))
    (property "Value" "22k" (at 101.6 60.96 0))
    (property "Footprint" "Resistor_SMD:R_0805" (at 101.6 50.8 0))
  )
  (symbol
    (lib_id "power:GND")
    (at 101.6 58.42 0)
    (unit 1)
    (in_bom yes)
    (on_board yes)
    (uuid "pwr-gnd")
    (property "Reference" "#PWR001" (at 101.6 55.88 0))
    (property "Value" "GND" (at 101.6 60.96 0))
  )
  (wire
    (pts
      (xy 58.42 50.8)
      (xy 101.6 50.8)
    )
    (stroke (width 0) (type default))
    (uuid "wire-1")
  )
  (label "NET_A"
    (at 58.42 50.8 0)
    (effects (font (size 1.27 1.27)))
    (uuid "lbl-net-a")
  )
)
"##;

#[test]
fn import_kicad_minimal_schematic() {
    let doc = import_kicad_sch_str(MINIMAL_KICAD_SCH, None).expect("should import");

    // Verify parts
    assert_eq!(doc.parts.len(), 2);
    assert!(doc.parts.contains_key("R1"));
    assert!(doc.parts.contains_key("R2"));

    let r1 = &doc.parts["R1"];
    assert_eq!(r1.part_type.as_deref(), Some("res"));
    assert_eq!(r1.val.as_deref(), Some("10k"));

    let r2 = &doc.parts["R2"];
    assert_eq!(r2.part_type.as_deref(), Some("res"));
    assert_eq!(r2.val.as_deref(), Some("22k"));

    // Verify rails
    assert_eq!(doc.rails.len(), 1);
    assert!(doc.rails.contains_key("GND"));
    let gnd = &doc.rails["GND"];
    assert!(gnd.reference, "GND rail should be marked as reference");

    // Verify nets exist
    assert!(!doc.nets.is_empty());
}

#[test]
fn import_kicad_invalid_root() {
    let result = import_kicad_sch_str("(not_kicad_sch (version 1))", None);
    assert!(result.is_err());
    match result {
        Err(KicadError::InvalidSchematic(msg)) => {
            assert!(msg.contains("kicad_sch"));
        }
        _ => panic!("expected InvalidSchematic error"),
    }
}

// ---------------------------------------------------------------------------
// 3. Full Round-Trip tests
// ---------------------------------------------------------------------------

fn example_path(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn load_example(name: &str) -> Netlist {
    let path = example_path(name);
    let (netlist, report) = j2e_core::check_mao_file(&path)
        .unwrap_or_else(|e| panic!("Failed to check {}: {}", path.display(), e));
    assert!(report.passed, "Original example {} failed ERC: {:?}", name, report.diagnostics);
    netlist
}

fn compile_doc(doc: &MaoDocument) -> Netlist {
    let yaml = serialize_mao(doc).expect("serialize");
    j2e_core::compile_mao_str(&yaml).expect("compile")
}

fn net_pin_set(netlist: &Netlist, net_name: &str) -> Option<BTreeSet<(String, String)>> {
    netlist
        .nets
        .get(net_name)
        .map(|net| {
            net.pins
                .iter()
                .map(|p| (p.part.clone(), p.pin.clone()))
                .collect()
        })
}

fn assert_roundtrip(name: &str) {
    let original_netlist = load_example(name);

    // Export to KiCad
    let kicad_str = export_kicad_sch_str(&original_netlist).expect("export");

    // Deterministic export check
    let kicad_str2 = export_kicad_sch_str(&original_netlist).expect("export again");
    assert_eq!(
        kicad_str, kicad_str2,
        "Export should be deterministic for {}",
        name
    );

    // Import back
    let roundtrip_doc = import_kicad_sch_str(&kicad_str, None).expect("import");

    // Compile round-tripped doc
    let roundtrip_netlist = compile_doc(&roundtrip_doc);

    // Verify part count
    assert_eq!(
        original_netlist.parts.len(),
        roundtrip_netlist.parts.len(),
        "Part count mismatch for {}" ,
        name
    );

    // Verify rail count
    assert_eq!(
        original_netlist.rails.len(),
        roundtrip_netlist.rails.len(),
        "Rail count mismatch for {}",
        name
    );

    // Verify ERC: 0 errors
    let erc_result = run_erc(&roundtrip_netlist);
    assert!(
        erc_result.passed,
        "ERC errors in round-trip for {}: {:?}",
        name,
        erc_result.diagnostics
    );

    // Verify every original net's pin set is preserved
    for (net_name, net) in &original_netlist.nets {
        let pin_count = net.pins.len();
        if pin_count >= 2 || net.is_rail {
            let original_pins: BTreeSet<(String, String)> = net
                .pins
                .iter()
                .map(|p| (p.part.clone(), p.pin.clone()))
                .collect();

            let roundtrip_pins = net_pin_set(&roundtrip_netlist, net_name)
                .unwrap_or_else(|| {
                    panic!(
                        "Net '{}' missing in round-trip for {}",
                        net_name, name
                    )
                });

            assert_eq!(
                original_pins, roundtrip_pins,
                "Pin set mismatch for net '{}' in {}",
                net_name, name
            );
        }
    }
}

#[test]
fn roundtrip_01_led_blink() {
    assert_roundtrip("01_led_blink.mao");
}

#[test]
fn roundtrip_02_buck_3v3() {
    assert_roundtrip("02_buck_3v3.mao");
}

#[test]
fn roundtrip_03_usb_mcu() {
    assert_roundtrip("03_usb_mcu.mao");
}
