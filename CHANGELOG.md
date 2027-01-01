# Changelog

## 0.0.32

### Changed

- Quick Look is only for files, and for folders the Finder shows as one file, such as apps. For any other folder it showed little more than an icon, and macOS could go on reading everything in it

### Fixed

- A Quick Look window closes when midden quits. It was left behind, and for a big folder went on reading the drive
- midden no longer freezes when a second Quick Look is asked for while the first is stuck on a slow drive

## 0.0.31

### Added

- **Scan This Folder Again**, in the menu of any folder on the map, in the list or in the path across the top, scans only that folder and puts it in the map of the whole drive. On a big drive where one folder has changed, that saves scanning all of it
- The date of the whole scan stays, with the folder's newer one beside it until everything is scanned again. Changes lists what is different in that folder, and says it is about that one only. Scan History has only whole scans, as before
- If the folder has gone, it is taken off the map and the sizes above it are put right. Not if the drive isn't connected, or the folder it was in can't be read
- It leaves the map alone and says why if the folder can't be read, is only in the cloud, has another drive in its place, or is in an old Time Machine backup, where folders are shared between dates
- When something on the map isn't on the disk any more, midden says where it was and when that was scanned, and has a button to scan the nearest folder that is still there

### Changed

- What goes wrong is in a red strip across the top, until it is dismissed or something else is done. It was in small letters at the bottom, after a long path, and easy to miss

## 0.0.30

### Added

- **Scan Again**, beside the date of the scan, does the same as Command-R. Rest the pointer on it to see how long the last scan took. Nothing is asked first, as the map stays until the new scan ends and Stop gives it up

### Changed

- Details above the list start with a box about everything that was scanned, whatever is selected. What you point at or select is under it

### Fixed

- Clicking the name of what was scanned, or of the folder on show, did nothing if you were already there. It now lets go of what is selected

## 0.0.29

### Added

- `midden compare <scan> <scan or folder>` lists what is only in a saved scan, what is only in the backup it is compared with, and what is another size, with how many files and how much space, by folder. The drive that was scanned doesn't have to exist any more. It reads files from `midden scan` and scans saved by midden's window
- `--from` and `--in` pick a folder in each, so that `Dropbox` can be compared with `Dropbox-Mirror`. How accents are written and capitals make no difference
- What couldn't be read is listed as "Can't tell", never as missing or as safe. A scan from the window doesn't have the length of files, so sizes that don't fit are listed apart, as "May differ"
- `--files` lists every file, and `--to` saves the list in a new file that only you can read

## 0.0.28

### Added

- `midden scan <folder> --to <file>` scans a folder or drive with no window, and saves a record of it to a file you name. It is for keeping a list of what is on a drive in case the drive fails, and can be run on a schedule. The file is compressed, only you can read it, and it has the length of every file and every name of one with several hard links, which the window's own saved scans leave out
- A scan that fails never harms the last good one. If the drive isn't connected or goes away, the scan is stopped, or there is nothing to save, midden says why, exits with an error and leaves the file as it was. It also won't replace a scan of another folder, or a file that isn't a scan
- It says how many files and folders couldn't be read, names them with `--list-unreadable`, and warns if it is running without Full Disk Access

## 0.0.27

### Changed

- Close is at the bottom right of every window that has it, and any other button is at the left. In Scan History, Clear History can't be undone and was right beside it

### Fixed

- A Time Machine backup on an older Mac disk (HFS+) is no longer counted several times over. A folder that didn't change is the same folder in every backup, and midden counted what was in it for each one: a 319 GB disk came out as 1 TB and 9.4 million files, where it holds 280 GB and 2.1 million. It is now counted once, as files with several hard links already were
- In Scan History, what is said about a scan when the pointer is over it is now above its row. For the last one, it used to cover Close and Clear History

## 0.0.26

### Fixed

- Security update for `zbus` (RUSTSEC-2026-0724). It's only used on Linux, so the Mac app was never affected

## 0.0.25

### Added

- About has links to midden's page on paulhealey.io and to its code on GitHub

### Changed

- Scans of external drives are quicker. On an SSD, 1.7 million files take about 18 seconds, where they took 22. On a spinning drive, 12 million take under 6 minutes, where they took just over. A folder's files are looked up in an order closer to where they are on the disk, each folder is asked about once instead of twice, and an external drive that says it is an SSD is read with 12 threads in place of 8. The Mac's own disk takes as long as before

## 0.0.24

### Added

- **Scan History**, from the date at the top right of the map, the start screen, the View menu or `Shift-Command-Y`: every scan with when it was, how long it took, files a second, size, the change since the last one, free space and what couldn't be read. Pick one drive or folder for a chart of its size over time. The last 1,000 scans are kept

### Changed

- How a scan is going is now in a blue bar across the top, for a first scan as well as a refresh. It fills up as the scan goes, says how much is done and about how long is left, and has the Stop button. It used to be in small grey text at the bottom, away from the bar that said a refresh was going on. The bar is still yellow when the map is from a saved scan
- midden has no `unsafe` code of its own any more, and the compiler now refuses it. Folders are read with Rust's standard library, and the drives come from macOS's `df` and `mount`
- Quick Look opens in a window of its own, which macOS's `qlmanage` shows, in place of the panel the Finder uses

## 0.0.23

### Changed

- A scan takes about half the memory it did: a scan of a whole drive of 2.4 million files ends at about 270 to 400 MB, where it used to take 545 MB. Nothing works differently

### Fixed

- A scan of more than about 4.3 billion files and folders stops there, says so and shows what it found. Past that, sizes and counts would have gone wrong without a word

## 0.0.22

### Added

- `--fresh`, given with a folder on the command line, scans it again even if there is a saved scan, and saves the new one in its place. Handy for timing a scan

### Fixed

- A scan no longer waits on Dropbox, OneDrive, iCloud Drive and the like. A folder that is only in the cloud is shown empty, as nothing in it is on this Mac, and is left unopened, so the scan doesn't have its contents fetched. Until now a whole-drive scan could seem to stall for minutes while they were. Sizes are as before: what is on this Mac

## 0.0.21

### Fixed

- During a search, a block of items too small to show one by one is only lit if something in it was found. It used to be half lit if anything in the folder around it was

## 0.0.20

### Changed

- In the demo, a few things have changed since its saved scan, so refreshing it has something to show under Changes. Nothing else works differently

## 0.0.19

### Changed

- About says that midden was inspired by SpaceMonger v1, the original, and not a later version
- The three largest source files are split into smaller ones, by what each part does. Nothing works differently

## 0.0.18

### Added

- **Details above the list**, in Settings: the size, share, number of files and date of whatever you point at or go to with the arrow keys stay in sight there, and are about the folder on show the rest of the time. The popup at the pointer has its own setting, so you can have either or both
- A scan of a whole drive says how many of its files and folders it has got through, such as "2,756,930 of about 13 million items", and about how long is left. Refreshing says so for a folder too, going by the last scan
- **Changes**, above the list after a refresh: what is new, gone, bigger or smaller since the scan before, in the folder on show and everything below it, largest first, and what it all comes to. A folder with many small changes is listed as one. Something that was only moved or renamed is left out. midden keeps just the differences, not the old scan
- **Stop**, beside the count at the bottom, or `Command-.`. Stopping a refresh leaves the map as it was, and stopping a first scan goes back to the start screen

### Fixed

- A folder with a very large number of files is added to the map as it is read. Until now the scan seemed to stop until all of it was in

## 0.0.17

### Added

- **Help**, in the app: what the map shows, what can be typed to find files, what "Not in this scan" is, what midden will and won't move to the Trash, and what it keeps on your Mac. It is under Help > midden Help, `F1`, and on the start screen and in About, and the **?** beside the Find box goes straight to what can be typed there

### Fixed

- The keyboard shortcuts open at their full size, without sliding

## 0.0.16

### Added

- **Find** (`Command-F`): files and folders by name, by ending such as `.mkv .mp4`, or with wildcards such as `film*.mkv`, in the folder on show and everything below it. It says how many there are and how much space they take up, lists the largest 1,000, and dims everything else on the map. It keeps up with typing on a disk of millions of files
- midden remembers the last 20 searches that found something, under **Recent** beside the box, and `Up` goes back through them. They are only kept on this Mac, and can be cleared
- **Name** and **Size** above the list sort it by either, and a second click turns the order round. It stays that way next time
- **Only These** (`Shift-Command-F`) redraws the map with nothing but what was found, so you can see a disk as if it held only films

### Changed

- Coloured by kind, code now covers Delphi and Pascal, C++, C#, Go, Java, PHP, Ruby, SQL, CSS, shell scripts and more, and `.bmp` and `.ico` are pictures
- Very full folders are drawn faster, as their sizes are looked up once
- The bar about a saved scan turns blue, with a spinner, while it is being refreshed, so that you can see at a glance that something is happening
- The Trash is called the Bin on a Mac that calls it that, as in British English

## 0.0.15

### Added

- The window opens where you left it, at the same size

### Changed

- The keyboard shortcuts have a window of their own, in groups: `?`, Help > Keyboard Shortcuts, or the button on the start screen. About is only about midden
- The Free Space button is not lit in a folder, where there is none to show, and says why
- Everything that only works on a Mac is in one folder of the source, `src/mac`, so that Linux could have one beside it. Nothing works differently

## 0.0.14

### Added

- **Open** and **Open With** for a file, in its menu and the File menu. Open With lists the apps the Mac offers, the usual one first, and **Other…** picks any app
- **Quick Look** at what is selected, with `Space` or `Command-Y`
- The start screen works from the keyboard. `Down` goes from the empty box to the drives and favourites, `Tab` to every button, and `Return` opens the one with a line round it
- A star beside each favourite there
- midden's icon in the About window
- Several items can be selected at once, to move to the Trash together or copy their paths. `Command`-click adds one or takes it away, in the list or on the map. `Shift`-click, or `Shift` with `Up` and `Down`, selects a run in the list. The bottom line says how many there are and their size. There is one question, naming the largest, and if any of them can't be moved then none is
- With the list hidden, the arrow keys go from block to block on the map. `Return` opens a folder and `Escape` goes up
- How much of a drive is free, across the top at every level
- **Appearance**, in Settings: light, dark or the same as the Mac, which it was already

### Fixed

- After `Tab` on the map, the arrow keys went from button to button and not through the files
- After moving with the keyboard, the bottom line is about what is selected, and not what the pointer was left on

## 0.0.13

### Added

- **Biggest Files**, above the list or `Command-B`: the 100 largest files in the folder on show, at any depth, so on a whole drive the 100 largest anywhere on it. Each says which folder it is in. Double-click or `Return` goes to that folder
- `cargo run --example screens` draws it
- A log of what it opened, scanned, saved and couldn't do, and how long each took: `~/Library/Logs/midden/midden.log`, or Help > Show Log in Finder. It has folder names in it and stays on this Mac
- A key to the colours of the levels, as sizes and kinds have
- Who made it, in the About window

### Changed

- The buttons have icons and are in groups: where to look, zooming, what to show, and Favourite, whose star fills in. Settings and About are at the far right. In a narrow window only the icons show. Resting on one gives its name and shortcut
- Colouring by size tells files of 100 GB and 1 TB from those of 10 GB
- `Command-O` shows the drives and favourites, as the Open button does. Choosing a folder is `Shift-Command-O`

### Fixed

- The Dock shows midden's own icon while it is open
- Picking another drive while a scan of the main disk was on show opened the empty folder where that drive is attached, instead of the drive

## 0.0.12

### Added

- `cargo run --example screens` also draws the map coloured by kind of file, and the question before something goes to the Trash

## 0.0.11

### Added

- Move to Trash, from an item's menu, the File menu or `Command-Delete`. It always asks first, showing the path, the size and how many files, and never deletes. It refuses drives, your home folder and its usual folders, anything of macOS's, and anything that has changed since the scan. What was moved leaves the map at once, and shows as "Moved to the Trash" on a whole drive, as the space is still in use
- Resting the pointer on something says its share of the folder it is in, how many files it holds and when it last changed
- The map can be coloured by size or by kind of file, with a key to the colours: `Command-J`, or in the settings
- Settings (`Command-,`): the colours, what is shown, and how much space saved scans take up, with a button to clear them
- Each part of the path across the top has the same menu as an item on the map, so any of them can be copied or revealed
- `Option-Command-C` copies the path of what is selected, as in the Finder

### Changed

- Scans of an external SSD are at least a fifth quicker, by reading folders that are close together on the disk one after the other
- Saved scans also keep when files last changed, so older ones are ignored and each folder is scanned afresh once

## 0.0.10

### Added

- A drive's free space is on the map, beside its files, so the map shows how full the drive is
- "Not in this scan": how much is in use that the scan didn't find, such as snapshots, other volumes on the same disk and folders midden may not read. During a scan it is what is still to come
- "Free Space" button, menu item and `Command-E` to show or hide both

### Changed

- Counts have commas: "1,423,563 files"
- Saved scans also keep how full the drive was, so older ones are ignored and each folder is scanned afresh once

## 0.0.9

### Added

- `cargo run --example reel` draws a short film of the demo, a disk being scanned and looked into, the same every run

## 0.0.8

### Added

- Menus across the top of the screen, with the same shortcuts as the keyboard. What would do nothing just now is greyed out
- `?` shows the keyboard shortcuts, as `Command-/` does
- An app icon, a small map of a disk, drawn by `cargo run --example icon`

### Changed

- Dates use jiff, as chrono is no longer maintained

### Fixed

- "About midden" in the menu opens the About window, not an empty macOS one

## 0.0.7

### Added

- A demo: `midden --config <file>` with `environment = "demo"` shows an invented Mac, for screenshots and for showing people. It can't open, list or reveal anything real
- `cargo run --example screens` draws the demo's screens as pictures, the same every run

### Changed

- A saved scan's date is when the scan finished, not when its file was written

## 0.0.6

### Added

- The drive or folder you scanned is named in large type above the map and in the title bar, wherever you are in it
- The path has a line of its own. Click any folder in it to go there
- When the scan was made is always shown, not only for a saved one
- Reveal in Finder (`Shift-Command-R`) and Copy Path, from a two-finger click on a block or a row

## 0.0.5

### Added

- A folder you have scanned before opens straight away as it was last time, with a banner to say when that was. Click it, or press `Command-R`, to scan again: the old map stays until the new one is ready, and you keep your place
- The start screen shows when each drive and favourite was last scanned
- Keyboard shortcuts for getting about, the same as the Finder's where it has them: arrows to move and open, `Command-[` and `Command-]` for back and forward, `Command-1` to `Command-9` for favourites. `Command-/` lists them all
- `Control-Command-F` for full screen, `Command-M` to minimise and `Command-W` to close
- Swipe with two fingers on the trackpad to go back and forward
- An About window with the version, the build date and the shortcuts

### Changed

- Going up or back selects the folder you came from

### Fixed

- Names in Japanese, emoji and other characters the built-in font lacks no longer show as boxes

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
