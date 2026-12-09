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
