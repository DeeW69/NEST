//! Design tokens: every size, spacing, radius and state value of the NEST
//! interface, in logical pixels (96 DPI). Components scale them with
//! [`super::metrics::Scale`]; nothing else hard-codes a dimension.

/// Spacing scale.
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_S: f32 = 8.0;
pub const SPACE_M: f32 = 12.0;
pub const SPACE_L: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;
pub const SPACE_XXL: f32 = 28.0;

/// Corner radii.
pub const RADIUS_SMALL: f32 = 3.0;
pub const RADIUS_CONTROL: f32 = 4.0;
pub const RADIUS_CARD: f32 = 8.0;
pub const RADIUS_POPUP: f32 = 8.0;

/// Stroke widths.
pub const BORDER: f32 = 1.0;
pub const FOCUS_RING: f32 = 2.0;
/// Gap between a control and its focus ring.
pub const FOCUS_GAP: f32 = 2.0;
/// Accent underline of a focused text input.
pub const INPUT_UNDERLINE: f32 = 2.0;

/// Control heights.
pub const CONTROL_H: f32 = 32.0;
pub const BUTTON_MIN_W: f32 = 96.0;
pub const NAV_ITEM_H: f32 = 36.0;
pub const NAV_INDICATOR_W: f32 = 3.0;
pub const NAV_INDICATOR_H: f32 = 16.0;
pub const ROW_H: f32 = 40.0;
pub const SEGMENT_H: f32 = 32.0;

/// Toggle switch.
pub const TOGGLE_W: f32 = 40.0;
pub const TOGGLE_H: f32 = 20.0;
pub const TOGGLE_KNOB: f32 = 12.0;
pub const TOGGLE_KNOB_HOVER: f32 = 14.0;

/// Slider.
pub const SLIDER_TRACK: f32 = 4.0;
pub const SLIDER_THUMB: f32 = 18.0;
pub const SLIDER_THUMB_INNER: f32 = 10.0;
pub const SLIDER_THUMB_INNER_HOVER: f32 = 12.0;

/// Colour picker.
pub const SWATCH: f32 = 22.0;
pub const SWATCH_GAP: f32 = 6.0;
pub const HUE_BAR_H: f32 = 14.0;
pub const PICKER_HANDLE: f32 = 7.0;

/// Window chrome.
pub const TITLE_BAR_H: f32 = 40.0;
pub const CAPTION_BUTTON_W: f32 = 46.0;
pub const SIDEBAR_W: f32 = 200.0;
pub const FOOTER_H: f32 = 64.0;
pub const RESIZE_BORDER: i32 = 6;

/// GRID picker popup: cell side, status line and hint heights.
pub const PICKER_CELL: f32 = 22.0;
pub const PICKER_HEADER: f32 = 28.0;
pub const PICKER_FOOTER: f32 = 30.0;

/// Popup shadow margin and strength.
pub const SHADOW_MARGIN: f32 = 10.0;
pub const SHADOW_ALPHA: f32 = 0.16;

/// Tooltip.
pub const TOOLTIP_PAD_X: f32 = 8.0;
pub const TOOLTIP_PAD_Y: f32 = 5.0;
pub const TOOLTIP_MAX_W: f32 = 320.0;
pub const TOOLTIP_DELAY_MS: u32 = 500;

/// Alpha of a disabled control.
pub const DISABLED_ALPHA: f32 = 0.45;
