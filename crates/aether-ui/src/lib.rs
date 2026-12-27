//! `aether-ui`: the egui/eframe front-end.
//!
//! Modules:
//! - [`app`]: root `eframe::App`, event pump, actions
//! - [`store`]: UI-side state
//! - [`theme`]: Discord dark palette + painting helpers
//! - [`icons`]: hand-drawn vector icon set
//! - [`textures`]: async image cache → egui textures bridge
//! - [`markdown`]: Discord-flavoured markdown renderer
//! - [`demo`]: mock data + ticker for offline visual verification
//! - [`toasts`]: notifications
//! - [`views`]: individual panels (login, guild rail, channel list, chat, …)

pub mod app;
pub mod assets;
pub mod autocomplete;
pub mod demo;
pub mod display_name;
pub mod file_icons;
pub mod file_picker;
pub mod hover_anim;
pub mod icons;
pub mod markdown;
pub mod markdown_probe;
pub mod official_icon_catalog;
pub mod official_icons;
pub mod store;
pub mod theme;
pub mod textures;
pub mod toasts;
pub mod views;
