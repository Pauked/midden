//! What can be done with a file or folder, from a click with two fingers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{Button, Id, Response, Ui};

use crate::disk::Disk;
use crate::system::apps;
use crate::tree::{NodeId, Tree};
use crate::window::Wish;
use crate::words;

/// `can_scan` is whether nothing is being scanned yet.
pub fn show(
    response: &Response,
    tree: &Tree,
    nodes: &[NodeId],
    disk: &'static dyn Disk,
    can_scan: bool,
) -> Option<Wish> {
    let mut wish = None;
    response.context_menu(|ui| {
        let &[node] = nodes else {
            wish = for_several(ui, tree, nodes);
            return;
        };
        let path = tree.path(node);
        if !tree.is_folder(node) {
            if ui.button("Open").clicked() {
                wish = Some(Wish::Open(path.clone()));
            }
            if let Some(picked) = open_with(ui, &path, disk) {
                wish = Some(picked);
            }
        }
        let can_look = !tree.is_folder(node) || is_package(ui, &path, disk);
        if can_look {
            if ui.button("Quick Look").clicked() {
                wish = Some(Wish::QuickLook(path.clone()));
            }
            ui.separator();
        }
        if ui.button("Reveal in Finder").clicked() {
            wish = Some(Wish::Reveal(path.clone()));
        }
        if ui.button("Copy Path").clicked() {
            ui.ctx().copy_text(path.display().to_string());
            ui.close();
        }
        if tree.is_folder(node) {
            ui.separator();
            let (label, again) = match tree.parent(node) {
                Some(_) => ("Scan This Folder Again", Wish::RefreshFolder(path.clone())),
                None => ("Scan Again", Wish::Refresh),
            };
            if ui.add_enabled(can_scan, Button::new(label)).clicked() {
                wish = Some(again);
            }
        }
        ui.separator();
        if ui.button(words::localised("Move to Trash…")).clicked() {
            wish = Some(Wish::AskToTrash(vec![path]));
        }
        if wish.is_some() {
            ui.close();
        }
    });
    wish
}

/// Only what makes sense for them all at once.
fn for_several(ui: &mut Ui, tree: &Tree, nodes: &[NodeId]) -> Option<Wish> {
    let count = nodes.len();
    if ui.button(format!("Copy {count} Paths")).clicked() {
        ui.ctx().copy_text(tree.paths_as_text(nodes));
        ui.close();
    }
    ui.separator();
    let trash = ui.button(format!("Move {count} Items to {}…", words::trash()));
    trash.clicked().then(|| {
        ui.close();
        Wish::AskToTrash(nodes.iter().map(|&node| tree.path(node)).collect())
    })
}

/// The first app is the one that Open uses.
fn open_with(ui: &mut Ui, path: &Path, disk: &'static dyn Disk) -> Option<Wish> {
    let menu = ui.menu_button("Open With", |ui| {
        let mut wish = None;
        let apps = apps_for(ui, path, disk);
        for (index, app) in apps.iter().enumerate() {
            let name = apps::name(app);
            let label = match index {
                0 => format!("{name} (usual)"),
                _ => name,
            };
            if ui.button(label).clicked() {
                wish = Some(Wish::OpenWith(path.to_owned(), app.clone()));
            }
            if index == 0 {
                ui.separator();
            }
        }
        if apps.len() > 1 {
            ui.separator();
        }
        if ui.button("Other…").clicked() {
            wish = Some(Wish::OpenWithOther(path.to_owned()));
        }
        wish
    });
    menu.inner.flatten()
}

fn apps_for(ui: &Ui, path: &Path, disk: &'static dyn Disk) -> Arc<Vec<PathBuf>> {
    once(ui, "apps", path, || Arc::new(disk.apps_for(path)))
}

fn is_package(ui: &Ui, path: &Path, disk: &'static dyn Disk) -> bool {
    once(ui, "is package", path, || disk.is_package(path))
}

/// Asks once for each file or folder, not for every frame its menu is open.
fn once<T: Clone + Send + Sync + 'static>(
    ui: &Ui,
    what: &str,
    path: &Path,
    ask: impl FnOnce() -> T,
) -> T {
    let id = Id::unique(what);
    let known: Option<(PathBuf, T)> = ui.data(|data| data.get_temp(id));
    match known {
        Some((asked, answer)) if asked == path => answer,
        _ => {
            let answer = ask();
            ui.data_mut(|data| data.insert_temp(id, (path.to_owned(), answer.clone())));
            answer
        }
    }
}
