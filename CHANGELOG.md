# Changelog

## 0.0.4

### Added

- A start screen with your drives, how full each one is, and your favourites. Nothing is scanned until you pick something
- Go to Folder (`Shift-Command-G`): type a path or part of a name and pick from what fits. It searches the scan on show too, and goes straight to a folder that is already in it
- `Choose Folder…` (`Command-O`), and dropping a folder on the window
- Favourites, kept between runs along with whether the list is shown and how wide it is

### Changed

- The folder on the command line is optional
- Opening something else stops the scan that was running

## 0.0.3

### Added

- The map fills in while the scan runs, redrawn once a second. You can select and zoom straight away, and you keep your place when the scan ends
- A list of what is in the folder on show, largest first, with sizes. It names even the files too small for the map. Click a row to select it, double-click a folder to open it, and point at a row to see its block outlined. The `List` button hides it
- The bottom line shows how much the scan has found so far
- Notes on what became of SpaceMonger after 1.4

## 0.0.2

### Changed

- Scanning is about five times faster, so a disk with over a million files is practical to look at

### Fixed

- Scanning the whole main disk no longer counts most of it twice

## 0.0.1

### Added

- The classic layout: a folder's contents as nested rectangles sized by the space they use, arranged the way SpaceMonger did it
- A scanner that reads the space used by everything in a folder, counts hard links once, stays on one volume and counts what it couldn't read
- A window with the map: click to select, double-click or use the buttons to zoom, and point at a block to see its path and size
