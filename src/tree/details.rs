//! What a scan kept as a record has, and the map does without to save memory:
//! the length of every file, and every name of one with several.

use std::ffi::OsStr;

use super::{FolderId, NodeId, Tree};

/// Another name of a file that is counted where it was first found.
const COUNTED_ELSEWHERE: u8 = 4;
/// A folder that was not looked in, so being empty says nothing.
const NOT_LOOKED_IN: u8 = 8;

impl Tree {
    /// The same tree, made to keep the details of everything added from now on.
    #[must_use]
    pub fn with_details(mut self) -> Self {
        self.lengths = Some(vec![0; self.nodes.len()]);
        self
    }

    #[must_use]
    pub fn has_details(&self) -> bool {
        self.lengths.is_some()
    }

    /// Says how many bytes long a file is, if the tree keeps details.
    pub fn set_length(&mut self, file: NodeId, length: u64) {
        if let Some(lengths) = &mut self.lengths {
            // Most have none until they are said to.
            lengths.resize(self.nodes.len(), 0);
            lengths[file.index()] = length;
        }
    }

    /// How many bytes long a file is, whatever space it takes up. `None` if
    /// that was not kept.
    #[must_use]
    pub fn length(&self, file: NodeId) -> Option<u64> {
        let lengths = self.lengths.as_ref().filter(|_| !self.is_folder(file))?;
        Some(lengths.get(file.index()).copied().unwrap_or(0))
    }

    /// Adds another name of a file that has been counted, which takes no space.
    pub fn add_other_name(&mut self, parent: FolderId, name: impl AsRef<OsStr>) -> NodeId {
        let id = self.add_file(parent, name, 0);
        self.nodes[id.index()].flags |= COUNTED_ELSEWHERE;
        id
    }

    #[must_use]
    pub fn is_counted_elsewhere(&self, id: NodeId) -> bool {
        self.nodes[id.index()].is(COUNTED_ELSEWHERE)
    }

    /// Adds a folder whose contents are not known.
    pub fn add_unknown_folder(&mut self, parent: FolderId, name: impl AsRef<OsStr>) -> FolderId {
        let folder = self.add_folder(parent, name);
        self.nodes[folder.node().index()].flags |= NOT_LOOKED_IN;
        folder
    }

    /// Whether what is in a folder is not known, as it was not looked in.
    #[must_use]
    pub fn is_unknown_inside(&self, id: NodeId) -> bool {
        self.nodes[id.index()].is(NOT_LOOKED_IN)
    }
}
