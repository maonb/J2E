use std::collections::HashMap;
use std::path::Path;

use j2e_core::netlist::Netlist;
use j2e_core::{check_mao_file, generate_uid, parse_mao_file};
use j2e_sch_layout::scene::{Orientation, PartPlacementOverride, PinSide, Point};
use j2e_sch_layout::layout_schematic_with_overrides;

fn compile_led_blink() -> Netlist {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/01_led_blink.mao");
    check_mao_file(&p).expect("compile led_blink").0
}

fn compile_buck_3v3() -> Netlist {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/02_buck_3v3.mao");
    check_mao_file(&p).expect("compile buck_3v3").0
}

fn find_symbol<'a>(scene: &'a j2e_sch_layout::SchematicScene, refdes: &str) -> &'a j2e_sch_layout::scene::PlacedSymbol {
    scene
        .symbols
        .iter()
        .find(|s| s.refdes == refdes)
        .unwrap_or_else(|| panic!("symbol {refdes} not found"))
}

fn assert_orthogonal(points: &[Point]) {
    for i in 0..points.len().saturating_sub(1) {
        let a = points[i];
        let b = points[i + 1];
        let dx = (b.x - a.x).abs();
        let dy = (b.y - a.y).abs();
        assert!(
            dx < 1e-6 || dy < 1e-6,
            "non-orthogonal segment: ({}, {}) -> ({}, {})",
            a.x,
            a.y,
            b.x,
            b.y
        );
    }
}

#[test]
fn move_override_shifts_bounds_and_pins_and_reroutes() {
    let netlist = compile_led_blink();
    let base = j2e_sch_layout::layout_schematic(&netlist);
    let base_r1 = find_symbol(&base, "R1");

    let mut overrides = HashMap::new();
    overrides.insert(
        "R1".to_string(),
        PartPlacementOverride {
            dx: 48.0,
            dy: 24.0,
            rotation_steps: 0,
        },
    );

    let scene = layout_schematic_with_overrides(&netlist, &overrides);
    let r1 = find_symbol(&scene, "R1");

    assert!((r1.bounds.x - (base_r1.bounds.x + 48.0)).abs() < 1e-6);
    assert!((r1.bounds.y - (base_r1.bounds.y + 24.0)).abs() < 1e-6);
    assert!((r1.bounds.width - base_r1.bounds.width).abs() < 1e-6);
    assert!((r1.bounds.height - base_r1.bounds.height).abs() < 1e-6);

    assert_eq!(r1.pins.len(), base_r1.pins.len());
    for (moved, orig) in r1.pins.iter().zip(base_r1.pins.iter()) {
        assert!((moved.body_pt.x - (orig.body_pt.x + 48.0)).abs() < 1e-6);
        assert!((moved.body_pt.y - (orig.body_pt.y + 24.0)).abs() < 1e-6);
        assert!((moved.tip_pt.x - (orig.tip_pt.x + 48.0)).abs() < 1e-6);
        assert!((moved.tip_pt.y - (orig.tip_pt.y + 24.0)).abs() < 1e-6);
    }

    for wire in &scene.wires {
        assert_orthogonal(&wire.points);
    }
}

#[test]
fn rotate_90_swaps_dimensions_and_pin_sides() {
    let netlist = compile_led_blink();
    let base = j2e_sch_layout::layout_schematic(&netlist);
    let base_r1 = find_symbol(&base, "R1");

    let mut overrides = HashMap::new();
    overrides.insert(
        "R1".to_string(),
        PartPlacementOverride {
            dx: 0.0,
            dy: 0.0,
            rotation_steps: 1,
        },
    );

    let scene = layout_schematic_with_overrides(&netlist, &overrides);
    let r1 = find_symbol(&scene, "R1");

    assert!((r1.bounds.width - base_r1.bounds.height).abs() < 1e-6);
    assert!((r1.bounds.height - base_r1.bounds.width).abs() < 1e-6);

    let expected_orientation = match base_r1.orientation {
        Orientation::Horizontal => Orientation::Vertical,
        Orientation::Vertical => Orientation::Horizontal,
    };
    assert_eq!(r1.orientation, expected_orientation);

    for (rotated, orig) in r1.pins.iter().zip(base_r1.pins.iter()) {
        let expected_side = match orig.side {
            PinSide::Left => PinSide::Top,
            PinSide::Top => PinSide::Right,
            PinSide::Right => PinSide::Bottom,
            PinSide::Bottom => PinSide::Left,
        };
        assert_eq!(rotated.side, expected_side);
    }

    for wire in &scene.wires {
        assert_orthogonal(&wire.points);
    }
}

#[test]
fn rotate_360_returns_to_original() {
    let netlist = compile_led_blink();
    let base = j2e_sch_layout::layout_schematic(&netlist);
    let base_r1 = find_symbol(&base, "R1");

    let mut overrides = HashMap::new();
    overrides.insert(
        "R1".to_string(),
        PartPlacementOverride {
            dx: 0.0,
            dy: 0.0,
            rotation_steps: 4,
        },
    );

    let scene = layout_schematic_with_overrides(&netlist, &overrides);
    let r1 = find_symbol(&scene, "R1");

    assert!((r1.bounds.x - base_r1.bounds.x).abs() < 1e-6);
    assert!((r1.bounds.y - base_r1.bounds.y).abs() < 1e-6);
    assert!((r1.bounds.width - base_r1.bounds.width).abs() < 1e-6);
    assert!((r1.bounds.height - base_r1.bounds.height).abs() < 1e-6);
    assert_eq!(r1.orientation, base_r1.orientation);

    assert_eq!(r1.pins.len(), base_r1.pins.len());
    for (rotated, orig) in r1.pins.iter().zip(base_r1.pins.iter()) {
        assert_eq!(rotated.side, orig.side);
        assert!((rotated.body_pt.x - orig.body_pt.x).abs() < 1e-6);
        assert!((rotated.body_pt.y - orig.body_pt.y).abs() < 1e-6);
        assert!((rotated.tip_pt.x - orig.tip_pt.x).abs() < 1e-6);
        assert!((rotated.tip_pt.y - orig.tip_pt.y).abs() < 1e-6);
    }
}

#[test]
fn move_and_rotate_combined_reroutes_multi_pin_net() {
    let netlist = compile_buck_3v3();
    let base = j2e_sch_layout::layout_schematic(&netlist);
    let base_l1 = find_symbol(&base, "L1");

    let mut overrides = HashMap::new();
    overrides.insert(
        "L1".to_string(),
        PartPlacementOverride {
            dx: 32.0,
            dy: -16.0,
            rotation_steps: 2,
        },
    );

    let scene = layout_schematic_with_overrides(&netlist, &overrides);
    let l1 = find_symbol(&scene, "L1");

    assert!((l1.bounds.x - (base_l1.bounds.x + 32.0)).abs() < 1e-6);
    assert!((l1.bounds.y - (base_l1.bounds.y - 16.0)).abs() < 1e-6);
    assert!((l1.bounds.width - base_l1.bounds.width).abs() < 1e-6);
    assert!((l1.bounds.height - base_l1.bounds.height).abs() < 1e-6);
    assert_eq!(l1.orientation, base_l1.orientation);

    for wire in &scene.wires {
        assert_orthogonal(&wire.points);
    }
}

#[test]
fn uid_generation_is_deterministic_and_unique() {
    let uid1 = generate_uid("part:proj:R1");
    let uid1_again = generate_uid("part:proj:R1");
    let uid2 = generate_uid("part:proj:R2");

    assert_eq!(uid1, uid1_again);
    assert_ne!(uid1, uid2);

    assert_eq!(uid1.len(), 36);
    let parts: Vec<&str> = uid1.split('-').collect();
    assert_eq!(parts.len(), 5);
    assert_eq!(parts[0].len(), 8);
    assert_eq!(parts[1].len(), 4);
    assert_eq!(parts[2].len(), 4);
    assert_eq!(parts[3].len(), 4);
    assert_eq!(parts[4].len(), 12);
    assert_eq!(&parts[2][0..1], "4");
    assert!(matches!(parts[3].chars().next(), Some('8') | Some('9') | Some('a') | Some('b')));
}

#[test]
fn zero_xy_serialization_invariant() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/01_led_blink.mao");
    let raw = std::fs::read_to_string(&path).expect("read 01_led_blink.mao");
    let (mut doc, _statements) = parse_mao_file(&path).expect("parse 01_led_blink.mao");
    doc.sheet_uid = Some(generate_uid("sheet:01_led_blink"));
    assert!(doc.sheet_uid.as_deref().is_some_and(|u| u.len() == 36));
    assert!(!doc.parts.is_empty());
    for (refdes, part) in doc.parts.iter_mut() {
        part.uid = Some(generate_uid(&format!("part:{refdes}")));
        assert!(part.uid.as_deref().is_some_and(|u| u.len() == 36));
    }
    for key in ["x:", "y:", "dx:", "dy:"] {
        assert!(
            !raw.contains(key),
            "source .mao contains geometry key `{key}`"
        );
    }
}
