use state::{Display, Rect, WindowMode, WindowState, default_state, restore, validate};

/// 1920×1080 at the origin, taskbar of 40 at the bottom.
fn display_a() -> Display {
    Display {
        id: Some("a".into()),
        bounds: Rect::new(0.0, 0.0, 1920.0, 1080.0),
        work_area: Rect::new(0.0, 0.0, 1920.0, 1040.0),
    }
}

/// 2560×1440 to the right of A, taskbar of 40 at the bottom.
fn display_b() -> Display {
    Display {
        id: Some("b".into()),
        bounds: Rect::new(1920.0, 0.0, 2560.0, 1440.0),
        work_area: Rect::new(1920.0, 0.0, 2560.0, 1400.0),
    }
}

fn normal(x: f32, y: f32, width: f32, height: f32, display: Option<&str>) -> WindowState {
    WindowState {
        mode: WindowMode::Normal,
        bounds: Rect::new(x, y, width, height),
        display: display.map(Into::into),
    }
}

#[test]
fn default_is_vs_code_size_centred_in_the_work_area() {
    assert_eq!(
        default_state(&display_a()),
        normal(360.0, 120.0, 1200.0, 800.0, Some("a"))
    );
}

#[test]
fn default_shrinks_to_a_small_screen() {
    let small = Display {
        id: None,
        bounds: Rect::new(0.0, 0.0, 1024.0, 740.0),
        work_area: Rect::new(0.0, 0.0, 1024.0, 700.0),
    };
    assert_eq!(default_state(&small), normal(0.0, 0.0, 1024.0, 700.0, None));
}

#[test]
fn empty_or_broken_sizes_are_rejected() {
    let displays = [display_a()];
    assert_eq!(
        validate(&normal(10.0, 10.0, 0.0, 600.0, None), &displays),
        None
    );
    assert_eq!(
        validate(&normal(10.0, 10.0, 800.0, -1.0, None), &displays),
        None
    );
    assert_eq!(
        validate(&normal(f32::NAN, 10.0, 800.0, 600.0, None), &displays),
        None
    );
}

#[test]
fn no_displays_means_no_placement() {
    assert_eq!(validate(&normal(10.0, 10.0, 800.0, 600.0, None), &[]), None);
}

#[test]
fn one_display_keeps_a_window_that_fits_and_records_the_display() {
    let state = normal(200.0, 150.0, 1000.0, 700.0, None);
    assert_eq!(
        validate(&state, &[display_a()]),
        Some(normal(200.0, 150.0, 1000.0, 700.0, Some("a")))
    );
}

#[test]
fn one_display_pulls_the_top_left_corner_on_screen() {
    let state = normal(-50.0, -20.0, 800.0, 600.0, Some("a"));
    assert_eq!(
        validate(&state, &[display_a()]),
        Some(normal(0.0, 0.0, 800.0, 600.0, Some("a")))
    );
}

#[test]
fn one_display_shrinks_a_window_larger_than_the_work_area() {
    let state = normal(100.0, 100.0, 2500.0, 1200.0, Some("a"));
    assert_eq!(
        validate(&state, &[display_a()]),
        Some(normal(100.0, 100.0, 1920.0, 1040.0, Some("a")))
    );
}

#[test]
fn one_display_moves_a_window_hanging_off_the_bottom_right_back_in() {
    // Less than 128 px would be left on screen, so it moves to the far edges.
    let state = normal(1850.0, 1000.0, 800.0, 600.0, Some("a"));
    assert_eq!(
        validate(&state, &[display_a()]),
        Some(normal(1120.0, 440.0, 800.0, 600.0, Some("a")))
    );
}

#[test]
fn one_display_keeps_the_mode() {
    let state = WindowState {
        mode: WindowMode::Maximized,
        ..normal(200.0, 150.0, 1000.0, 700.0, None)
    };
    assert_eq!(
        validate(&state, &[display_a()]).map(|s| s.mode),
        Some(WindowMode::Maximized)
    );
}

#[test]
fn several_displays_keep_a_window_where_it_is_and_name_its_display() {
    let state = normal(2000.0, 100.0, 1200.0, 800.0, Some("a"));
    assert_eq!(
        validate(&state, &[display_a(), display_b()]),
        Some(normal(2000.0, 100.0, 1200.0, 800.0, Some("b")))
    );
}

#[test]
fn several_displays_pick_the_one_with_most_of_the_window() {
    // 420 px of the width on A, 580 px on B.
    let state = normal(1500.0, 100.0, 1000.0, 600.0, None);
    assert_eq!(
        validate(&state, &[display_a(), display_b()]).and_then(|s| s.display),
        Some("b".to_string())
    );
}

#[test]
fn several_displays_prefer_the_saved_display_while_the_window_is_on_it() {
    // Mixed DPI: GPUI divides each display's physical origin by that display's own scale, so
    // logical display rectangles can overlap. A window closed on A at x=1400 overlaps the 150 %
    // display B (logical origin 1280) more than A, but it was on A and still is.
    let b_at_150 = Display {
        id: Some("b".into()),
        bounds: Rect::new(1280.0, 0.0, 1706.0, 960.0),
        work_area: Rect::new(1280.0, 0.0, 1706.0, 933.0),
    };
    let state = normal(1400.0, 100.0, 1000.0, 600.0, Some("a"));
    assert_eq!(
        validate(&state, &[display_a(), b_at_150]).and_then(|s| s.display),
        Some("a".to_string())
    );
}

#[test]
fn several_displays_reject_a_window_on_none_of_them() {
    let state = normal(5000.0, 100.0, 800.0, 600.0, Some("b"));
    assert_eq!(validate(&state, &[display_a(), display_b()]), None);
}

#[test]
fn full_screen_goes_back_to_its_display_keeping_the_restore_size() {
    let state = WindowState {
        mode: WindowMode::Fullscreen,
        ..normal(100.0, 100.0, 1200.0, 800.0, Some("b"))
    };
    assert_eq!(
        validate(&state, &[display_a(), display_b()]),
        Some(WindowState {
            mode: WindowMode::Fullscreen,
            ..normal(1920.0, 0.0, 1200.0, 800.0, Some("b"))
        })
    );
}

#[test]
fn full_screen_on_a_missing_display_falls_back_to_where_the_bounds_are() {
    let state = WindowState {
        mode: WindowMode::Fullscreen,
        ..normal(100.0, 100.0, 1200.0, 800.0, Some("gone"))
    };
    assert_eq!(
        validate(&state, &[display_a(), display_b()]),
        Some(WindowState {
            mode: WindowMode::Fullscreen,
            ..normal(100.0, 100.0, 1200.0, 800.0, Some("a"))
        })
    );
}

#[test]
fn restore_uses_a_valid_saved_state() {
    let saved = normal(200.0, 150.0, 1000.0, 700.0, Some("a"));
    assert_eq!(
        restore(Some(&saved), &[display_a()], Some(&display_a())),
        Some(saved)
    );
}

#[test]
fn restore_falls_back_to_the_default_on_the_primary_display() {
    let off_screen = normal(9000.0, 100.0, 800.0, 600.0, Some("b"));
    let displays = [display_a(), display_b()];
    let expected = Some(default_state(&display_b()));
    assert_eq!(restore(None, &displays, Some(&display_b())), expected);
    assert_eq!(
        restore(Some(&off_screen), &displays, Some(&display_b())),
        expected
    );
}

#[test]
fn restore_without_a_primary_display_uses_the_first() {
    assert_eq!(
        restore(None, &[display_a()], None),
        Some(default_state(&display_a()))
    );
    assert_eq!(restore(None, &[], None), None);
}

#[test]
fn saved_state_is_readable_json() {
    let state = WindowState {
        mode: WindowMode::Maximized,
        ..normal(10.0, 20.0, 800.0, 600.0, Some("a"))
    };
    let json = serde_json::to_string(&state).unwrap();
    assert_eq!(
        json,
        r#"{"mode":"maximized","bounds":{"x":10.0,"y":20.0,"width":800.0,"height":600.0},"display":"a"}"#
    );
    assert_eq!(serde_json::from_str::<WindowState>(&json).unwrap(), state);
}
