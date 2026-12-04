//! A design system for gpui desktop apps.
//!
//! Design tokens, a theme, icons and generic components. It depends on
//! `gpui-kit` only and knows nothing about any application's domain.
#![deny(missing_docs)]

pub mod theme;

pub use theme::{init, set_mode};
