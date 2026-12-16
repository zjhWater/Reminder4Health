/// Pure window-layout math shared by the Tauri layer. Kept free of runtime
/// handles so the decisions (mini size, clamping, anchoring) are unit-tested.
pub const DEFAULT_WIDTH: f64 = 320.0;
pub const DEFAULT_HEIGHT: f64 = 240.0;
pub const MINI_HEIGHT: f64 = 88.0;
pub const MIN_WIDTH: f64 = 120.0;
pub const MAX_WIDTH: f64 = 900.0;
pub const MIN_HEIGHT: f64 = 60.0;
pub const MAX_HEIGHT: f64 = 900.0;

/// One cup is 22px wide plus a 6px gap; the trailing action buttons and
/// paddings add up to 84px. Keep in sync with `.minibar` in dist/main.js.
/// 高度 88 为满杯 2 倍放大与呼吸动画留出空间。
/// `scale` follows the 画面大小 setting, clamped to the same 0.5–3.0 range.
pub fn mini_size(water_goal: u32, scale: f32) -> (f64, f64) {
    let goal = water_goal.clamp(1, 20);
    let scale = if scale.is_finite() {
        f64::from(scale.clamp(0.5, 3.0))
    } else {
        1.0
    };
    (
        (84 + i64::from(goal) * 28) as f64 * scale,
        MINI_HEIGHT * scale,
    )
}

pub fn clamp_size(width: f64, height: f64) -> (f64, f64) {
    let width = if width.is_finite() { width } else { DEFAULT_WIDTH };
    let height = if height.is_finite() {
        height
    } else {
        DEFAULT_HEIGHT
    };
    (
        width.clamp(MIN_WIDTH, MAX_WIDTH),
        height.clamp(MIN_HEIGHT, MAX_HEIGHT),
    )
}

/// New top-left keeping the bottom-right corner fixed.
pub fn anchored_position(
    pos: (i32, i32),
    old: (u32, u32),
    new: (u32, u32),
) -> (i32, i32) {
    (
        pos.0 + old.0 as i32 - new.0 as i32,
        pos.1 + old.1 as i32 - new.1 as i32,
    )
}

/// Clamp a bottom-right corner into a work area (`(x, y, width, height)`,
/// physical pixels). Keeps the corner on screen without denying windows that
/// straddle two monitors.
pub fn clamp_corner(corner: (i32, i32), work: (i32, i32, u32, u32)) -> (i32, i32) {
    let (work_x, work_y, work_w, work_h) = work;
    (
        corner.0.clamp(work_x, work_x + work_w as i32),
        corner.1.clamp(work_y, work_y + work_h as i32),
    )
}

/// 窗口贴近工作区四角之一时返回吸附后的左上角（物理像素）。
/// 阈值同时作用于横纵两个方向，只有接近角落才触发，不吸附到单条边。
pub fn snap_to_corner(
    pos: (i32, i32),
    size: (u32, u32),
    work: (i32, i32, u32, u32),
    threshold: i32,
) -> Option<(i32, i32)> {
    let (px, py) = pos;
    let (w, h) = (size.0 as i32, size.1 as i32);
    let (work_x, work_y, work_w, work_h) = work;
    let work_right = work_x + work_w as i32;
    let work_bottom = work_y + work_h as i32;
    let threshold = threshold.max(0);
    let near_left = (px - work_x).abs() <= threshold;
    let near_right = (px + w - work_right).abs() <= threshold;
    let near_top = (py - work_y).abs() <= threshold;
    let near_bottom = (py + h - work_bottom).abs() <= threshold;
    let target_x = if near_left {
        Some(work_x)
    } else if near_right {
        Some(work_right - w)
    } else {
        None
    };
    let target_y = if near_top {
        Some(work_y)
    } else if near_bottom {
        Some(work_bottom - h)
    } else {
        None
    };
    match (target_x, target_y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    }
}

/// Clamp a bottom-right corner so the whole window fits inside the work area.
/// Used when restoring a saved position so a stale off-screen corner cannot
/// leave the widget invisible. Oversized windows align to the right/bottom.
pub fn clamp_window_corner(
    corner: (i32, i32),
    size: (u32, u32),
    work: (i32, i32, u32, u32),
) -> (i32, i32) {
    let (work_x, work_y, work_w, work_h) = work;
    let max_x = work_x + work_w as i32;
    let max_y = work_y + work_h as i32;
    let min_x = (work_x + size.0 as i32).min(max_x);
    let min_y = (work_y + size.1 as i32).min(max_y);
    (corner.0.clamp(min_x, max_x), corner.1.clamp(min_y, max_y))
}

/// 设置面板跟随挂件：优先上方（挂件常贴右下角），其次下方，再次左/右侧，
/// 都放不下时钳制到最接近挂件的位置。返回物理像素下的面板左上角。
/// 兜底分支在面板与挂件都放不进工作区时可能重叠——那是极端小屏，无法两全。
pub fn panel_position(
    widget: (i32, i32, u32, u32),
    panel: (u32, u32),
    work: (i32, i32, u32, u32),
    gap: i32,
) -> (i32, i32) {
    let (wx, wy, ww, wh) = (widget.0, widget.1, widget.2 as i32, widget.3 as i32);
    let (pw, ph) = (panel.0 as i32, panel.1 as i32);
    let (work_x, work_y, work_w, work_h) = (work.0, work.1, work.2 as i32, work.3 as i32);
    let max_x = work_x + work_w;
    let max_y = work_y + work_h;
    // 水平跟随：与挂件右缘对齐；面板左侧溢出工作区时贴左缘。
    let x = (wx + ww - pw).clamp(work_x, (max_x - pw).max(work_x));
    let above = wy - gap - ph;
    let below = wy + wh + gap;
    if above >= work_y {
        return (x, above);
    }
    if below + ph <= max_y {
        return (x, below);
    }
    // 上下都放不下：左侧（底缘与挂件底缘对齐），再右侧，最后就近钳制。
    let y_side = (wy + wh - ph).clamp(work_y, (max_y - ph).max(work_y));
    let left = wx - gap - pw;
    if left >= work_x {
        return (left, y_side);
    }
    let right = wx + ww + gap;
    if right + pw <= max_x {
        return (right, y_side);
    }
    (x, above.clamp(work_y, (max_y - ph).max(work_y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mini_size_follows_goal_and_stays_within_caps() {
        assert_eq!(mini_size(8, 1.0), (308.0, 88.0));
        assert_eq!(mini_size(1, 1.0), (112.0, 88.0));
        assert_eq!(mini_size(20, 1.0), (644.0, 88.0));
        assert_eq!(mini_size(99, 1.0), (644.0, 88.0));
        assert_eq!(mini_size(0, 1.0), (112.0, 88.0));
    }

    #[test]
    fn mini_size_applies_clamped_scale() {
        assert_eq!(mini_size(8, 0.5), (154.0, 44.0));
        assert_eq!(mini_size(8, 3.0), (924.0, 264.0));
        assert_eq!(mini_size(8, 9.0), (924.0, 264.0));
        assert_eq!(mini_size(8, 0.1), (154.0, 44.0));
        assert_eq!(mini_size(8, f32::NAN), (308.0, 88.0));
    }

    #[test]
    fn clamp_size_bounds_and_sanitizes() {
        assert_eq!(clamp_size(360.0, 400.0), (360.0, 400.0));
        assert_eq!(clamp_size(10.0, 10.0), (MIN_WIDTH, MIN_HEIGHT));
        assert_eq!(clamp_size(5000.0, 5000.0), (MAX_WIDTH, MAX_HEIGHT));
        assert_eq!(clamp_size(f64::NAN, f64::INFINITY), (DEFAULT_WIDTH, DEFAULT_HEIGHT));
    }

    #[test]
    fn anchored_position_keeps_bottom_right_corner() {
        // 300x240 window at (100, 200) grows to 340x520: bottom-right stays (400, 440).
        let (x, y) = anchored_position((100, 200), (300, 240), (340, 520));
        assert_eq!((x, y), (60, -80));
        assert_eq!(x + 340, 400);
        assert_eq!(y + 520, 440);
    }

    #[test]
    fn anchored_position_shrinking_moves_towards_corner() {
        let (x, y) = anchored_position((60, -80), (340, 520), (294, 64));
        assert_eq!(x + 294, 400);
        assert_eq!(y + 64, 440);
    }

    #[test]
    fn clamp_corner_leaves_inside_corner_untouched() {
        assert_eq!(clamp_corner((1400, 900), (0, 0, 2560, 1440)), (1400, 900));
    }

    #[test]
    fn snap_to_corner_matches_all_four_corners_within_threshold() {
        let work = (0, 0, 1920, 1040);
        let size = (320, 240);
        assert_eq!(snap_to_corner((20, 30), size, work, 48), Some((0, 0)));
        assert_eq!(
            snap_to_corner((1920 - 320 - 30, 20), size, work, 48),
            Some((1600, 0))
        );
        assert_eq!(
            snap_to_corner((15, 1040 - 240 - 25), size, work, 48),
            Some((0, 800))
        );
        assert_eq!(
            snap_to_corner((1920 - 320 - 40, 1040 - 240 - 40), size, work, 48),
            Some((1600, 800))
        );
        assert_eq!(snap_to_corner((500, 400), size, work, 48), None);
        assert_eq!(snap_to_corner((20, 400), size, work, 48), None);
        assert_eq!(
            snap_to_corner((-1920 + 10, 10), size, (-1920, 0, 1920, 1040), 48),
            Some((-1920, 0))
        );
    }

    #[test]
    fn clamp_corner_pulls_corner_into_work_area() {
        // Corner 96px past the right edge and 91px below the work area.
        assert_eq!(
            clamp_corner((2656, 1531), (0, 0, 2560, 1440)),
            (2560, 1440)
        );
    }

    #[test]
    fn clamp_corner_handles_negative_origin() {
        assert_eq!(
            clamp_corner((-3000, 100), (-2560, 0, 2560, 1440)),
            (-2560, 100)
        );
    }

    #[test]
    fn clamp_window_corner_fits_window_inside_work_area() {
        // Straddling corner (4320, 2029) with a 534-wide window on the second
        // monitor (origin 3840) is pushed fully onto that monitor.
        assert_eq!(
            clamp_window_corner((4320, 2029), (534, 1047), (3840, 0, 3840, 2088)),
            (4374, 2029)
        );
        // Off-screen corner from an older build is pulled back inside.
        assert_eq!(
            clamp_window_corner((3936, 2131), (474, 462), (3840, 0, 3840, 2088)),
            (4314, 2088)
        );
    }

    #[test]
    fn clamp_window_corner_window_larger_than_work_area() {
        // A 900px-tall window cannot fully fit a 600px-tall work area; align bottom.
        assert_eq!(
            clamp_window_corner((500, 550), (400, 900), (0, 0, 1000, 600)),
            (500, 600)
        );
    }

    #[test]
    fn panel_position_prefers_above_when_widget_at_bottom() {
        // 挂件在右下角：面板应出现在其正上方，右缘对齐。
        let widget = (2100, 1100, 300, 240);
        let panel = (400, 600);
        let (x, y) = panel_position(widget, panel, (0, 0, 2560, 1440), 12);
        assert_eq!((x, y), (2100 + 300 - 400, 1100 - 12 - 600));
    }

    #[test]
    fn panel_position_falls_back_below_then_sides() {
        // 挂件贴近顶部：上方放不下，工作区下方空间足够时放下方。
        let widget = (100, 80, 300, 100);
        let panel = (400, 600);
        let (x, y) = panel_position(widget, panel, (0, 0, 1600, 1000), 12);
        assert_eq!((x, y), (100 + 300 - 400, 80 + 100 + 12));

        // 挂件居中、上下都放不下：放左侧，底缘对齐。
        let widget = (600, 300, 300, 300);
        let (x, y) = panel_position(widget, panel, (0, 0, 1600, 1000), 12);
        assert_eq!((x, y), (600 - 12 - 400, 300 + 300 - 600));

        // 左侧也放不下：放右侧。
        let widget = (400, 300, 300, 300);
        let (x, y) = panel_position(widget, panel, (0, 0, 1600, 1000), 12);
        assert_eq!((x, y), (400 + 300 + 12, 300 + 300 - 600));
    }

    #[test]
    fn panel_position_clamps_when_nothing_fits() {
        // 挂件几乎占满工作区：面板钳回工作区内，不越界。
        let widget = (10, 10, 1000, 900);
        let panel = (400, 600);
        let (x, y) = panel_position(widget, panel, (0, 0, 1024, 920), 12);
        assert!(x >= 0 && y >= 0 && x + 400 <= 1024 && y + 600 <= 920);
    }
}
