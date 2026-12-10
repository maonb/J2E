use std::path::Path;

use j2e_core::ast::PartDef;
use j2e_parts::{
    ai_digest, load_mao_part_file, parse_kicad_sym_str, parse_mao_part_str, resolve_smart_default,
    PartResolver, PartsError, PinElecType,
};

fn mock_path(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mocks").join(rel)
}

// ---------------------------------------------------------------------------
// 1. .mao.part parsing
// ---------------------------------------------------------------------------

#[test]
fn mao_part_valid_multi_unit() {
    let yaml = r#"
mao_part: "0.1"
name: STM32G071
mpn: STM32G071CBT6
lcsc: C123456
footprint: Package_QFP:LQFP-48_7x7mm_P0.5mm
units:
  1:
    title: Core
    power_in:
      - { num: "1", name: VDD, alt: [VCC] }
    power_gnd:
      - { num: "2", name: VSS }
    inputs:
      - { num: "3", name: PA0, alt: [ADC1_IN0], swap: analog }
  2:
    title: IO
    outputs:
      - { num: "4", name: PA1 }
  3:
    title: Clock
    io:
      - { num: "5", name: PC14, side: left }
"#;
    let part = parse_mao_part_str(yaml).unwrap();
    assert_eq!(part.canonical_uri, "local:STM32G071");
    assert_eq!(part.kicad_lib_id, "j2e_project:STM32G071");
    assert_eq!(part.mpn.as_deref(), Some("STM32G071CBT6"));
    assert_eq!(part.lcsc.as_deref(), Some("C123456"));
    assert_eq!(
        part.default_footprint.as_deref(),
        Some("Package_QFP:LQFP-48_7x7mm_P0.5mm")
    );
    assert_eq!(part.unit_count, 3);

    let vdd = part.find_pin("VDD").unwrap();
    assert_eq!(vdd.unit, 1);
    assert_eq!(vdd.unit_title.as_deref(), Some("Core"));
    assert_eq!(vdd.elec_type, PinElecType::PowerIn);
    assert_eq!(vdd.preferred_side.as_deref(), Some("top"));

    let pa0 = part.find_pin("PA0").unwrap();
    assert_eq!(pa0.alt_names, vec!["ADC1_IN0".to_string()]);
    assert_eq!(pa0.swap_group.as_deref(), Some("analog"));
    assert_eq!(pa0.preferred_side.as_deref(), Some("left"));

    // find by number
    assert!(part.find_pin("4").is_some());
    // find by alt name
    assert!(part.find_pin("ADC1_IN0").is_some());
    // explicit side override
    assert_eq!(part.find_pin("PC14").unwrap().preferred_side.as_deref(), Some("left"));
}

#[test]
fn mao_part_flat_unit_fallback() {
    let yaml = r#"
mao_part: "0.1"
name: FlatMCU
power_in:
  - { num: "1", name: VDD }
power_gnd:
  - { num: "2", name: VSS }
inputs:
  - { num: "3", name: IN1 }
outputs:
  - { num: "4", name: OUT1 }
passive:
  - { num: "5", name: NC1 }
"#;
    let part = parse_mao_part_str(yaml).unwrap();
    assert_eq!(part.unit_count, 1);
    assert!(part.pins.iter().all(|p| p.unit == 1));
    assert_eq!(part.pins.len(), 5);
}

#[test]
fn mao_part_unsupported_version() {
    let yaml = r#"
mao_part: "0.2"
name: X
"#;
    let err = parse_mao_part_str(yaml).unwrap_err();
    assert!(matches!(
        err,
        PartsError::UnsupportedVersion { found } if found == "0.2"
    ));
}

#[test]
fn mao_part_zero_xy_violation() {
    for key in ["x", "y", "pos", "coords", "rotation", "segments"] {
        let yaml = format!(
            r#"
mao_part: "0.1"
name: Bad
units:
  1:
    power_in:
      - {{ num: "1", name: VDD, {key}: 0 }}
"#
        );
        let err = parse_mao_part_str(&yaml).unwrap_err();
        assert!(
            matches!(err, PartsError::ZeroXyViolation { key: ref k } if k == key),
            "expected ZeroXyViolation for {key}, got {err:?}"
        );
    }
}

#[test]
fn mao_part_mock_stm32g071() {
    let part = load_mao_part_file(&mock_path("parts/stm32g071_64pin.mao.part")).unwrap();
    assert_eq!(part.unit_count, 3);
    let nums: std::collections::HashSet<_> = part.pins.iter().map(|p| p.number.clone()).collect();
    assert_eq!(nums.len(), 64);
    for i in 1..=64 {
        assert!(nums.contains(&i.to_string()), "missing pin {i}");
    }
}

#[test]
fn mao_part_mock_100pin_lqfp() {
    let part = load_mao_part_file(&mock_path("parts/mcu_100pin_lqfp.mao.part")).unwrap();
    assert_eq!(part.unit_count, 4);
    let nums: std::collections::HashSet<_> = part.pins.iter().map(|p| p.number.clone()).collect();
    assert_eq!(nums.len(), 100);
    for i in 1..=100 {
        assert!(nums.contains(&i.to_string()), "missing pin {i}");
    }
}

// ---------------------------------------------------------------------------
// 2. .kicad_sym parsing
// ---------------------------------------------------------------------------

#[test]
fn kicad_sym_single_unit() {
    let content = r#"
(kicad_symbol_lib (version 20211014) (generator kicad_symbol_editor)
  (symbol "U1" (in_bom yes) (on_board yes)
    (property "Footprint" "Package_QFP:LQFP-48")
    (property "Datasheet" "http://x")
    (property "MPN" "STM32")
    (property "LCSC" "C1")
    (symbol "U1_1_1" (pin power_in (at 0 5 270) (length 1.27)
      (name "VDD") (number "1"))
      (pin input (at -5 0 0) (length 1.27)
        (name "IN") (number "2"))
      (pin output (at 0 -5 90) (length 1.27)
        (name "OUT") (number "3"))
      (pin bidirectional (at 5 0 180) (length 1.27)
        (name "IO") (number "4")))
  )
)
"#;
    let part = parse_kicad_sym_str("MyLib", "U1", content).unwrap();
    assert_eq!(part.default_footprint.as_deref(), Some("Package_QFP:LQFP-48"));
    assert_eq!(part.mpn.as_deref(), Some("STM32"));
    assert_eq!(part.lcsc.as_deref(), Some("C1"));
    assert_eq!(part.unit_count, 1);
    assert!(part.raw_kicad_symbol_sexpr.is_some());

    let vdd = part.find_pin("VDD").unwrap();
    assert_eq!(vdd.number, "1");
    assert_eq!(vdd.elec_type, PinElecType::PowerIn);
    assert_eq!(vdd.preferred_side.as_deref(), Some("top")); // angle 270
    assert_eq!(part.find_pin("IN").unwrap().preferred_side.as_deref(), Some("left")); // 0
    assert_eq!(part.find_pin("OUT").unwrap().preferred_side.as_deref(), Some("bottom")); // 90
    assert_eq!(part.find_pin("IO").unwrap().preferred_side.as_deref(), Some("right")); // 180
}

#[test]
fn kicad_sym_multi_unit_de_morgan_skipped() {
    let content = r#"
(kicad_symbol_lib (version 20211014) (generator kicad_symbol_editor)
  (symbol "AND2" (in_bom yes) (on_board yes)
    (symbol "AND2_1_1" (pin input (at -5 1 0) (length 1.27)
        (name "A") (number "1"))
      (pin input (at -5 -1 0) (length 1.27)
        (name "B") (number "2"))
      (pin output (at 5 0 180) (length 1.27)
        (name "Y") (number "3")))
    (symbol "AND2_1_2" (pin input (at -5 1 0) (length 1.27)
        (name "A") (number "1")))
    (symbol "AND2_2_1" (pin input (at -5 1 0) (length 1.27)
        (name "C") (number "4")))
  )
)
"#;
    let part = parse_kicad_sym_str("MyLib", "AND2", content).unwrap();
    assert_eq!(part.unit_count, 2);
    // unit 1 pins: A(1), B(2), Y(3); unit 2 pin: C(4). De Morgan style 2 skipped.
    assert!(part.find_pin("A").is_some());
    assert!(part.find_pin("B").is_some());
    assert!(part.find_pin("Y").is_some());
    assert!(part.find_pin("C").is_some());
    // No duplicate "A" from style 2: count of pins named A == 1
    let a_count = part.pins.iter().filter(|p| p.name == "A").count();
    assert_eq!(a_count, 1);
}

#[test]
fn kicad_sym_extends_inheritance() {
    let content = r#"
(kicad_symbol_lib (version 20211014) (generator kicad_symbol_editor)
  (symbol "Parent" (in_bom yes) (on_board yes)
    (property "Footprint" "FP_PARENT")
    (property "MPN" "PARENT_MPN")
    (symbol "Parent_1_1" (pin power_in (at 0 5 180) (length 1.27)
        (name "VDD") (number "1"))
      (pin input (at -5 0 0) (length 1.27)
        (name "IN") (number "2")))
  )
  (symbol "Child" (in_bom yes) (on_board yes)
    (extends "Parent")
    (property "Footprint" "FP_CHILD")
    (property "MPN" "CHILD_MPN")
  )
)
"#;
    let part = parse_kicad_sym_str("MyLib", "Child", content).unwrap();
    // Inherits pins from parent
    assert!(part.find_pin("VDD").is_some());
    assert!(part.find_pin("IN").is_some());
    // Overrides properties
    assert_eq!(part.default_footprint.as_deref(), Some("FP_CHILD"));
    assert_eq!(part.mpn.as_deref(), Some("CHILD_MPN"));
    // Retains child's own raw sexpr
    assert!(part.raw_kicad_symbol_sexpr.as_deref().unwrap().contains("Child"));
}

#[test]
fn kicad_sym_not_found() {
    let content = r#"
(kicad_symbol_lib (version 20211014) (generator kicad_symbol_editor)
  (symbol "A" (in_bom yes) (on_board yes))
)
"#;
    let err = parse_kicad_sym_str("MyLib", "Missing", content).unwrap_err();
    assert!(matches!(err, PartsError::NotFound(_)));
}

#[test]
fn kicad_sym_cyclic_extends() {
    let content = r#"
(kicad_symbol_lib (version 20211014) (generator kicad_symbol_editor)
  (symbol "A" (in_bom yes) (on_board yes) (extends "B"))
  (symbol "B" (in_bom yes) (on_board yes) (extends "A"))
)
"#;
    let err = parse_kicad_sym_str("MyLib", "A", content).unwrap_err();
    assert!(matches!(err, PartsError::SExprParse { .. }));
}

// ---------------------------------------------------------------------------
// 3. Smart Passive Defaults
// ---------------------------------------------------------------------------

#[test]
fn smart_default_res_0402() {
    let part = PartDef {
        part_type: Some("res".to_string()),
        pkg: Some("0402".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("R1", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Device:R");
    assert_eq!(
        r.default_footprint.as_deref(),
        Some("Resistor_SMD:R_0402_1005Metric")
    );
    assert_eq!(r.pins.len(), 2);
    assert!(r.pins.iter().all(|p| p.elec_type == PinElecType::Passive));
}

#[test]
fn smart_default_cap_0603() {
    let part = PartDef {
        part_type: Some("cap".to_string()),
        pkg: Some("0603".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("C1", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Device:C");
    assert_eq!(
        r.default_footprint.as_deref(),
        Some("Capacitor_SMD:C_0603_1608Metric")
    );
}

#[test]
fn smart_default_ind() {
    let part = PartDef {
        part_type: Some("ind".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("L1", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Device:L");
    assert_eq!(
        r.default_footprint.as_deref(),
        Some("Inductor_SMD:L_0603_1608Metric")
    );
}

#[test]
fn smart_default_diode() {
    let part = PartDef {
        part_type: Some("diode".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("D1", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Device:D");
    assert_eq!(r.default_footprint.as_deref(), Some("Diode_SMD:D_SOD-123"));
    assert_eq!(r.pins[0].name, "K");
    assert_eq!(r.pins[1].name, "A");
}

#[test]
fn smart_default_led() {
    let part = PartDef {
        part_type: Some("led".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("LED1", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Device:LED");
    assert_eq!(
        r.default_footprint.as_deref(),
        Some("LED_SMD:LED_0603_1608Metric")
    );
}

#[test]
fn smart_default_nfet() {
    let part = PartDef {
        part_type: Some("nfet".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("Q1", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Device:Q_NMOS_GSD");
    assert_eq!(r.pins[0].name, "G");
    assert_eq!(r.pins[0].elec_type, PinElecType::Input);
}

#[test]
fn smart_default_pfet() {
    let part = PartDef {
        part_type: Some("pfet".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("Q2", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Device:Q_PMOS_GSD");
}

#[test]
fn smart_default_conn_explicit_pins() {
    let part = PartDef {
        part_type: Some("conn".to_string()),
        pins: vec!["1".to_string(), "2".to_string(), "3".to_string()],
        ..PartDef::default()
    };
    let r = resolve_smart_default("J1", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Connector_Generic:Conn_01x03");
    assert_eq!(r.pins.len(), 3);
}

#[test]
fn smart_default_conn_empty_pins() {
    let part = PartDef {
        part_type: Some("conn".to_string()),
        ..PartDef::default()
    };
    let r = resolve_smart_default("J2", &part).unwrap();
    assert_eq!(r.canonical_uri, "kicad:Connector_Generic:Conn_01x02");
    assert_eq!(r.pins.len(), 2);
}

// ---------------------------------------------------------------------------
// 4. PartResolver & ai_digest
// ---------------------------------------------------------------------------

#[test]
fn resolver_local_and_mpn_and_kicad_fallback() {
    let tmp = std::env::temp_dir().join(format!("j2e_parts_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let mao = r#"
mao_part: "0.1"
name: MyChip
mpn: ABC123
footprint: FP_X
power_in:
  - { num: "1", name: VDD }
"#;
    std::fs::write(tmp.join("MyChip.mao.part"), mao).unwrap();

    let mut resolver = PartResolver::new();
    resolver.kicad_symbol_dirs.clear();
    resolver.add_part_dir(&tmp);

    // local: resolution
    let local_part = PartDef {
        lib: Some("local:MyChip".to_string()),
        ..PartDef::default()
    };
    let resolved = resolver.resolve_part("U1", &local_part).unwrap();
    assert_eq!(resolved.canonical_uri, "local:MyChip");

    // mpn: case-insensitive
    let mpn_part = PartDef {
        lib: Some("mpn:abc123".to_string()),
        ..PartDef::default()
    };
    let resolved = resolver.resolve_part("U2", &mpn_part).unwrap();
    assert_eq!(resolved.mpn.as_deref(), Some("ABC123"));

    // kicad:Device:R fallback when kicad dirs empty
    let r_part = PartDef {
        lib: Some("kicad:Device:R".to_string()),
        part_type: Some("res".to_string()),
        pkg: Some("0402".to_string()),
        ..PartDef::default()
    };
    let resolved = resolver.resolve_part("R1", &r_part).unwrap();
    assert_eq!(resolved.canonical_uri, "kicad:Device:R");

    // omitted lib: Smart Default (type-based)
    let smart_part = PartDef {
        part_type: Some("cap".to_string()),
        pkg: Some("0603".to_string()),
        ..PartDef::default()
    };
    let resolved = resolver.resolve_part("C1", &smart_part).unwrap();
    assert_eq!(resolved.canonical_uri, "kicad:Device:C");

    // omitted lib: Smart Default (refdes-inferred)
    let refdes_part = PartDef {
        pkg: Some("0402".to_string()),
        ..PartDef::default()
    };
    let resolved = resolver.resolve_part("R9", &refdes_part).unwrap();
    assert_eq!(resolved.canonical_uri, "kicad:Device:R");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn resolver_custom_kicad_dir() {
    let tmp = std::env::temp_dir().join(format!("j2e_parts_kicad_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let sym = r#"
(kicad_symbol_lib (version 20211014) (generator kicad_symbol_editor)
  (symbol "Custom" (in_bom yes) (on_board yes)
    (property "MPN" "CUSTOM_MPN")
    (symbol "Custom_1_1" (pin power_in (at 0 5 180) (length 1.27)
        (name "VDD") (number "1")))
  )
)
"#;
    std::fs::write(tmp.join("Custom.kicad_sym"), sym).unwrap();

    let mut resolver = PartResolver::new();
    resolver.kicad_symbol_dirs.clear();
    resolver.add_kicad_dir(&tmp);

    let part = PartDef {
        lib: Some("kicad:Custom:Custom".to_string()),
        ..PartDef::default()
    };
    let resolved = resolver.resolve_part("U1", &part).unwrap();
    assert_eq!(resolved.mpn.as_deref(), Some("CUSTOM_MPN"));
    assert!(resolved.find_pin("VDD").is_some());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn ai_digest_structure_and_truncation() {
    let mut part = j2e_parts::ResolvedPart {
        canonical_uri: "local:Big".to_string(),
        kicad_lib_id: "j2e_project:Big".to_string(),
        mpn: Some("MPN1".to_string()),
        lcsc: Some("LCSC1".to_string()),
        datasheet: None,
        default_footprint: Some("FP".to_string()),
        unit_count: 1,
        pins: Vec::new(),
        raw_kicad_symbol_sexpr: None,
        footprint_geom: None,
    };
    // 15 power_in pins to trigger truncation
    for i in 1..=15 {
        part.pins.push(j2e_parts::ResolvedPin {
            number: i.to_string(),
            name: format!("P{i}"),
            alt_names: Vec::new(),
            elec_type: PinElecType::PowerIn,
            unit: 1,
            unit_title: None,
            swap_group: None,
            preferred_side: None,
        });
    }
    let digest = ai_digest(&part);
    assert!(digest.contains("PART:"));
    assert!(digest.contains("ID:"));
    assert!(digest.contains("FOOTPRINT:"));
    assert!(digest.contains("PINS:"));
    assert!(digest.contains("UNITS:"));
    assert!(digest.contains("PWR_IN:"));
    assert!(digest.contains("... (+3 more)"));
}

// ---------------------------------------------------------------------------
// 5. Mock .mao + PartResolver::for_mao_path + run_erc_with_catalog
// ---------------------------------------------------------------------------

#[test]
fn e2c_valid_64pin_mcu_banks() {
    let mao_path = mock_path("valid_64pin_mcu_banks.mao");
    let resolver = PartResolver::for_mao_path(&mao_path);
    let (doc, stmts) = j2e_core::parse_mao_file(&mao_path).unwrap();
    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);
    let catalog = resolver.build_erc_catalog(&netlist);
    let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);
    assert_eq!(report.error_count, 0, "errors: {:?}", report.diagnostics);
    assert_eq!(report.warning_count, 0, "warnings: {:?}", report.diagnostics);
    assert!(report.passed);
}

#[test]
fn e2c_valid_100pin_mcu_full_pins() {
    let mao_path = mock_path("valid_100pin_mcu_full_pins.mao");
    let resolver = PartResolver::for_mao_path(&mao_path);
    let (doc, stmts) = j2e_core::parse_mao_file(&mao_path).unwrap();
    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);
    let catalog = resolver.build_erc_catalog(&netlist);
    let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);
    assert_eq!(report.error_count, 0, "errors: {:?}", report.diagnostics);
    assert_eq!(report.warning_count, 0, "warnings: {:?}", report.diagnostics);
    assert!(report.passed);
}

#[test]
fn e2c_erc009_output_conflict() {
    let mao_path = mock_path("err_erc009_output_conflict.mao");
    let resolver = PartResolver::for_mao_path(&mao_path);
    let (doc, stmts) = j2e_core::parse_mao_file(&mao_path).unwrap();
    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);
    let catalog = resolver.build_erc_catalog(&netlist);
    let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);
    assert!(!report.passed);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == "ERC009"),
        "expected ERC009, got {:?}",
        report.diagnostics
    );
}

#[test]
fn e2c_erc010_unpowered_vdda() {
    let mao_path = mock_path("err_erc010_unpowered_vdd.mao");
    let resolver = PartResolver::for_mao_path(&mao_path);
    let (doc, stmts) = j2e_core::parse_mao_file(&mao_path).unwrap();
    let netlist = j2e_core::netlist::compile_netlist(&doc, &stmts);
    let catalog = resolver.build_erc_catalog(&netlist);
    let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == "ERC010" && d.target.as_deref() == Some("U1.VDDA")),
        "expected ERC010 on U1.VDDA, got {:?}",
        report.diagnostics
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == "ERC010" && d.severity == j2e_core::erc::Severity::Warning)
            && report.error_count == 0
    );
}
