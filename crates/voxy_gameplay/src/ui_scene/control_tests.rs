use super::*;
use crate::control_overlay_rects;

const H: [f32; 4] = [10.0, 20.0, 200.0, 40.0];
const V: [f32; 4] = [10.0, 20.0, 40.0, 200.0];

fn close(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() <= 1e-3
}

fn assert_rect(actual: [f32; 4], expected: [f32; 4], what: &str) {
    for index in 0..4 {
        assert!(
            close(actual[index], expected[index]),
            "{what}[{index}]: {actual:?} != {expected:?}"
        );
    }
}

fn axis_point(direction: UiControlDirection, rect: [f32; 4], fraction: f32) -> [f32; 2] {
    let [x, y, width, height] = rect;
    match direction {
        UiControlDirection::LeftToRight => [x + width * fraction, y + height * 0.5],
        UiControlDirection::RightToLeft => [x + width * (1.0 - fraction), y + height * 0.5],
        UiControlDirection::BottomToTop => [x + width * 0.5, y + height * (1.0 - fraction)],
        UiControlDirection::TopToBottom => [x + width * 0.5, y + height * fraction],
    }
}

const ALL_DIRECTIONS: [UiControlDirection; 4] = [
    UiControlDirection::LeftToRight,
    UiControlDirection::RightToLeft,
    UiControlDirection::BottomToTop,
    UiControlDirection::TopToBottom,
];

#[test]
fn left_to_right_slider_and_progress_geometry_is_bit_exact_legacy() {
    let slider = UiControl::slider(5.0, 0.0, 10.0, 0.0).unwrap();
    assert_eq!(slider.direction, UiControlDirection::LeftToRight);
    let rects = control_overlay_rects(slider, (5.0, false), [0.0, 0.0, 200.0, 40.0], true);
    assert_eq!(rects.len(), 2);
    assert_eq!(rects[0].0, [0.0, 0.0 + 40.0 * 0.7, 200.0 * 0.5, 40.0 * 0.2]);
    assert_eq!(rects[0].1, [0.95, 0.95, 0.95, 1.0]);
    assert_eq!(rects[1].0, [91.0, 11.0, 18.0, 18.0]);
    assert_eq!(rects[1].1, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(
        control_overlay_rects(
            slider.with_direction(UiControlDirection::LeftToRight),
            (5.0, false),
            [0.0, 0.0, 200.0, 40.0],
            true
        ),
        rects
    );

    let progress = UiControl::progress(0.5).unwrap();
    let rects = control_overlay_rects(progress, (0.5, false), [0.0, 0.0, 200.0, 40.0], true);
    assert_eq!(rects.len(), 2);
    assert_eq!(rects[0].0, [0.0, 15.0, 200.0, 10.0]);
    assert_eq!(rects[0].1, [0.0, 0.0, 0.0, 0.45]);
    assert_eq!(rects[1].0, [0.0, 15.0, 100.0, 10.0]);
    assert_eq!(rects[1].1, [0.95, 0.95, 0.95, 1.0]);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers every direction at quarter/mid/end geometry and pointer round-trips"
)]
fn slider_overlay_and_pointer_round_trip_at_quarters_mid_and_ends() {
    type Case = (f32, Option<[f32; 4]>, [f32; 4]);
    let cases: [(UiControlDirection, [f32; 4], [Case; 5]); 4] = [
        (
            UiControlDirection::LeftToRight,
            H,
            [
                (0.0, None, [10.0, 31.0, 18.0, 18.0]),
                (
                    0.25,
                    Some([10.0, 48.0, 50.0, 8.0]),
                    [51.0, 31.0, 18.0, 18.0],
                ),
                (
                    0.5,
                    Some([10.0, 48.0, 100.0, 8.0]),
                    [101.0, 31.0, 18.0, 18.0],
                ),
                (
                    0.75,
                    Some([10.0, 48.0, 150.0, 8.0]),
                    [151.0, 31.0, 18.0, 18.0],
                ),
                (
                    1.0,
                    Some([10.0, 48.0, 200.0, 8.0]),
                    [192.0, 31.0, 18.0, 18.0],
                ),
            ],
        ),
        (
            UiControlDirection::RightToLeft,
            H,
            [
                (0.0, None, [192.0, 31.0, 18.0, 18.0]),
                (
                    0.25,
                    Some([160.0, 48.0, 50.0, 8.0]),
                    [151.0, 31.0, 18.0, 18.0],
                ),
                (
                    0.5,
                    Some([110.0, 48.0, 100.0, 8.0]),
                    [101.0, 31.0, 18.0, 18.0],
                ),
                (
                    0.75,
                    Some([60.0, 48.0, 150.0, 8.0]),
                    [51.0, 31.0, 18.0, 18.0],
                ),
                (
                    1.0,
                    Some([10.0, 48.0, 200.0, 8.0]),
                    [10.0, 31.0, 18.0, 18.0],
                ),
            ],
        ),
        (
            UiControlDirection::BottomToTop,
            V,
            [
                (0.0, None, [21.0, 202.0, 18.0, 18.0]),
                (
                    0.25,
                    Some([26.0, 170.0, 8.0, 50.0]),
                    [21.0, 161.0, 18.0, 18.0],
                ),
                (
                    0.5,
                    Some([26.0, 120.0, 8.0, 100.0]),
                    [21.0, 111.0, 18.0, 18.0],
                ),
                (
                    0.75,
                    Some([26.0, 70.0, 8.0, 150.0]),
                    [21.0, 61.0, 18.0, 18.0],
                ),
                (
                    1.0,
                    Some([26.0, 20.0, 8.0, 200.0]),
                    [21.0, 20.0, 18.0, 18.0],
                ),
            ],
        ),
        (
            UiControlDirection::TopToBottom,
            V,
            [
                (0.0, None, [21.0, 20.0, 18.0, 18.0]),
                (
                    0.25,
                    Some([26.0, 20.0, 8.0, 50.0]),
                    [21.0, 61.0, 18.0, 18.0],
                ),
                (
                    0.5,
                    Some([26.0, 20.0, 8.0, 100.0]),
                    [21.0, 111.0, 18.0, 18.0],
                ),
                (
                    0.75,
                    Some([26.0, 20.0, 8.0, 150.0]),
                    [21.0, 161.0, 18.0, 18.0],
                ),
                (
                    1.0,
                    Some([26.0, 20.0, 8.0, 200.0]),
                    [21.0, 202.0, 18.0, 18.0],
                ),
            ],
        ),
    ];

    for (direction, clip, direction_cases) in cases {
        let slider = UiControl::slider(0.0, 0.0, 20.0, 0.0)
            .unwrap()
            .with_direction(direction);
        for (fraction, expected_fill, expected_knob) in direction_cases {
            let value = 20.0 * fraction;
            let rects = control_overlay_rects(slider, (value, false), clip, true);
            let (fill, knob) = match rects.as_slice() {
                [(knob, _)] => (None, *knob),
                [fill, knob] => (Some(fill.0), knob.0),
                _ => panic!("{direction:?}: unexpected overlay count {}", rects.len()),
            };
            assert_eq!(fill.is_some(), expected_fill.is_some(), "{direction:?}");
            if let (Some(actual), Some(expected)) = (fill, expected_fill) {
                assert_rect(
                    actual,
                    expected,
                    &format!("{direction:?} fill at {fraction}"),
                );
            }
            assert_rect(
                knob,
                expected_knob,
                &format!("{direction:?} knob at {fraction}"),
            );
            if fill.is_some() {
                assert_eq!(rects[0].1, [0.95, 0.95, 0.95, 1.0]);
            }
            assert_eq!(rects.last().unwrap().1, [1.0, 1.0, 1.0, 1.0]);

            // value -> axis point -> value round-trips at quarters, mid and ends.
            let point = axis_point(direction, clip, fraction);
            assert!(
                close(slider.slider_value_at(point, clip), value),
                "{direction:?} point->value at {fraction}"
            );
            // Inside the track the knob centre lies on the same axis point.
            if fraction > 0.0 && fraction < 1.0 {
                let center = [knob[0] + knob[2] * 0.5, knob[1] + knob[3] * 0.5];
                assert!(
                    close(slider.slider_value_at(center, clip), value),
                    "{direction:?} knob centre at {fraction}: {center:?}"
                );
            }
        }
    }
}

#[test]
fn slider_value_at_clamps_quantizes_and_uses_the_value_axis_only() {
    for direction in ALL_DIRECTIONS {
        let slider = UiControl::slider(0.0, 0.0, 20.0, 0.0)
            .unwrap()
            .with_direction(direction);
        let clip = if direction.is_vertical() { V } else { H };
        assert_eq!(
            slider.slider_value_at(axis_point(direction, clip, 0.0), clip),
            0.0
        );
        assert_eq!(
            slider.slider_value_at(axis_point(direction, clip, 1.0), clip),
            20.0
        );
        assert_eq!(
            slider.slider_value_at(axis_point(direction, clip, -0.5), clip),
            0.0
        );
        assert_eq!(
            slider.slider_value_at(axis_point(direction, clip, 1.5), clip),
            20.0
        );
        // A cross-axis offset never changes the mapped value.
        let mut off_axis = axis_point(direction, clip, 0.25);
        if direction.is_vertical() {
            off_axis[0] = -500.0;
        } else {
            off_axis[1] = 500.0;
        }
        assert!(close(slider.slider_value_at(off_axis, clip), 5.0));

        let stepped = UiControl::slider(0.0, 0.0, 20.0, 2.0)
            .unwrap()
            .with_direction(direction);
        assert!(close(
            stepped.slider_value_at(axis_point(direction, clip, 0.24), clip),
            4.0
        ));
        assert!(close(
            stepped.slider_value_at(axis_point(direction, clip, 0.26), clip),
            6.0
        ));
        // Non-positive extents keep the authored value instead of dividing by zero.
        assert_eq!(slider.slider_value_at([0.0; 2], [0.0; 4]), 0.0);
    }

    let fractions = |direction: UiControlDirection, clip: [f32; 4], point: [f32; 2]| {
        UiControl::slider(0.0, 0.0, 20.0, 0.0)
            .unwrap()
            .with_direction(direction)
            .direction
            .value_fraction_at(point, clip)
    };
    assert_eq!(
        fractions(UiControlDirection::LeftToRight, H, [10.0, 40.0]),
        0.0
    );
    assert_eq!(
        fractions(UiControlDirection::LeftToRight, H, [210.0, 40.0]),
        1.0
    );
    assert_eq!(
        fractions(UiControlDirection::RightToLeft, H, [10.0, 40.0]),
        1.0
    );
    assert_eq!(
        fractions(UiControlDirection::RightToLeft, H, [210.0, 40.0]),
        0.0
    );
    assert_eq!(
        fractions(UiControlDirection::BottomToTop, V, [30.0, 20.0]),
        1.0
    );
    assert_eq!(
        fractions(UiControlDirection::BottomToTop, V, [30.0, 220.0]),
        0.0
    );
    assert_eq!(
        fractions(UiControlDirection::TopToBottom, V, [30.0, 20.0]),
        0.0
    );
    assert_eq!(
        fractions(UiControlDirection::TopToBottom, V, [30.0, 220.0]),
        1.0
    );
}

#[test]
fn progress_overlay_fill_and_track_follow_each_direction() {
    let progress = |direction| UiControl::progress(0.25).unwrap().with_direction(direction);
    let cases: [(UiControlDirection, [f32; 4], [f32; 4], [f32; 4]); 4] = [
        (
            UiControlDirection::LeftToRight,
            H,
            [10.0, 35.0, 200.0, 10.0],
            [10.0, 35.0, 50.0, 10.0],
        ),
        (
            UiControlDirection::RightToLeft,
            H,
            [10.0, 35.0, 200.0, 10.0],
            [160.0, 35.0, 50.0, 10.0],
        ),
        (
            UiControlDirection::BottomToTop,
            V,
            [25.0, 20.0, 10.0, 200.0],
            [25.0, 170.0, 10.0, 50.0],
        ),
        (
            UiControlDirection::TopToBottom,
            V,
            [25.0, 20.0, 10.0, 200.0],
            [25.0, 20.0, 10.0, 50.0],
        ),
    ];
    for (direction, clip, expected_track, expected_fill) in cases {
        let rects = control_overlay_rects(progress(direction), (0.25, false), clip, true);
        assert_eq!(rects.len(), 2, "{direction:?}");
        assert_rect(rects[0].0, expected_track, &format!("{direction:?} track"));
        assert_eq!(rects[0].1, [0.0, 0.0, 0.0, 0.45]);
        assert_rect(rects[1].0, expected_fill, &format!("{direction:?} fill"));
        assert_eq!(rects[1].1, [0.95, 0.95, 0.95, 1.0]);

        // Zero progress draws only the track; full progress fills it completely.
        let empty = control_overlay_rects(progress(direction), (0.0, false), clip, true);
        assert_eq!(empty.len(), 1);
        assert_rect(empty[0].0, expected_track, &format!("{direction:?} empty"));
        let full = control_overlay_rects(progress(direction), (1.0, false), clip, true);
        assert_eq!(full.len(), 2);
        assert_eq!(full[1].0[2], expected_track[2], "{direction:?}");
        assert_eq!(full[1].0[3], expected_track[3], "{direction:?}");
    }
}

#[test]
fn non_slider_overlays_ignore_direction() {
    let cases = [
        (
            UiControl::checkbox(true),
            (1.0, true),
            [0.0, 0.0, 100.0, 40.0],
        ),
        (
            UiControl::radio(0, true).unwrap(),
            (1.0, true),
            [0.0, 0.0, 100.0, 40.0],
        ),
        (
            UiControl::dropdown(1, 3).unwrap(),
            (1.0, false),
            [0.0, 0.0, 120.0, 40.0],
        ),
        (
            UiControl::tab_bar(1, 3).unwrap(),
            (1.0, false),
            [0.0, 0.0, 300.0, 40.0],
        ),
    ];
    for (control, state, clip) in cases {
        let base = control_overlay_rects(control, state, clip, true);
        assert_eq!(control.value_direction(), UiControlDirection::LeftToRight);
        assert_eq!(control.slider_direction(), UiControlDirection::LeftToRight);
        assert_eq!(control.slider_value_at([50.0, 20.0], clip), control.value);
        for direction in ALL_DIRECTIONS {
            let directed = control.with_direction(direction);
            assert_eq!(directed.value_direction(), UiControlDirection::LeftToRight);
            assert_eq!(directed.slider_direction(), UiControlDirection::LeftToRight);
            assert_eq!(
                control_overlay_rects(directed, state, clip, true),
                base,
                "{:?} changed by {direction:?}",
                control.kind
            );
            assert_eq!(directed.slider_value_at([50.0, 20.0], clip), control.value);
        }
    }
}

#[test]
fn direction_serde_is_snake_case_validated_and_legacy_exact() {
    for (direction, name) in [
        (UiControlDirection::LeftToRight, "left_to_right"),
        (UiControlDirection::RightToLeft, "right_to_left"),
        (UiControlDirection::BottomToTop, "bottom_to_top"),
        (UiControlDirection::TopToBottom, "top_to_bottom"),
    ] {
        assert_eq!(
            serde_json::to_string(&direction).unwrap(),
            format!("\"{name}\"")
        );
        let parsed: UiControlDirection = serde_json::from_str(&format!("\"{name}\"")).unwrap();
        assert_eq!(parsed, direction);
        let control = UiControl::slider(5.0, 0.0, 10.0, 1.0)
            .unwrap()
            .with_direction(direction);
        let json = serde_json::to_value(control).unwrap();
        if direction == UiControlDirection::LeftToRight {
            assert!(json.get("direction").is_none(), "{json}");
        } else {
            assert_eq!(json["direction"], name);
        }
        assert_eq!(serde_json::from_value::<UiControl>(json).unwrap(), control);
    }

    let legacy = UiControl::slider(5.0, 0.0, 10.0, 1.0).unwrap();
    assert_eq!(
        serde_json::to_string(&legacy).unwrap(),
        r#"{"kind":"slider","value":5.0,"checked":false,"min":0.0,"max":10.0,"step":1.0,"group":0}"#
    );
    let parsed: UiControl = serde_json::from_str(r#"{"kind":"slider","max":10,"step":1}"#).unwrap();
    assert_eq!(parsed, UiControl::slider(0.0, 0.0, 10.0, 1.0).unwrap());
    assert_eq!(parsed.direction, UiControlDirection::LeftToRight);

    let error =
        serde_json::from_str::<UiControl>(r#"{"kind":"slider","max":10,"direction":"diagonal"}"#)
            .unwrap_err();
    assert!(
        error.to_string().contains("unknown variant"),
        "unknown direction must be rejected: {error}"
    );
    let error = serde_json::from_str::<UiControl>(
        r#"{"kind":"slider","max":10,"direction":"left_to_right","extra":1}"#,
    )
    .unwrap_err();
    assert!(error.to_string().contains("unknown field"), "{error}");

    let controls = [
        UiControl::checkbox(false),
        UiControl::radio(0, true).unwrap(),
        UiControl::progress(0.5).unwrap(),
        UiControl::dropdown(0, 2).unwrap(),
        UiControl::tab_bar(1, 2).unwrap(),
        UiControl::slider(5.0, 0.0, 10.0, 1.0).unwrap(),
    ];
    for control in controls {
        assert_eq!(control.direction, UiControlDirection::LeftToRight);
        assert!(
            !serde_json::to_string(&control)
                .unwrap()
                .contains("direction")
        );
        assert!(control.valid());
    }
    let non_default = UiControl::slider(5.0, 0.0, 10.0, 1.0)
        .unwrap()
        .with_direction(UiControlDirection::BottomToTop);
    assert!(non_default.valid());
    assert_eq!(
        non_default.slider_direction(),
        UiControlDirection::BottomToTop
    );
    assert_eq!(
        non_default.value_direction(),
        UiControlDirection::BottomToTop
    );
}

#[test]
fn slider_key_delta_matrix_matches_spatial_arrow_semantics() {
    use crate::FocusDirection::{Down, Left, Right, Up};
    let cases = [
        (UiControlDirection::LeftToRight, Left, Some(-1.0)),
        (UiControlDirection::LeftToRight, Right, Some(1.0)),
        (UiControlDirection::LeftToRight, Up, None),
        (UiControlDirection::LeftToRight, Down, None),
        (UiControlDirection::RightToLeft, Left, Some(1.0)),
        (UiControlDirection::RightToLeft, Right, Some(-1.0)),
        (UiControlDirection::RightToLeft, Up, None),
        (UiControlDirection::RightToLeft, Down, None),
        (UiControlDirection::BottomToTop, Left, None),
        (UiControlDirection::BottomToTop, Right, None),
        (UiControlDirection::BottomToTop, Up, Some(1.0)),
        (UiControlDirection::BottomToTop, Down, Some(-1.0)),
        (UiControlDirection::TopToBottom, Left, None),
        (UiControlDirection::TopToBottom, Right, None),
        (UiControlDirection::TopToBottom, Up, Some(-1.0)),
        (UiControlDirection::TopToBottom, Down, Some(1.0)),
    ];
    for (direction, key, expected) in cases {
        assert_eq!(
            direction.slider_key_delta(key),
            expected,
            "{direction:?} {key:?}"
        );
    }
    assert!(!UiControlDirection::LeftToRight.is_vertical());
    assert!(!UiControlDirection::RightToLeft.is_vertical());
    assert!(UiControlDirection::BottomToTop.is_vertical());
    assert!(UiControlDirection::TopToBottom.is_vertical());
}
