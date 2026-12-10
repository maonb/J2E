use indexmap::IndexMap;
use j2e_core::ast::{MaoDocument, PartDef, PinElecType, PinInfo};
use j2e_core::erc::{run_erc_with_catalog, Severity};
use j2e_core::compile_mao_str;

fn make_catalog_u1() -> IndexMap<String, Vec<PinInfo>> {
    let mut catalog = IndexMap::new();
    catalog.insert(
        "U1".to_string(),
        vec![PinInfo {
            number: "26".to_string(),
            name: "PA13".to_string(),
            alt_names: vec!["SWDIO".to_string()],
            elec_type: PinElecType::Bidirectional,
        }],
    );
    catalog
}

#[test]
fn test_no_connect_deserialization() {
    let yaml = r#"
mao: "0.1"
project: test
parts:
  U1:
    no_connect: ["VBAT", "NC1"]
"#;
    let doc: MaoDocument = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(doc.parts["U1"].no_connect, vec!["VBAT".to_string(), "NC1".to_string()]);
}

#[test]
fn test_no_connect_serialization_empty() {
    let part = PartDef { no_connect: vec![], ..PartDef::default() };
    let yaml = serde_yaml::to_string(&part).unwrap();
    assert!(!yaml.contains("no_connect"));
}

#[test]
fn test_no_connect_serialization_non_empty() {
    let part = PartDef {
        no_connect: vec!["VBAT".to_string(), "NC1".to_string()],
        ..PartDef::default()
    };
    let yaml = serde_yaml::to_string(&part).unwrap();
    assert!(yaml.contains("no_connect"));

    let deserialized: PartDef = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(deserialized.no_connect, vec!["VBAT".to_string(), "NC1".to_string()]);
}

#[test]
fn test_erc003_valid_pins() {
    let yaml = r#"
mao: "0.1"
project: test
rails:
  GND:
    reference: true
parts:
  U1: {}
nets:
  - "U1.PA13 --> rail(GND)"
  - "U1.26 --> rail(GND)"
  - "U1.SWDIO --> rail(GND)"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    let catalog = make_catalog_u1();
    let report = run_erc_with_catalog(&netlist, &catalog);
    assert_eq!(report.error_count, 0);
    assert!(!report.diagnostics.iter().any(|d| d.code == "ERC003"));
}

#[test]
fn test_erc003_invalid_pin() {
    let yaml = r#"
mao: "0.1"
project: test
rails:
  GND:
    reference: true
parts:
  U1: {}
nets:
  - "U1.NONEXISTENT --> rail(GND)"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    let catalog = make_catalog_u1();
    let report = run_erc_with_catalog(&netlist, &catalog);
    assert!(report.diagnostics.iter().any(|d| d.code == "ERC003" && d.severity == Severity::Error));
}

#[test]
fn test_erc009_output_conflict() {
    let yaml = r#"
mao: "0.1"
project: test
rails:
  GND:
    reference: true
parts:
  U1: {}
  U2: {}
nets:
  - "U1.OUT1 --> U2.OUT2"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    
    let mut catalog = IndexMap::new();
    catalog.insert(
        "U1".to_string(),
        vec![PinInfo {
            number: "1".to_string(),
            name: "OUT1".to_string(),
            alt_names: vec![],
            elec_type: PinElecType::Output,
        }],
    );
    catalog.insert(
        "U2".to_string(),
        vec![PinInfo {
            number: "1".to_string(),
            name: "OUT2".to_string(),
            alt_names: vec![],
            elec_type: PinElecType::Output,
        }],
    );
    
    let report = run_erc_with_catalog(&netlist, &catalog);
    assert!(!report.passed);
    assert!(report.diagnostics.iter().any(|d| d.code == "ERC009" && d.severity == Severity::Error));
}

#[test]
fn test_erc009_power_out_conflict() {
    let yaml = r#"
mao: "0.1"
project: test
rails:
  GND:
    reference: true
parts:
  U1: {}
  U2: {}
nets:
  - "U1.POW1 --> U2.POW2"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    
    let mut catalog = IndexMap::new();
    catalog.insert(
        "U1".to_string(),
        vec![PinInfo {
            number: "1".to_string(),
            name: "POW1".to_string(),
            alt_names: vec![],
            elec_type: PinElecType::PowerOut,
        }],
    );
    catalog.insert(
        "U2".to_string(),
        vec![PinInfo {
            number: "1".to_string(),
            name: "POW2".to_string(),
            alt_names: vec![],
            elec_type: PinElecType::PowerOut,
        }],
    );
    
    let report = run_erc_with_catalog(&netlist, &catalog);
    assert!(!report.passed);
    assert!(report.diagnostics.iter().any(|d| d.code == "ERC009" && d.severity == Severity::Error));
}

#[test]
fn test_erc010_unconnected_power_in() {
    let yaml = r#"
mao: "0.1"
project: test
rails:
  GND:
    reference: true
parts:
  U1: {}
nets:
  - "U1.OTHER --> rail(GND)"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    
    let mut catalog = IndexMap::new();
    catalog.insert(
        "U1".to_string(),
        vec![
            PinInfo {
                number: "1".to_string(),
                name: "VDDA".to_string(),
                alt_names: vec![],
                elec_type: PinElecType::PowerIn,
            },
            PinInfo {
                number: "2".to_string(),
                name: "OTHER".to_string(),
                alt_names: vec![],
                elec_type: PinElecType::Input,
            },
        ],
    );
    
    let report = run_erc_with_catalog(&netlist, &catalog);
    assert!(report.diagnostics.iter().any(|d| {
        d.code == "ERC010" && d.severity == Severity::Warning && d.target == Some("U1.VDDA".to_string())
    }));
}

#[test]
fn test_erc010_connected_power_in() {
    let yaml = r#"
mao: "0.1"
project: test
rails:
  GND:
    reference: true
  VCC:
    voltage: "3.3V"
parts:
  U1: {}
nets:
  - "U1.VDDA --> rail(VCC)"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    
    let mut catalog = IndexMap::new();
    catalog.insert(
        "U1".to_string(),
        vec![PinInfo {
            number: "1".to_string(),
            name: "VDDA".to_string(),
            alt_names: vec![],
            elec_type: PinElecType::PowerIn,
        }],
    );
    
    let report = run_erc_with_catalog(&netlist, &catalog);
    assert_eq!(report.error_count, 0);
    assert_eq!(report.warning_count, 0);
}

#[test]
fn test_erc010_no_connect_power_in() {
    let yaml = r#"
mao: "0.1"
project: test
rails:
  GND:
    reference: true
parts:
  U1:
    no_connect: ["VDDA"]
nets:
  - "U1.OTHER --> rail(GND)"
"#;
    let netlist = compile_mao_str(yaml).unwrap();
    
    let mut catalog = IndexMap::new();
    catalog.insert(
        "U1".to_string(),
        vec![
            PinInfo {
                number: "1".to_string(),
                name: "VDDA".to_string(),
                alt_names: vec![],
                elec_type: PinElecType::PowerIn,
            },
            PinInfo {
                number: "2".to_string(),
                name: "OTHER".to_string(),
                alt_names: vec![],
                elec_type: PinElecType::Input,
            },
        ],
    );
    
    let report = run_erc_with_catalog(&netlist, &catalog);
    assert_eq!(report.error_count, 0);
    assert_eq!(report.warning_count, 0);
}
