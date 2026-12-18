//! Shared caption geometry for synthesized ASS and the HUD's subtitle notices.
//! Values preserve the existing size/position ladder on the 1920x1080 UI canvas.
use crate::catalog::session::{SubtitlePosition, SubtitleSize};

pub(crate) const SCR_W: f32 = nj_base::surface::LOGICAL_W;
pub(crate) const SCR_H: f32 = nj_base::surface::LOGICAL_H;
pub(crate) const CAPTION_FACE: f32 = 36.0;
pub(crate) const CAPTION_LINE_PITCH: f32 = 48.0;
const CAPTION_WRAP_W: f32 = 760.0;
const CAPTION_MAX_W: f32 = SCR_W * 0.75;
pub(crate) const SUB_BASE_Y: f32 = SCR_H - 100.0;
pub(crate) const SUB_CEIL_Y: f32 = SCR_H - 300.0;
pub(crate) const HUD_LIFT: f32 = SUB_BASE_Y - SUB_CEIL_Y;
pub(crate) const TOP_MARGIN_V: f32 = 100.0;
// libass measures Inter Bold through its OS/2 win metrics (2929 / 2048),
// while the old caption face used em pixels. Keep that conversion explicit.
const INTER_BOLD_WIN_EM: f64 = 2929.0 / 2048.0;

pub(crate) fn size_scale(size: SubtitleSize) -> f32 {
    match size {
        SubtitleSize::Small => 0.78,
        SubtitleSize::Medium => 1.0,
        SubtitleSize::Large => 1.25,
        SubtitleSize::ExtraLarge => 1.5,
    }
}
pub(crate) fn position_lift(position: SubtitlePosition) -> f32 {
    match position {
        // Bottom margin 30: two Medium lines sit inside a 2.39:1 picture's lower bar.
        SubtitlePosition::Lowest => -67.0,
        SubtitlePosition::Low => 0.0,
        SubtitlePosition::Middle => 160.0,
        SubtitlePosition::High => 320.0,
    }
}
pub(crate) fn side_margin(scale: f32) -> u32 {
    ((SCR_W - (CAPTION_WRAP_W * scale).min(CAPTION_MAX_W)) / 2.0).round() as u32
}
pub(crate) fn bottom_margin_v(position: SubtitlePosition) -> u32 {
    (97.0 + position_lift(position)).round() as u32
}
pub(crate) fn bottom_anchor_y(position: SubtitlePosition) -> f32 {
    SCR_H - bottom_margin_v(position) as f32
}
pub(crate) fn font_size(scale: f32) -> f64 {
    CAPTION_FACE as f64 * scale as f64 * INTER_BOLD_WIN_EM
}
pub(crate) fn line_spacing(scale: f32) -> f64 {
    CAPTION_LINE_PITCH as f64 * scale as f64 - font_size(scale)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TextStyle {
    pub size: SubtitleSize,
    pub position: SubtitlePosition,
    /// [`super::sub_font::current_id`]: 0 is the bundled Inter.
    pub font: u32,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: SubtitleSize::Medium,
            position: SubtitlePosition::Low,
            font: 0,
        }
    }
}
impl TextStyle {
    pub(crate) fn current() -> Self {
        Self {
            size: crate::route::subtitle_size(),
            position: crate::route::subtitle_position(),
            font: super::sub_font::current_id(),
        }
    }
    pub(crate) fn scale(&self) -> f32 {
        size_scale(self.size)
    }
}
/// The lift while the transport is up: a placement below `Low` clears it where `Low` does.
pub(crate) fn position_lift_over_hud(position: SubtitlePosition) -> f32 {
    position_lift(position).max(0.0)
}

#[cfg(test)]
mod position_tests {
    use super::*;

    /// Issue #85: two Medium lines at `Lowest` start below the picture of a 2.39:1 film.
    #[test]
    fn lowest_fits_two_lines_in_the_widescreen_bar() {
        let picture_bottom = (SCR_H + SCR_W / 2.39) / 2.0;
        let top = bottom_anchor_y(SubtitlePosition::Lowest) - 2.0 * CAPTION_LINE_PITCH;
        assert!(top >= picture_bottom, "{top} is inside the picture ({picture_bottom})");
    }

    #[test]
    fn the_transport_lifts_lowest_as_high_as_low() {
        assert_eq!(
            position_lift_over_hud(SubtitlePosition::Lowest),
            position_lift_over_hud(SubtitlePosition::Low)
        );
    }
}
