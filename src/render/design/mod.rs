//! NEST Design System: tokens, palette roles, typography, DPI scaling, the
//! shared [`painter::Painter`] and reusable components. Every NEST surface
//! drawn with Direct2D (containers, GRID picker, settings, dialogs) uses it,
//! so sizes, colours and states are defined once.

// Part of the API (tooltips, popup shadows, some RectF helpers) is consumed by
// the GRID picker and dialogs of lots 5-6. TODO(lot 7): drop what stays unused.
#![allow(dead_code)]

pub mod components;
pub mod metrics;
pub mod painter;
pub mod palette;
pub mod tokens;
pub mod typography;
