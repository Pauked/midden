//! See what is filling a disk, as one picture.

mod about;
pub mod app;
pub mod app_icon;
pub mod banner;
pub mod biggest;
mod bottom_row;
pub mod cache;
pub mod changes;
mod changes_file;
mod changes_list;
mod colour;
pub mod config;
pub mod date;
pub mod demo;
mod details;
pub mod disk;
pub mod find;
mod goto;
mod help;
pub mod history;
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
mod progress;
pub mod query;
pub mod records;
mod records_window;
mod rest;
mod row;
pub mod scan;
mod search;
pub mod selection;
pub mod session;
pub mod settings;
mod shortcuts;
pub mod size;
pub mod sort;
mod start;
mod swipe;
mod toolbar;
mod trash;
pub mod tree;
pub mod view;
mod window;
pub mod words;

/// The system this is built for. Everything else asks for it by this name, so
/// that another could take its place.
pub use mac as system;
