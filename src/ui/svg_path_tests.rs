use super::*;

#[test]
fn relative_and_absolute_moves_and_lines_become_absolute() {
    let segs = parse("M10 10l5 0 0 5H0V0z");
    assert_eq!(
        segs,
        [Seg::Move(10.0, 10.0), Seg::Line(15.0, 10.0), Seg::Line(15.0, 15.0), Seg::Line(0.0, 15.0), Seg::Line(0.0, 0.0), Seg::Close]
    );
}

#[test]
fn compact_numbers_split_on_signs_and_dots() {
    assert_eq!(parse("M1.5-.5.5.5"), [Seg::Move(1.5, -0.5), Seg::Line(0.5, 0.5)]);
    assert_eq!(parse("m1e1 2E0"), [Seg::Move(10.0, 2.0)]);
}

#[test]
fn arc_flags_may_be_glued_to_the_next_number() {
    let segs = parse("M0 0a2 2 0 011.5.5");
    assert_eq!(segs[1], Seg::Arc { rx: 2.0, ry: 2.0, rotation: 0.0, large: false, sweep: true, x: 1.5, y: 0.5 });
}

#[test]
fn smooth_curves_reflect_the_previous_control_point() {
    let segs = parse("M0 0C1 1 2 1 3 0S5 -1 6 0");
    assert_eq!(segs[2], Seg::Cubic([4.0, -1.0, 5.0, -1.0, 6.0, 0.0]));
    let q = parse("M0 0Q1 1 2 0T4 0");
    assert_eq!(q[2], Seg::Quad([3.0, -1.0, 4.0, 0.0]));
}

#[test]
fn close_returns_the_current_point_to_the_subpath_start() {
    let segs = parse("M2 2l3 0zl1 1");
    assert_eq!(segs.last(), Some(&Seg::Line(3.0, 3.0)));
}

#[test]
fn malformed_data_stops_without_panicking() {
    assert_eq!(parse("M1 2L3"), [Seg::Move(1.0, 2.0)]);
    assert!(parse("").is_empty());
    assert!(parse("Z1.2.3x").len() <= 2);
}

#[test]
fn every_embedded_icon_parses_into_a_nonempty_shape() {
    for (key, segs) in crate::ui::preset_icons::catalog() {
        assert!(segs.len() > 3, "{key}");
        assert!(matches!(segs[0], Seg::Move(..)), "{key}");
    }
}
