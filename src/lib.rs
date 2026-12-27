//! See what is filling a disk, as one picture.

mod about;
pub mod app;
pub mod app_icon;
pub mod biggest;
pub mod cache;
mod colour;
pub mod config;
pub mod date;
pub mod demo;
mod details;
pub mod disk;
mod goto;
mod icon;
mod item_menu;
pub mod keys;
pub mod layout;
mod list;
pub mod log;
pub mod mac;
mod map;
pub mod neighbour;
mod options;
mod path_bar;
pub mod query;
mod rest;
pub mod scan;
pub mod selection;
pub mod session;
pub mod settings;
mod shortcuts;
pub mod size;
mod start;
mod swipe;
mod toolbar;
mod trash;
pub mod tree;
pub mod view;
mod window;

/// The system this is built for. Everything else asks for it by this name, so
/// that another could take its place.
pub use mac as system;
