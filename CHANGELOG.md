# Changelog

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
