use std::path::Path;

use j2e_core::netlist::Netlist;
use j2e_sch_layout::scene::{Orientation, SchematicScene};
use j2e_sch_layout::{layout_schematic, render_svg};

fn example_path(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn load_netlist(name: &str) -> Netlist {
    let path = example_path(name);
    let (netlist, _report) = j2e_core::check_mao_file(&path)
        .unwrap_or_else(|e| panic!("Failed to load example {}: {}", name, e));
    netlist
}

fn assert_all_parts_placed(scene: &SchematicScene, netlist: &Netlist) {
    for refdes in netlist.parts.keys() {
        assert!(
            scene.symbols.iter().any(|s| &s.refdes == refdes),
            "Part {} not placed in scene",
            refdes
        );
    }
}

fn assert_no_overlap(scene: &SchematicScene) {
    for i in 0..scene.symbols.len() {
        for j in (i + 1)..scene.symbols.len() {
            let a = &scene.symbols[i].bounds;
            let b = &scene.symbols[j].bounds;
            assert!(
                !a.overlaps(b),
                "Symbols {} and {} overlap: {:?} vs {:?}",
                scene.symbols[i].refdes,
                scene.symbols[j].refdes,
                a,
                b
            );
        }
    }
}

fn assert_orthogonal_wires(scene: &SchematicScene) {
    for wire in &scene.wires {
        for pair in wire.points.windows(2) {
            let p1 = pair[0];
            let p2 = pair[1];
            let dx = (p1.x - p2.x).abs();
            let dy = (p1.y - p2.y).abs();
            assert!(
                dx < 0.01 || dy < 0.01,
                "Wire {} has non-orthogonal segment: ({}, {}) -> ({}, {})",
                wire.net,
                p1.x,
                p1.y,
                p2.x,
                p2.y
            );
        }
    }
}

#[test]
fn test_01_led_blink_places_all_parts() {
    let netlist = load_netlist("01_led_blink.mao");
    let scene = layout_schematic(&netlist);
    assert_all_parts_placed(&scene, &netlist);
}

#[test]
fn test_01_led_blink_no_overlap() {
    let netlist = load_netlist("01_led_blink.mao");
    let scene = layout_schematic(&netlist);
    assert_no_overlap(&scene);
}

#[test]
fn test_01_led_blink_orthogonal_wires() {
    let netlist = load_netlist("01_led_blink.mao");
    let scene = layout_schematic(&netlist);
    assert_orthogonal_wires(&scene);
}

#[test]
fn test_02_buck_3v3_places_all_parts() {
    let netlist = load_netlist("02_buck_3v3.mao");
    let scene = layout_schematic(&netlist);
    assert_all_parts_placed(&scene, &netlist);
}

#[test]
fn test_02_buck_3v3_no_overlap() {
    let netlist = load_netlist("02_buck_3v3.mao");
    let scene = layout_schematic(&netlist);
    assert_no_overlap(&scene);
}

#[test]
fn test_02_buck_3v3_orthogonal_wires() {
    let netlist = load_netlist("02_buck_3v3.mao");
    let scene = layout_schematic(&netlist);
    assert_orthogonal_wires(&scene);
}

#[test]
fn test_02_buck_3v3_multi_pin_junctions() {
    let netlist = load_netlist("02_buck_3v3.mao");
    let scene = layout_schematic(&netlist);

    // Check that SW_NODE and FB_NODE have junctions
    let sw_junctions: Vec<_> = scene
        .junctions
        .iter()
        .filter(|j| j.net == "SW_NODE")
        .collect();
    let fb_junctions: Vec<_> = scene
        .junctions
        .iter()
        .filter(|j| j.net == "FB_NODE")
        .collect();

    assert!(
        !sw_junctions.is_empty(),
        "Expected junctions for SW_NODE net"
    );
    assert!(
        !fb_junctions.is_empty(),
        "Expected junctions for FB_NODE net"
    );

    // Check that wires exist for these nets
    let sw_wires: Vec<_> = scene
        .wires
        .iter()
        .filter(|w| w.net == "SW_NODE")
        .collect();
    let fb_wires: Vec<_> = scene
        .wires
        .iter()
        .filter(|w| w.net == "FB_NODE")
        .collect();

    assert!(
        !sw_wires.is_empty(),
        "Expected wires for SW_NODE net"
    );
    assert!(
        !fb_wires.is_empty(),
        "Expected wires for FB_NODE net"
    );
}

#[test]
fn test_03_usb_mcu_places_all_parts() {
    let netlist = load_netlist("03_usb_mcu.mao");
    let scene = layout_schematic(&netlist);
    assert_all_parts_placed(&scene, &netlist);
}

#[test]
fn test_03_usb_mcu_no_overlap() {
    let netlist = load_netlist("03_usb_mcu.mao");
    let scene = layout_schematic(&netlist);
    assert_no_overlap(&scene);
}

#[test]
fn test_03_usb_mcu_orthogonal_wires() {
    let netlist = load_netlist("03_usb_mcu.mao");
    let scene = layout_schematic(&netlist);
    assert_orthogonal_wires(&scene);
}

#[test]
fn test_03_usb_mcu_high_speed_tagging() {
    let netlist = load_netlist("03_usb_mcu.mao");
    let scene = layout_schematic(&netlist);

    // USB differential pair and SRAM bus wires should be tagged as high-speed
    let high_speed_wires: Vec<_> = scene
        .wires
        .iter()
        .filter(|w| w.is_high_speed)
        .collect();

    assert!(
        !high_speed_wires.is_empty(),
        "Expected at least one high-speed wire in 03_usb_mcu.mao"
    );

    // Check that USB DP/DN or SRAM bus nets are among the high-speed wires
    let usb_or_sram_high_speed: Vec<_> = high_speed_wires
        .iter()
        .filter(|w| {
            w.net.contains("USB")
                || w.net.contains("DP")
                || w.net.contains("DN")
                || w.net.contains("SRAM")
                || w.net.contains("D0")
                || w.net.contains("D1")
                || w.net.contains("D2")
                || w.net.contains("D3")
        })
        .collect();

    assert!(
        !usb_or_sram_high_speed.is_empty(),
        "Expected USB or SRAM bus wires to be tagged as high-speed"
    );
}

#[test]
fn test_rail_symbols_ground_and_power() {
    let netlist = load_netlist("01_led_blink.mao");
    let scene = layout_schematic(&netlist);

    // Check that GND rails produce is_ground == true symbols
    let gnd_symbols: Vec<_> = scene
        .rail_symbols
        .iter()
        .filter(|r| r.is_ground)
        .collect();
    assert!(
        !gnd_symbols.is_empty(),
        "Expected at least one ground rail symbol"
    );

    // Check that power rails produce is_ground == false symbols
    let power_symbols: Vec<_> = scene
        .rail_symbols
        .iter()
        .filter(|r| !r.is_ground)
        .collect();
    assert!(
        !power_symbols.is_empty(),
        "Expected at least one power rail symbol"
    );
}

#[test]
fn test_shunt_capacitors_vertical_orientation() {
    let netlist = load_netlist("01_led_blink.mao");
    let scene = layout_schematic(&netlist);

    // C1 and C2 should be vertical (shunt decoupling caps connected to GND)
    for refdes in &["C1", "C2"] {
        if let Some(sym) = scene.symbols.iter().find(|s| &s.refdes == refdes) {
            assert_eq!(
                sym.orientation,
                Orientation::Vertical,
                "Capacitor {} should be vertical",
                refdes
            );
        }
    }
}

#[test]
fn test_series_inductor_horizontal_orientation() {
    let netlist = load_netlist("02_buck_3v3.mao");
    let scene = layout_schematic(&netlist);

    // L1 should be horizontal (series inductor)
    if let Some(sym) = scene.symbols.iter().find(|s| &s.refdes == "L1") {
        assert_eq!(
            sym.orientation,
            Orientation::Horizontal,
            "Inductor L1 should be horizontal"
        );
    } else {
        panic!("Inductor L1 not found in scene");
    }
}

#[test]
fn test_svg_rendering_valid() {
    let netlist = load_netlist("01_led_blink.mao");
    let scene = layout_schematic(&netlist);
    let svg = render_svg(&scene);

    // Check SVG structure
    assert!(
        svg.starts_with("<svg"),
        "SVG should start with <svg"
    );
    assert!(
        svg.ends_with("</svg>\n"),
        "SVG should end with </svg>\\n"
    );

    // Check project name is present
    assert!(
        svg.contains(&scene.project),
        "SVG should contain project name: {}",
        scene.project
    );

    // Check all part refdes are present
    for refdes in netlist.parts.keys() {
        assert!(
            svg.contains(refdes),
            "SVG should contain part refdes: {}",
            refdes
        );
    }

    // Check for valid polyline elements
    assert!(
        svg.contains("<polyline"),
        "SVG should contain polyline elements"
    );
}

#[test]
fn test_empty_netlist_safety() {
    // Create an empty netlist
    let empty_netlist = j2e_core::compile_mao_str("mao: \"0.1\"\nproject: \"Empty Project\"\n")
        .expect("empty mao should compile");

    // Layout should succeed without panic
    let scene = layout_schematic(&empty_netlist);

    // Should have no symbols, wires, junctions, etc.
    assert!(scene.symbols.is_empty());
    assert!(scene.wires.is_empty());
    assert!(scene.junctions.is_empty());
    assert!(scene.rail_symbols.is_empty());
    assert!(scene.labels.is_empty());

    // SVG rendering should succeed
    let svg = render_svg(&scene);
    assert!(svg.starts_with("<svg"));
    assert!(svg.ends_with("</svg>\n"));
}

fn sample_36_pin_mcu_mao() -> String {
    let mut pins: Vec<String> = vec![
        "VDD1".into(),
        "VDD2".into(),
        "GND1".into(),
        "GND2".into(),
        "CLK".into(),
        "NRST".into(),
    ];
    for i in 0..30 {
        pins.push(format!("PA{i}"));
    }
    let pins_yaml = pins
        .iter()
        .map(|p| format!("\"{p}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        r#"mao: "0.1"
project: "MCU_36_Test"

rails:
  VCC_3V3: {{ voltage: "3.3V" }}
  GND: {{ reference: true }}

parts:
  U1:
    type: "ic"
    role: "MCU"
    pins: [{pins_yaml}]
    no_connect: ["PA5", "PA6"]
  R1:
    type: "res"
    val: "10k"
    pins: ["1", "2"]

nets:
  - rail(VCC_3V3) --> U1.VDD1
  - U1.GND1 --> rail(GND)
  - U1.PA0 --> R1.1
  - R1.2 --> rail(GND)
"#
    )
}

#[test]
fn test_layout_options_default_shows_100_percent_pins() {
    let opts = j2e_sch_layout::LayoutOptions::default();
    assert!(!opts.fold_unconnected_pins);
    assert!(opts.split_multi_unit);

    let netlist = j2e_core::compile_mao_str(&sample_36_pin_mcu_mao()).expect("compile 36-pin");
    let scene = layout_schematic(&netlist);

    let u1_pins: Vec<_> = scene
        .symbols
        .iter()
        .filter(|s| s.refdes == "U1")
        .flat_map(|s| s.pins.iter())
        .collect();
    assert_eq!(u1_pins.len(), 36, "100% of 36 pins must be visible by default");

    let pa5 = u1_pins.iter().find(|p| p.name == "PA5").expect("PA5");
    assert!(pa5.is_no_connect && !pa5.connected);
    let pa6 = u1_pins.iter().find(|p| p.name == "PA6").expect("PA6");
    assert!(pa6.is_no_connect && !pa6.connected);
    let pa0 = u1_pins.iter().find(|p| p.name == "PA0").expect("PA0");
    assert!(pa0.connected);
    let pa1 = u1_pins.iter().find(|p| p.name == "PA1").expect("PA1");
    assert!(!pa1.connected && !pa1.is_no_connect);
}

#[test]
fn test_fold_unconnected_pins_opt_in_folds_unused() {
    let netlist = j2e_core::compile_mao_str(&sample_36_pin_mcu_mao()).expect("compile 36-pin");
    let opts = j2e_sch_layout::LayoutOptions {
        fold_unconnected_pins: true,
        split_multi_unit: true,
        resolved_parts: std::collections::HashMap::new(),
    };
    let scene = j2e_sch_layout::layout_schematic_with_options(
        &netlist,
        &std::collections::HashMap::new(),
        &opts,
    );
    let u1_syms: Vec<_> = scene.symbols.iter().filter(|s| s.refdes == "U1").collect();
    let u1_pins: Vec<_> = u1_syms.iter().flat_map(|s| s.pins.iter()).collect();
    assert_eq!(u1_pins.len(), 5);
    assert!(u1_syms[0]
        .role
        .as_deref()
        .is_some_and(|r| r.contains("unused")));
}

#[test]
fn test_auto_bank_splits_large_ic_deterministically_with_no_overlap() {
    let netlist = j2e_core::compile_mao_str(&sample_36_pin_mcu_mao()).expect("compile 36-pin");
    let scene1 = layout_schematic(&netlist);
    let scene2 = layout_schematic(&netlist);

    let u1_syms: Vec<_> = scene1.symbols.iter().filter(|s| s.refdes == "U1").collect();
    assert!(u1_syms.len() >= 2);
    assert_eq!(u1_syms[0].unit_id.as_deref(), Some("U1A"));
    assert_eq!(u1_syms[0].unit_title.as_deref(), Some("Power & System"));
    assert_eq!(u1_syms[1].unit_id.as_deref(), Some("U1B"));
    assert_eq!(u1_syms[1].unit_title.as_deref(), Some("Bank 1"));
    for sym in &u1_syms {
        assert!(sym.pins.len() <= 24);
    }

    assert_no_overlap(&scene1);
    assert_orthogonal_wires(&scene1);
    assert_eq!(render_svg(&scene1), render_svg(&scene2));
}

#[test]
fn test_resolved_multi_unit_part_emits_units_with_numbers_and_independent_overrides() {
    let mao = r#"mao: "0.1"
project: "MultiUnit_Test"
rails:
  VCC_3V3: { voltage: "3.3V" }
  GND: { reference: true }
parts:
  U1:
    type: "ic"
    no_connect: ["PA2"]
  R1:
    type: "res"
    val: "1k"
    pins: ["1", "2"]
nets:
  - rail(VCC_3V3) --> U1.VCC
  - U1.GND --> rail(GND)
  - U1.PA0 --> R1.1
  - U1.PA1 --> R1.2
"#;
    let netlist = j2e_core::compile_mao_str(mao).expect("compile");
    let resolved = j2e_parts::ResolvedPart {
        canonical_uri: "local:test_mcu".into(),
        kicad_lib_id: "Test:MCU".into(),
        mpn: None,
        lcsc: None,
        datasheet: None,
        default_footprint: None,
        unit_count: 2,
        pins: vec![
            j2e_parts::ResolvedPin {
                number: "1".into(),
                name: "VCC".into(),
                alt_names: vec![],
                elec_type: j2e_parts::PinElecType::PowerIn,
                unit: 1,
                unit_title: Some("Power & IO".into()),
                swap_group: None,
                preferred_side: None,
            },
            j2e_parts::ResolvedPin {
                number: "2".into(),
                name: "GND".into(),
                alt_names: vec![],
                elec_type: j2e_parts::PinElecType::PowerIn,
                unit: 1,
                unit_title: Some("Power & IO".into()),
                swap_group: None,
                preferred_side: None,
            },
            j2e_parts::ResolvedPin {
                number: "3".into(),
                name: "PA0".into(),
                alt_names: vec![],
                elec_type: j2e_parts::PinElecType::Bidirectional,
                unit: 1,
                unit_title: Some("Power & IO".into()),
                swap_group: None,
                preferred_side: None,
            },
            j2e_parts::ResolvedPin {
                number: "4".into(),
                name: "PA1".into(),
                alt_names: vec![],
                elec_type: j2e_parts::PinElecType::Bidirectional,
                unit: 2,
                unit_title: Some("ADC".into()),
                swap_group: None,
                preferred_side: None,
            },
            j2e_parts::ResolvedPin {
                number: "5".into(),
                name: "PA2".into(),
                alt_names: vec![],
                elec_type: j2e_parts::PinElecType::Bidirectional,
                unit: 2,
                unit_title: Some("ADC".into()),
                swap_group: None,
                preferred_side: None,
            },
            j2e_parts::ResolvedPin {
                number: "6".into(),
                name: "PA3".into(),
                alt_names: vec![],
                elec_type: j2e_parts::PinElecType::Bidirectional,
                unit: 2,
                unit_title: Some("ADC".into()),
                swap_group: None,
                preferred_side: None,
            },
        ],
        raw_kicad_symbol_sexpr: None,
        footprint_geom: None,
    };

    let mut resolved_parts = std::collections::HashMap::new();
    resolved_parts.insert("U1".to_string(), resolved);
    let opts = j2e_sch_layout::LayoutOptions {
        fold_unconnected_pins: false,
        split_multi_unit: true,
        resolved_parts,
    };

    let base = j2e_sch_layout::layout_schematic_with_options(
        &netlist,
        &std::collections::HashMap::new(),
        &opts,
    );
    let u1a = base.symbols.iter().find(|s| s.unit_id.as_deref() == Some("U1A")).expect("U1A");
    let u1b = base.symbols.iter().find(|s| s.unit_id.as_deref() == Some("U1B")).expect("U1B");
    assert_eq!(u1a.unit_title.as_deref(), Some("Power & IO"));
    assert_eq!(u1b.unit_title.as_deref(), Some("ADC"));
    assert_eq!(u1a.pins.iter().find(|p| p.name == "VCC").unwrap().number.as_deref(), Some("1"));
    assert!(u1b.pins.iter().find(|p| p.name == "PA2").unwrap().is_no_connect);
    assert!(!u1b.pins.iter().find(|p| p.name == "PA3").unwrap().connected);

    let mut overrides = std::collections::HashMap::new();
    overrides.insert(
        "U1B".to_string(),
        j2e_sch_layout::scene::PartPlacementOverride {
            dx: 48.0,
            dy: 24.0,
            rotation_steps: 1,
        },
    );
    let moved = j2e_sch_layout::layout_schematic_with_options(&netlist, &overrides, &opts);
    let m_u1a = moved.symbols.iter().find(|s| s.unit_id.as_deref() == Some("U1A")).expect("U1A");
    let m_u1b = moved.symbols.iter().find(|s| s.unit_id.as_deref() == Some("U1B")).expect("U1B");
    assert!((m_u1a.bounds.x - u1a.bounds.x).abs() < 1e-6);
    assert!((m_u1b.bounds.center().x - (u1b.bounds.center().x + 48.0)).abs() < 1e-6);
    assert_orthogonal_wires(&moved);

    let svg = render_svg(&base);
    assert!(svg.contains("U1A"));
    assert!(svg.contains("U1B"));
    assert!(svg.contains("pin-free"));
    assert!(svg.contains("pin-nc"));
}

#[test]
fn test_mock_64pin_and_100pin_mcus_render_100_percent_pins_and_deterministic_svg() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.parent().unwrap().parent().unwrap();

    for (rel_path, expected_pins, expected_units, nc_pin) in [
        ("examples/mocks/valid_64pin_mcu_banks.mao", 64usize, &["U1A", "U1B", "U1C"][..], "PC0"),
        ("examples/mocks/valid_100pin_mcu_full_pins.mao", 100usize, &["U1A", "U1B", "U1C", "U1D"][..], "PE0"),
    ] {
        let mao_path = root.join(rel_path);
        let (doc, statements) = j2e_core::parse_mao_file(&mao_path).expect("parse mock mao");
        let netlist = j2e_core::netlist::compile_netlist(&doc, &statements);
        let resolver = j2e_parts::PartResolver::for_mao_path(&mao_path);
        let resolved_parts = resolver.resolve_netlist_parts(&netlist);
        assert!(resolved_parts.contains_key("U1"), "{rel_path}: U1 must resolve");

        let opts = j2e_sch_layout::LayoutOptions {
            fold_unconnected_pins: false,
            split_multi_unit: true,
            resolved_parts,
        };
        let scene1 = j2e_sch_layout::layout_schematic_with_options(
            &netlist,
            &std::collections::HashMap::new(),
            &opts,
        );
        let scene2 = j2e_sch_layout::layout_schematic_with_options(
            &netlist,
            &std::collections::HashMap::new(),
            &opts,
        );

        let u1_syms: Vec<_> = scene1.symbols.iter().filter(|s| s.refdes == "U1").collect();
        let unit_ids: Vec<_> = u1_syms.iter().filter_map(|s| s.unit_id.as_deref()).collect();
        assert_eq!(unit_ids, expected_units, "{rel_path}: unit banks mismatch");

        let total_u1_pins: usize = u1_syms.iter().map(|s| s.pins.len()).sum();
        assert_eq!(total_u1_pins, expected_pins, "{rel_path}: 100% of pins must be rendered");

        let nc = u1_syms
            .iter()
            .flat_map(|s| s.pins.iter())
            .find(|p| p.name == nc_pin)
            .expect("nc pin present");
        assert!(nc.is_no_connect, "{rel_path}: {nc_pin} should be marked no_connect");

        assert_no_overlap(&scene1);
        assert_orthogonal_wires(&scene1);

        let svg1 = render_svg(&scene1);
        let svg2 = render_svg(&scene2);
        assert_eq!(svg1, svg2, "{rel_path}: SVG render must be deterministic");
        assert!(svg1.contains("pin-nc"), "{rel_path}: SVG must include pin-nc markers");
        assert!(svg1.contains("pin-free"), "{rel_path}: SVG must include pin-free markers");
    }
}
