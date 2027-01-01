# Using midden

Most of what is here is in the menus too, and **Help > midden Help** has the
short version of this page.

## With the pointer

| Do | To |
|---|---|
| Click a drive or favourite, or drop a folder on the window | Scan it |
| Point at a block or a row in the list | See its path and size at the bottom. Rest there for its share, files and date, or tick **Details above the list** in Settings to keep those in sight, under a box about everything that was scanned |
| Click | Select it |
| Double-click a folder | Show that folder on its own |
| Pick **Biggest Files** above the list | See the 100 largest files in the folder on show, at any depth. Double-click one to go to its folder |
| Pick **Changes** above the list, after a refresh | See what is new, gone, bigger or smaller since the scan before, at any depth. A folder with many small changes is listed as one: open it to see them. Anything only moved or renamed is left out |
| Click **Scan Again**, beside the date of the scan, or the yellow bar that is there when the map is from a saved scan | Scan the whole drive or folder again, whichever part of it is on show. Rest on the button to see how long the last scan took |
| Click with two fingers on a folder, then **Scan This Folder Again** | Scan only that folder and put it in the map. The date of the whole scan stays, with the folder's newer one beside it. A folder that has gone is taken off the map |
| Click **Scan … Again** in the red strip across the top | Put the map right when something on it isn't on the disk any more. It scans the nearest folder that is still there. **Dismiss** puts the strip away |
| Click **Stop** in the blue bar | Stop scanning. After a refresh the old map stays |
| Click **scanned** and its date, at the top right of the map, or **Scan History** on the start screen or in the View menu | See every scan so far: when, how long it took, how many files a second, its size, and the change since the one before. Pick one drive or folder for a chart of its size |
| Click **Find** and type part of a name, or endings like `.mkv .mp4` | See what matches in the folder on show, and how much space it takes up. Every word must be in the name, and any one of the endings will do. A folder that matches counts in full |
| Use `*` for anything and `?` for one character | Say how the whole name goes: `film*.mkv` starts with "film" and ends with ".mkv", `film*` just starts with it. Put a name with spaces in quotes: `"my film*.mkv"` |
| Click **Recent** beside it | Search for something again, or clear the list. The last 20 that found anything are kept |
| Tick **Only These** beside it | Show nothing on the map but what was found |
| Click **Name** or **Size** above the list | Sort by it. Click again to turn the order round |
| Click a folder in the path above the map | Go there. If it is the one on show, let go of what is selected |
| Click with two fingers, on an item or a part of the path across the top | Open a file, in its usual app or another, take a Quick Look at a file, reveal it in the Finder, copy its path, scan a folder again or move it to the Trash |
| Swipe right or left with two fingers | Go back or forward |

## From the keyboard

| Press | To |
|---|---|
| `Up`, `Down` | Move through the list, or the drives and favourites |
| Arrows, with the list hidden | Go to the next block on the map in that direction |
| `Tab` | On the start screen, move through every button. `Return` presses the one with a line round it |
| `Command`-click | Add an item to what is selected, or take it away |
| `Shift`-click, `Shift-Up`, `Shift-Down` | Select a run of items in the list |
| `Right`, `Return` or `Command-Down` | Open the selected folder, or the one a big file is in |
| `Left`, `Escape`, `Delete` or `Command-Up` | Go up a folder |
| `Shift-Command-Up` | Go to the top of the scan |
| `Command-[`, `Command-]` | Go back or forward |
| `Command-R` | Scan again |
| `Command-.` | Stop scanning |
| `Shift-Command-R` | Reveal what is selected in the Finder |
| `Space` or `Command-Y` | Take a Quick Look at the file that is selected. Not at a folder, unless it is shown as one file, as an app is |
| `Option-Command-C` | Copy the path of what is selected |
| `Command-Delete` | Move everything selected to the Trash, after asking once |
| `Shift-Command-G` | Go to a folder: type a path or part of a name. `Tab` finishes it, the arrows pick, `Return` goes |
| `Command-F` | Find files and folders by name. `Down` or `Return` goes to what was found, `Up` goes back through earlier searches, `Escape` puts the search away |
| `Shift-Command-F` | Show only what was found, or everything |
| `Command-O` or `Shift-Command-C` | Show the drives and favourites |
| `Shift-Command-O` | Choose a folder |
| `Command-1` to `Command-9` | Open a favourite |
| `Command-D` | Add or remove a favourite |
| `Command-L` | Show or hide the list |
| `Command-B` | List the 100 biggest files in the folder on show, at any depth, or the folder itself |
| `Command-E` | Show or hide free space, on a whole drive |
| `Command-J` | Colour the map by level, size or kind |
| `Command-,` | Show the settings |
| `Shift-Command-Y` | Show the scan history |
| `Control-Command-F` | Fill the screen, or stop |
| `Command-M`, `Command-W` | Minimise or close the window |
| `?` or `Command-/` | Show these shortcuts |
| `F1` | Show the help |

## What it can read

macOS asks before an app looks in Desktop, Documents, Downloads or another
drive, and hides some folders without asking. For complete sizes, turn midden on
in System Settings > Privacy & Security > Full Disk Access.

## What the sizes mean

Sizes are the space used on disk. A file or folder with several hard links is
counted once, where the scan first comes across it, links are not followed, and
other disks mounted inside the folder are left out. An old Time Machine backup
(on HFS+) is made of such links, so what didn't change between backups is shown
in only one of the dates. To see all that one date holds, scan its folder alone. Copies that share space on APFS are each counted in full. A folder
that is only in the cloud, in Dropbox, iCloud Drive and the like, is shown empty,
as nothing in it is on this Mac: midden doesn't open it, so nothing is fetched.
Files you have downloaded count in full, and those left in the cloud count as
nothing. One scan holds up to about 4.3 billion files and folders; past that it
stops, says so, and shows what it found.

A whole drive also shows its free space, and "Not in this scan": space in use
that the scan didn't find. That is snapshots, other volumes that share the disk,
and folders midden may not read. Full Disk Access, in System Settings under
Privacy & Security, lets it read more of them.

Discs and read-only disk images are not in the list of drives, as there is
nothing to clear on them.

## During a scan

During a scan of a whole drive, the blue bar across the top fills up as it goes. It
says how many of the files and folders have been read, out of about how many macOS says there are, and about how
long is left. A refresh goes by the last scan instead.

## Moving things to the Trash

Nothing is ever deleted, only moved to the Trash (the Bin, on a Mac in British
English), and only after asking. midden won't move a whole drive, your home folder or the usual folders in it, anything
that belongs to macOS, or anything that has changed since the scan.

## What it keeps

midden is light or dark as the Mac is, unless Settings says otherwise. Settings,
favourites and recent searches are kept in
`~/Library/Application Support/midden/settings.toml`. The window
opens where it was last time, at the same size, which macOS keeps with the app's
preferences.

The latest scan of each of the last ten folders is kept in
`~/Library/Caches/midden`, to show again without waiting, with what had changed
since the one before and which folders were scanned again by themselves. These files hold the
names of your files, so only you can read them. They can be deleted at any time.
To scan a folder again [from Terminal](#from-terminal) without opening its saved
scan:

```sh
midden --fresh /
```

The scan history is in `~/Library/Application Support/midden/scan-history.toml`:
the last 1,000 scans, with a few numbers for each and no names but that of the
folder scanned. Stopped scans are listed, but nothing is compared with them.

## From Terminal

The program is inside the app. To be able to type just `midden`, do this once,
then open a new Terminal window:

```sh
echo 'alias midden=/Applications/midden.app/Contents/MacOS/midden' >> ~/.zshrc
```

`midden --help` lists what it can do.

## Keeping a record of a drive

If a drive fails, a scan of it may be the only list of what was on it. This scans
one [from Terminal](#from-terminal), with no window, and saves the result to a
file:

```sh
midden scan /Volumes/Photos --to ~/Documents/photos.scan
```

- **Keep it on another drive** from the one it is a record of. The folder it goes
  in must be there already.
- It is separate from the window's saved scans and the scan history. midden never
  tidies it away, and the window can't open one yet.
- It is compressed, and holds the name, size and date of everything in the folder,
  so only you can read it. If the drive it goes on can't keep it private, nothing
  is saved.
- **If anything goes wrong, a file already there is left as it was**, and midden
  exits with an error: the drive isn't connected or goes away, the scan is
  stopped, or there is nothing in the folder.
- It replaces only a scan of the same folder. For anything else, use another name.
- Files and folders that couldn't be read are counted, but don't stop it being
  saved. `--list-unreadable` names them.
- A folder called `scan` can still be opened in the window: `midden ./scan`.

To run it on a schedule with `launchd`, write every path in full, as it knows
nothing of `midden` on its own or of `~`:

```xml
<key>ProgramArguments</key>
<array>
  <string>/Applications/midden.app/Contents/MacOS/midden</string>
  <string>scan</string>
  <string>/Volumes/Photos</string>
  <string>--to</string>
  <string>/Users/you/Documents/photos.scan</string>
</array>
```

midden then has the Full Disk Access you gave the app. From Terminal it has
Terminal's instead, which may be less, and then it misses files. It warns you if
it has none.

## Comparing a scan with a backup

This compares a scan with a backup, and lists what is in only one of them, or is
another size. The drive that was scanned doesn't have to exist any more:

```sh
midden compare ~/Documents/photos.scan /Volumes/Spare/Photos-Mirror
```

- The first is a file from `midden scan`, or a scan saved by midden's window. The
  second is another of those, or a folder, which is scanned now.
- To compare only part of either, name a folder in it: `--from Dropbox` for the
  first, `--in Dropbox-Mirror` for the second. The names of the top folders are
  never compared.
- Capitals and how accents are written make no difference, as disks and copies
  change them.
- Differences are listed by folder, the largest first. A folder that is wholly in
  only one of them is one line. `--files` lists every file.
- The list is of your files, so `--to missing.txt` saves it in a new file that
  only you can read, and prints only the totals.

| It says | For |
|---|---|
| Only in the first | What is missing from the second: it isn't there under that name in the same folder |
| Only in the second | What has been added, or was never in the first. Something moved or renamed is in both of these lists |
| Different size | A file that is there, but isn't as long |
| May differ | A file that takes up another amount of space, when a scan doesn't say how long it was. The scans the window saves don't |
| Can't tell | What one of the scans couldn't read |

It goes by names and sizes. It doesn't open files, so it can't tell if one of the
same size has other contents, or is only in the cloud.

In a script, it exits with 0 if everything in the first is in the second,
1 if something isn't or midden can't tell, and 2 if it couldn't do the comparison.

## If something looks wrong

**Help > Show Log in Finder** finds
`~/Library/Logs/midden/midden.log`: what midden opened, scanned and saved, how
long each took, and what it couldn't do. To watch it while using the app:

```sh
tail -f ~/Library/Logs/midden/midden.log
```

It has folder names in it, only you can read it, and it is never sent anywhere.
It starts again at 2 MB, keeping the last one as `midden.old.log`.
