use std::path::Path;
use std::process::Command;

use j2e_core::ast::PinElecType;
use j2e_core::erc::Severity;
use j2e_parts::error::PartsError;
use j2e_parts::mao_part::parse_mao_part_str;
use j2e_parts::resolver::PartResolver;

#[test]
fn bug004_pins_single_unit_wrapper_and_elec_type_override() {
    let yaml = r#"
mao_part: "0.1"
name: "TPS54331DR"
description: "3.5V to 28V Input, 3A Step-Down Converter"
mpn: "TPS54331DR"
manufacturer: "Texas Instruments"
lcsc: "C9865"
datasheet: "https://www.ti.com/lit/gpn/tps54331"
footprint: "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm"

pins:
  power_in:
    - { num: "2", name: "VIN" }
  power_gnd:
    - { num: "6", name: "GND" }
  inputs:
    - { num: "5", name: "ENA" }
    - { num: "4", name: "VSENSE" }
    - { num: "3", name: "SS" }
    - { num: "7", name: "COMP" }
  outputs:
    - { num: "1", name: "BOOT", type: "passive" }
    - { num: "8", name: "PH",   type: "power_out" }
"#;

    let part = parse_mao_part_str(yaml).expect("should parse single-unit pins wrapper");
    assert_eq!(part.unit_count, 1);

    assert_eq!(part.pins.len(), 8);
    for pin in &part.pins {
        assert_eq!(pin.unit, 1, "all pins should be on unit 1");
    }

    let boot = part
        .pins
        .iter()
        .find(|p| p.name == "BOOT")
        .expect("BOOT pin should exist");
    assert_eq!(boot.elec_type, PinElecType::Passive);

    let ph = part
        .pins
        .iter()
        .find(|p| p.name == "PH")
        .expect("PH pin should exist");
    assert_eq!(ph.elec_type, PinElecType::PowerOut);

    let vin = part
        .pins
        .iter()
        .find(|p| p.name == "VIN")
        .expect("VIN pin should exist");
    assert_eq!(vin.elec_type, PinElecType::PowerIn);

    let ena = part
        .pins
        .iter()
        .find(|p| p.name == "ENA")
        .expect("ENA pin should exist");
    assert_eq!(ena.elec_type, PinElecType::Input);
}

#[test]
fn bug004_duplicate_pin_number_rejected_unless_shared() {
    // Case 1: Duplicate physical num in single-unit pins without shared
    let yaml_dup_single = r#"
mao_part: "0.1"
name: "DUP_TEST"
pins:
  power_in:
    - { num: "1", name: "VIN" }
  inputs:
    - { num: "1", name: "ENA" }
"#;
    let err = parse_mao_part_str(yaml_dup_single).expect_err("should reject duplicate num");
    match err {
        PartsError::DuplicatePinNumber { num } => assert_eq!(num, "1"),
        other => panic!("expected DuplicatePinNumber, got {other:?}"),
    }

    // Case 2: Duplicate physical num across units without shared
    let yaml_dup_units = r#"
mao_part: "0.1"
name: "DUP_UNITS_TEST"
units:
  1:
    power_in:
      - { num: "1", name: "VIN" }
  2:
    inputs:
      - { num: "1", name: "ENA" }
"#;
    let err = parse_mao_part_str(yaml_dup_units).expect_err("should reject duplicate num across units");
    match err {
        PartsError::DuplicatePinNumber { num } => assert_eq!(num, "1"),
        other => panic!("expected DuplicatePinNumber, got {other:?}"),
    }

    // Case 3: Duplicate physical num with shared: true is allowed
    let yaml_shared = r#"
mao_part: "0.1"
name: "SHARED_TEST"
pins:
  power_in:
    - { num: "EP", name: "VIN" }
  power_gnd:
    - { num: "EP", name: "GND", shared: true }
"#;
    let part = parse_mao_part_str(yaml_shared).expect("shared duplicate should be allowed");
    let ep_pins: Vec<_> = part.pins.iter().filter(|p| p.number == "EP").collect();
    assert_eq!(ep_pins.len(), 2, "should contain both EP pins");
}

#[test]
fn bug005_erc003_invalid_no_connect_explicit_pins() {
    let mao = r#"
mao: "0.1"
project: "test_erc003"
rails:
  VCC_3V3: { voltage: "3.3V" }
  GND: { reference: true }
parts:
  J1:
    type: "conn"
    pins: ["VCC", "GND", "TX", "RX"]
    no_connect: ["BOGUS_PIN"]
  R1:
    type: "res"
    val: "10k"
    pkg: "0402"
nets:
  - "rail(VCC_3V3) --> J1.VCC"
  - "J1.GND --> rail(GND)"
  - "J1.TX --[UART_TX]--> R1.1"
  - "R1.2 --> rail(GND)"
"#;

    let (doc, stmts) = j2e_core::parse_mao_str(mao).expect("should parse mao");
    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);

    let report = j2e_core::run_erc(&netlist);
    assert!(!report.passed, "report should not pass due to ERC003");
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| {
                d.code == "ERC003"
                    && d.severity == Severity::Error
                    && d.target.as_deref() == Some("J1.BOGUS_PIN")
            }),
        "should have ERC003 for J1.BOGUS_PIN, diagnostics: {:?}",
        report.diagnostics
    );
}

#[test]
fn bug005_erc003_invalid_no_connect_catalog_part() {
    let mao_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mocks/valid_64pin_mcu_banks.mao");

    let (mut doc, stmts) = j2e_core::parse_mao_file(&mao_path).expect("should parse mao file");
    doc.parts
        .get_mut("U1")
        .expect("U1 should exist")
        .no_connect
        .extend(["NO_SUCH_PIN".to_string(), "OSC_IN".to_string()]);

    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);

    let resolver = PartResolver::for_mao_path(&mao_path);
    let catalog = resolver.build_erc_catalog(&netlist);
    let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);

    assert!(!report.passed, "report should not pass due to ERC003");
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| {
                d.code == "ERC003"
                    && d.severity == Severity::Error
                    && d.target.as_deref() == Some("U1.NO_SUCH_PIN")
            }),
        "should have ERC003 for U1.NO_SUCH_PIN, diagnostics: {:?}",
        report.diagnostics
    );

    // VBAT should NOT trigger ERC003
    assert!(
        !report
            .diagnostics
            .iter()
            .any(|d| {
                d.code == "ERC003"
                    && d.severity == Severity::Error
                    && d.target.as_deref() == Some("U1.VBAT")
            }),
        "VBAT should not trigger ERC003"
    );

    // OSC_IN should NOT trigger ERC003
    assert!(
        !report
            .diagnostics
            .iter()
            .any(|d| {
                d.code == "ERC003"
                    && d.severity == Severity::Error
                    && d.target.as_deref() == Some("U1.OSC_IN")
            }),
        "OSC_IN should not trigger ERC003"
    );
}

#[test]
fn bug006_cli_check_erc009_and_erc010() {
    fn run_j2e_check(rel_mao: &str) -> std::process::Output {
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("should find workspace root");

        let mao_path = workspace_root.join(rel_mao);

        let bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().and_then(|d| d.parent()).map(|d| d.join("j2e")))
            .filter(|p| p.is_file())
            .or_else(|| {
                let alt = workspace_root.join("target/debug/j2e");
                if alt.is_file() {
                    Some(alt)
                } else {
                    None
                }
            });

        match bin {
            Some(bin) => Command::new(&bin)
                .args(["check", mao_path.to_str().unwrap()])
                .output()
                .expect("should run j2e check"),
            None => Command::new("cargo")
                .args(["run", "-q", "-p", "j2e-cli", "--", "check", mao_path.to_str().unwrap()])
                .current_dir(workspace_root)
                .output()
                .expect("should run cargo j2e check"),
        }
    }

    // ERC009: Output conflict
    let output = run_j2e_check("examples/mocks/err_erc009_output_conflict.mao");
    assert!(
        !output.status.success(),
        "j2e check should fail for ERC009"
    );
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("ERC009"),
        "output should contain ERC009, got: {combined}"
    );

    // ERC010: Unpowered VDD
    let output = run_j2e_check("examples/mocks/err_erc010_unpowered_vdd.mao");
    assert!(
        output.status.success(),
        "j2e check should succeed for ERC010 (warning only)"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("ERC010"),
        "stdout should contain ERC010, got: {stdout}"
    );
    assert!(
        stdout.contains("WARN"),
        "stdout should contain WARN, got: {stdout}"
    );
}
