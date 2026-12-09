use std::path::Path;

use j2e_core::ast::{Endpoint, WireOp};
use j2e_core::erc::run_erc;
use j2e_core::error::J2eError;
use j2e_core::wiring::parse_wire_statement;
use j2e_core::{check_mao_file, compile_mao_str};

// ---------------------------------------------------------------------------
// 1. Wiring DSL parser tests
// ---------------------------------------------------------------------------

#[test]
fn parse_simple_arrow() {
    let stmt = parse_wire_statement(0, "rail(VCC) --> R1.1").unwrap();
    assert_eq!(stmt.first, Endpoint::Rail("VCC".to_string()));
    assert_eq!(stmt.hops.len(), 1);
    assert_eq!(
        stmt.hops[0].op,
        WireOp::Single {
            name: None,
            attrs: Default::default()
        }
    );
    assert_eq!(
        stmt.hops[0].target,
        Endpoint::Pin {
            part: "R1".to_string(),
            pin: "1".to_string()
        }
    );
}

#[test]
fn parse_named_net() {
    let stmt = parse_wire_statement(0, "J1.DP --[USB_DP]--> U1.USB_DP").unwrap();
    assert_eq!(
        stmt.first,
        Endpoint::Pin {
            part: "J1".to_string(),
            pin: "DP".to_string()
        }
    );
    assert_eq!(stmt.hops.len(), 1);
    match &stmt.hops[0].op {
        WireOp::Single { name, attrs } => {
            assert_eq!(name.as_deref(), Some("USB_DP"));
            assert!(attrs.is_empty());
        }
        _ => panic!("expected Single op"),
    }
    assert_eq!(
        stmt.hops[0].target,
        Endpoint::Pin {
            part: "U1".to_string(),
            pin: "USB_DP".to_string()
        }
    );
}

#[test]
fn parse_attributed_net() {
    let stmt = parse_wire_statement(
        0,
        "J1.DP --[USB_DP, diff:USB, Z0:90ohm]--> U1.USB_DP",
    )
    .unwrap();
    match &stmt.hops[0].op {
        WireOp::Single { name, attrs } => {
            assert_eq!(name.as_deref(), Some("USB_DP"));
            assert_eq!(attrs.get("diff").map(String::as_str), Some("USB"));
            assert_eq!(attrs.get("Z0").map(String::as_str), Some("90ohm"));
        }
        _ => panic!("expected Single op"),
    }
}

#[test]
fn parse_unnamed_attributed_net() {
    let stmt = parse_wire_statement(0, "U1.OUT --[high_dvdt:true]--> U2.IN").unwrap();
    match &stmt.hops[0].op {
        WireOp::Single { name, attrs } => {
            assert!(name.is_none());
            assert_eq!(attrs.get("high_dvdt").map(String::as_str), Some("true"));
        }
        _ => panic!("expected Single op"),
    }
}

#[test]
fn parse_chained_hops() {
    let stmt = parse_wire_statement(
        0,
        "rail(VCC) --> R1.1 --[NODE]--> C1.1 --> rail(GND)",
    )
    .unwrap();
    assert_eq!(stmt.first, Endpoint::Rail("VCC".to_string()));
    assert_eq!(stmt.hops.len(), 3);

    // hop 0: VCC -> R1.1
    assert_eq!(
        stmt.hops[0].op,
        WireOp::Single {
            name: None,
            attrs: Default::default()
        }
    );
    assert_eq!(
        stmt.hops[0].target,
        Endpoint::Pin {
            part: "R1".to_string(),
            pin: "1".to_string()
        }
    );

    // hop 1: R1.1 -> C1.1 with named net NODE
    match &stmt.hops[1].op {
        WireOp::Single { name, attrs } => {
            assert_eq!(name.as_deref(), Some("NODE"));
            assert!(attrs.is_empty());
        }
        _ => panic!("expected Single op"),
    }
    assert_eq!(
        stmt.hops[1].target,
        Endpoint::Pin {
            part: "C1".to_string(),
            pin: "1".to_string()
        }
    );

    // hop 2: C1.1 -> GND
    assert_eq!(
        stmt.hops[2].op,
        WireOp::Single {
            name: None,
            attrs: Default::default()
        }
    );
    assert_eq!(stmt.hops[2].target, Endpoint::Rail("GND".to_string()));
}

#[test]
fn parse_pin_group() {
    let stmt = parse_wire_statement(0, "U1.{GND1, GND2, EPAD} --> rail(GND)").unwrap();
    assert_eq!(
        stmt.first,
        Endpoint::PinGroup {
            part: "U1".to_string(),
            pins: vec![
                "GND1".to_string(),
                "GND2".to_string(),
                "EPAD".to_string()
            ],
        }
    );
    assert_eq!(stmt.hops.len(), 1);
    assert_eq!(stmt.hops[0].target, Endpoint::Rail("GND".to_string()));
}

#[test]
fn parse_bus_range_ascending() {
    let stmt = parse_wire_statement(
        0,
        "U1.D[0..7] ==[DATA, match:0.1mm]==> U2.D[0..7]",
    )
    .unwrap();
    assert_eq!(
        stmt.first,
        Endpoint::BusRange {
            part: "U1".to_string(),
            prefix: "D".to_string(),
            start: 0,
            end: 7
        }
    );
    match &stmt.hops[0].op {
        WireOp::Bus { name, attrs } => {
            assert_eq!(name.as_deref(), Some("DATA"));
            assert_eq!(attrs.get("match").map(String::as_str), Some("0.1mm"));
        }
        _ => panic!("expected Bus op"),
    }
    assert_eq!(
        stmt.hops[0].target,
        Endpoint::BusRange {
            part: "U2".to_string(),
            prefix: "D".to_string(),
            start: 0,
            end: 7
        }
    );
}

#[test]
fn parse_bus_range_descending() {
    let stmt = parse_wire_statement(0, "U1.A[3..0] ==[REV]=> U2.A[3..0]").unwrap();
    assert_eq!(
        stmt.first,
        Endpoint::BusRange {
            part: "U1".to_string(),
            prefix: "A".to_string(),
            start: 3,
            end: 0
        }
    );
    match &stmt.hops[0].op {
        WireOp::Bus { name, attrs } => {
            assert_eq!(name.as_deref(), Some("REV"));
            assert!(attrs.is_empty());
        }
        _ => panic!("expected Bus op"),
    }
    assert_eq!(
        stmt.hops[0].target,
        Endpoint::BusRange {
            part: "U2".to_string(),
            prefix: "A".to_string(),
            start: 3,
            end: 0
        }
    );
}

#[test]
fn parse_error_missing_operator() {
    let err = parse_wire_statement(0, "R1.1 R2.1").unwrap_err();
    assert!(matches!(err, J2eError::WiringSyntax { .. }));
}

#[test]
fn parse_error_unclosed_rail() {
    let err = parse_wire_statement(0, "rail(VCC --> R1.1").unwrap_err();
    assert!(matches!(err, J2eError::WiringSyntax { .. }));
}

#[test]
fn parse_error_unclosed_bracket() {
    let err = parse_wire_statement(0, "R1.1 --[NET --> R2.1").unwrap_err();
    assert!(matches!(err, J2eError::WiringSyntax { .. }));
}

#[test]
fn parse_error_missing_dot() {
    let err = parse_wire_statement(0, "R1 1 --> R2.1").unwrap_err();
    assert!(matches!(err, J2eError::WiringSyntax { .. }));
}

#[test]
fn parse_error_invalid_attribute() {
    // A bare token after the first (name) position is invalid.
    let err = parse_wire_statement(0, "R1.1 --[NET, badtoken]--> R2.1").unwrap_err();
    assert!(matches!(err, J2eError::WiringSyntax { .. }));
}

// ---------------------------------------------------------------------------
// 2. Netlist compilation tests
// ---------------------------------------------------------------------------

fn base_doc_yaml(nets: &[&str]) -> String {
    let nets_yaml: Vec<String> = nets
        .iter()
        .map(|n| format!("  - \"{}\"", n))
        .collect();
    format!(
        "mao: \"0.1\"\nproject: test\nrails:\n  GND:\n    reference: true\n  VCC:\n    voltage: \"3.3V\"\nparts:\n  R1:\n    pins: [\"1\", \"2\"]\n  R2:\n    pins: [\"1\", \"2\"]\n  C1:\n    pins: [\"1\", \"2\"]\nnets:\n{}\n",
        nets_yaml.join("\n")
    )
}

#[test]
fn compile_merges_shared_pins() {
    // R1.1 and R2.1 are both connected to C1.1 via two separate statements.
    // They should end up in the same net.
    let yaml = base_doc_yaml(&[
        "R1.1 --> C1.1",
        "R2.1 --> C1.1",
    ]);
    let netlist = compile_mao_str(&yaml).unwrap();
    // Find the net containing R1.1
    let net = netlist
        .nets
        .values()
        .find(|n| n.pins.iter().any(|p| p.part == "R1" && p.pin == "1"))
        .expect("net with R1.1 should exist");
    assert!(
        net.pins.iter().any(|p| p.part == "R2" && p.pin == "1"),
        "R2.1 should be merged into the same net as R1.1"
    );
    assert!(
        net.pins.iter().any(|p| p.part == "C1" && p.pin == "1"),
        "C1.1 should be in the same net"
    );
}

#[test]
fn compile_merges_shared_rails() {
    // Two statements both reference rail(VCC); they should be the same net.
    let yaml = base_doc_yaml(&[
        "rail(VCC) --> R1.1",
        "rail(VCC) --> R2.1",
    ]);
    let netlist = compile_mao_str(&yaml).unwrap();
    let vcc_net = netlist.nets.get("VCC").expect("VCC net should exist");
    assert!(vcc_net.is_rail);
    assert!(
        vcc_net.pins.iter().any(|p| p.part == "R1" && p.pin == "1"),
        "R1.1 should be on VCC"
    );
    assert!(
        vcc_net.pins.iter().any(|p| p.part == "R2" && p.pin == "1"),
        "R2.1 should be on VCC"
    );
}

#[test]
fn compile_merges_shared_named_nets() {
    // Two statements use the same named net NODE; pins should merge.
    let yaml = base_doc_yaml(&[
        "R1.1 --[NODE]--> C1.1",
        "R2.1 --[NODE]--> C1.2",
    ]);
    let netlist = compile_mao_str(&yaml).unwrap();
    let node_net = netlist.nets.get("NODE").expect("NODE net should exist");
    assert!(
        node_net.pins.iter().any(|p| p.part == "R1" && p.pin == "1"),
        "R1.1 should be on NODE"
    );
    assert!(
        node_net.pins.iter().any(|p| p.part == "R2" && p.pin == "1"),
        "R2.1 should be on NODE"
    );
    assert!(
        node_net.pins.iter().any(|p| p.part == "C1" && p.pin == "1"),
        "C1.1 should be on NODE"
    );
    assert!(
        node_net.pins.iter().any(|p| p.part == "C1" && p.pin == "2"),
        "C1.2 should be on NODE"
    );
}

#[test]
fn compile_merges_attributes_across_statements() {
    // Two statements on the same named net with different attributes.
    let yaml = base_doc_yaml(&[
        "R1.1 --[NODE, diff:USB]--> C1.1",
        "R2.1 --[NODE, Z0:90ohm]--> C1.2",
    ]);
    let netlist = compile_mao_str(&yaml).unwrap();
    let node_net = netlist.nets.get("NODE").expect("NODE net should exist");
    assert_eq!(
        node_net.attrs.get("diff").map(String::as_str),
        Some("USB"),
        "diff attribute should be preserved"
    );
    assert_eq!(
        node_net.attrs.get("Z0").map(String::as_str),
        Some("90ohm"),
        "Z0 attribute should be preserved"
    );
}

#[test]
fn compile_bus_expansion_with_bus_attribute() {
    // Bus expansion: U1.D[0..2] ==[DATA]==> U2.D[0..2]
    // Should create DATA_0, DATA_1, DATA_2 nets, each with bus attribute.
    let yaml = r#"
mao: "0.1"
project: bus_test
rails:
  GND:
    reference: true
parts:
  U1:
    pins: ["D0", "D1", "D2"]
  U2:
    pins: ["D0", "D1", "D2"]
nets:
  - "U1.D[0..2] ==[DATA]==> U2.D[0..2]"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    for i in 0..3 {
        let net_name = format!("DATA_{}", i);
        let net = netlist
            .nets
            .get(&net_name)
            .unwrap_or_else(|| panic!("net {} should exist", net_name));
        assert_eq!(
            net.attrs.get("bus").map(String::as_str),
            Some("DATA"),
            "bus attribute should be 'DATA' on {}",
            net_name
        );
        // Each net should have exactly 2 pins (one from U1, one from U2)
        assert_eq!(net.pins.len(), 2, "net {} should have 2 pins", net_name);
        assert!(
            net.pins.iter().any(|p| p.part == "U1" && p.pin == format!("D{}", i)),
            "U1.D{} should be on {}",
            i,
            net_name
        );
        assert!(
            net.pins.iter().any(|p| p.part == "U2" && p.pin == format!("D{}", i)),
            "U2.D{} should be on {}",
            i,
            net_name
        );
    }
}

#[test]
fn compile_unsupported_version_error() {
    let yaml = r#"
mao: "0.2"
project: bad_version
nets: []
"#;
    let err = compile_mao_str(yaml).unwrap_err();
    assert!(
        matches!(err, J2eError::UnsupportedVersion { ref found } if found == "0.2"),
        "expected UnsupportedVersion error, got {:?}",
        err
    );
}

// ---------------------------------------------------------------------------
// 3. ERC engine tests
// ---------------------------------------------------------------------------

fn erc_yaml(nets: &[&str], extra: &str) -> String {
    let nets_yaml: Vec<String> = nets
        .iter()
        .map(|n| format!("  - \"{}\"", n))
        .collect();
    format!(
        "mao: \"0.1\"\nproject: erc_test\nrails:\n  GND:\n    reference: true\n  VCC:\n    voltage: \"3.3V\"\nparts:\n  R1:\n    pins: [\"1\", \"2\"]\n  R2:\n    pins: [\"1\", \"2\"]\n  C1:\n    pins: [\"1\", \"2\"]\nnets:\n{}\n{}\n",
        nets_yaml.join("\n"),
        extra
    )
}

#[test]
fn erc_clean_circuit() {
    // A clean circuit: all parts connected, all rails declared, no issues.
    let yaml = erc_yaml(
        &[
            "rail(VCC) --> R1.1",
            "R1.2 --> R2.1",
            "R2.2 --> rail(GND)",
            "C1.1 --> R1.2",
            "C1.2 --> rail(GND)",
        ],
        "",
    );
    let netlist = compile_mao_str(&yaml).unwrap();
    let report = run_erc(&netlist);
    assert_eq!(report.error_count, 0, "expected 0 errors: {:?}", report.diagnostics);
    assert_eq!(report.warning_count, 0, "expected 0 warnings: {:?}", report.diagnostics);
    assert!(report.passed);
}

#[test]
fn erc001_undeclared_part() {
    // U9 is not declared in parts.
    let yaml = erc_yaml(&["U9.1 --> R1.1"], "");
    let netlist = compile_mao_str(&yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC001"),
        "expected ERC001, got: {:?}",
        report.diagnostics
    );
}

#[test]
fn erc002_undeclared_rail() {
    // VCC_5V is referenced but not declared in rails.
    let yaml = erc_yaml(&["rail(VCC_5V) --> R1.1"], "");
    let netlist = compile_mao_str(&yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC002"),
        "expected ERC002, got: {:?}",
        report.diagnostics
    );
}

#[test]
fn erc003_undeclared_pin() {
    // R1 has pins ["1", "2"], but we reference R1.3.
    let yaml = erc_yaml(&["R1.3 --> R2.1"], "");
    let netlist = compile_mao_str(&yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC003"),
        "expected ERC003, got: {:?}",
        report.diagnostics
    );
}

#[test]
fn erc004_bus_width_mismatch() {
    // U1 has D0..D2 (3 pins), U2 has D0..D4 (5 pins) — width mismatch.
    let yaml = r#"
mao: "0.1"
project: bus_mismatch
rails:
  GND:
    reference: true
parts:
  U1:
    pins: ["D0", "D1", "D2"]
  U2:
    pins: ["D0", "D1", "D2", "D3", "D4"]
nets:
  - "U1.D[0..2] ==[DATA]==> U2.D[0..4]"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC004"),
        "expected ERC004, got: {:?}",
        report.diagnostics
    );
}

#[test]
fn erc005_floating_net() {
    // A net with only one pin (R1.1 connected to nothing else).
    // We need a net that has < 2 pins and is not a rail.
    // R1.1 --> R1.2 would be a 2-pin net. Instead, let's create a named net
    // with only one pin: R1.1 --[FLOAT]--> R1.2 gives 2 pins.
    // To get a floating net, we can use a pin group with one pin connected
    // to a named net, but that still gives 2 pins.
    // Actually, a single-pin net arises when a named net is used but only
    // one endpoint is a pin. Let's use: R1.1 --[FLOAT]--> rail(GND)
    // That gives FLOAT net with R1.1 and GND rail — but GND is a rail, so
    // the net is_rail=true and has 1 pin. Rail with 0 pins triggers ERC005,
    // but rail with 1 pin does not (only rail with 0 pins).
    // Let me re-read: "(!net.is_rail && net.pins.len() < 2) || (net.is_rail && net.pins.is_empty())"
    // So a non-rail net with 0 or 1 pins triggers ERC005.
    // A named net with only one pin: we need a statement where the named net
    // connects to only one pin. But every statement has two endpoints.
    // If both endpoints are the same pin, we get 1 pin.
    // R1.1 --[FLOAT]--> R1.1 — this connects R1.1 to itself via FLOAT.
    // The net FLOAT will have pins: [R1.1] (only one unique pin).
    let yaml = erc_yaml(&["R1.1 --[FLOAT]--> R1.1"], "");
    let netlist = compile_mao_str(&yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC005"),
        "expected ERC005, got: {:?}",
        report.diagnostics
    );
}

#[test]
fn erc006_unused_part() {
    // C1 is declared but never connected.
    let yaml = erc_yaml(&["rail(VCC) --> R1.1", "R1.2 --> rail(GND)"], "");
    let netlist = compile_mao_str(&yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC006" && d.target.as_deref() == Some("C1")),
        "expected ERC006 for C1, got: {:?}",
        report.diagnostics
    );
}

#[test]
fn erc007_missing_reference_rail() {
    // No rail has reference: true.
    let yaml = r#"
mao: "0.1"
project: no_ref
rails:
  VCC:
    voltage: "3.3V"
parts:
  R1:
    pins: ["1", "2"]
  R2:
    pins: ["1", "2"]
nets:
  - "rail(VCC) --> R1.1"
  - "R1.2 --> R2.1"
  - "R2.2 --> rail(VCC)"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC007"),
        "expected ERC007, got: {:?}",
        report.diagnostics
    );
}

#[test]
fn erc008_constraint_unknown_target() {
    // Constraint targets "GHOST" which doesn't exist.
    let yaml = erc_yaml(
        &["rail(VCC) --> R1.1", "R1.2 --> rail(GND)"],
        "constraints:\n  - type: impedance\n    target: GHOST\n    params:\n      Z0: \"50ohm\"\n",
    );
    let netlist = compile_mao_str(&yaml).unwrap();
    let report = run_erc(&netlist);
    assert!(
        report.diagnostics.iter().any(|d| d.code == "ERC008"),
        "expected ERC008, got: {:?}",
        report.diagnostics
    );
}

// ---------------------------------------------------------------------------
// 4. End-to-end file tests
// ---------------------------------------------------------------------------

fn example_path(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

#[test]
fn e2e_01_led_blink() {
    let path = example_path("01_led_blink.mao");
    assert!(
        path.exists(),
        "example file not found: {}",
        path.display()
    );
    let (_netlist, report) = check_mao_file(&path).unwrap();
    assert_eq!(
        report.error_count, 0,
        "01_led_blink.mao should have 0 errors: {:?}",
        report.diagnostics
    );
    assert_eq!(
        report.warning_count, 0,
        "01_led_blink.mao should have 0 warnings: {:?}",
        report.diagnostics
    );
    assert!(report.passed);
}

#[test]
fn e2e_02_buck_3v3() {
    let path = example_path("02_buck_3v3.mao");
    assert!(
        path.exists(),
        "example file not found: {}",
        path.display()
    );
    let (_netlist, report) = check_mao_file(&path).unwrap();
    assert_eq!(
        report.error_count, 0,
        "02_buck_3v3.mao should have 0 errors: {:?}",
        report.diagnostics
    );
    assert_eq!(
        report.warning_count, 0,
        "02_buck_3v3.mao should have 0 warnings: {:?}",
        report.diagnostics
    );
    assert!(report.passed);
}

#[test]
fn e2e_03_usb_mcu() {
    let path = example_path("03_usb_mcu.mao");
    assert!(
        path.exists(),
        "example file not found: {}",
        path.display()
    );
    let (_netlist, report) = check_mao_file(&path).unwrap();
    assert_eq!(
        report.error_count, 0,
        "03_usb_mcu.mao should have 0 errors: {:?}",
        report.diagnostics
    );
    assert_eq!(
        report.warning_count, 0,
        "03_usb_mcu.mao should have 0 warnings: {:?}",
        report.diagnostics
    );
    assert!(report.passed);
}
