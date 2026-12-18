//! NEST Design System: tokens, palette roles, typography, DPI scaling, the
//! shared [`painter::Painter`] and reusable components. Every NEST surface
//! drawn with Direct2D (containers, GRID picker, settings, dialogs) uses it,
//! so sizes, colours and states are defined once.

pub mod components;
pub mod metrics;
pub mod painter;
pub mod palette;
pub mod tokens;
pub mod typography;
