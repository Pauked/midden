# How SpaceMonger works

Notes from reading the [1.4 source](https://github.com/seanofw/spacemonger1)
and the author's
[post-mortem](https://www.werkema.com/programming/the-spacemonger-1-x-post-mortem/).

## Scan

- One recursive walk, on the same thread as the window. It handles waiting
  window messages about every 200 ms, so Cancel still works.
- It reads sizes and dates from the directory listing itself and doesn't open
  ordinary files.
- Each folder keeps parallel arrays (names, sizes, dates, children) that double
  when full, and a running total. There is no second pass to add sizes up.
- Each folder is sorted by size once, when its listing ends, with a radix sort:
  eight passes, one per byte of the size.

## Layout

1. Take the folder's items, largest first.
2. Deal them into two groups, each item going to whichever group is smaller so
   far.
3. Cut the rectangle across its longer side, in proportion to the two groups.
4. Repeat on each half until it holds one item or is too small to split.
5. A folder gets a 12 pixel title strip and a 3 pixel border, and its contents
   are laid out inside.

Stopping at a minimum block size (32 × 24 pixels by default) is what keeps it
quick: folders too small to see are never opened. A folder that is visible costs
more the more items it holds, because they are dealt out again at every cut.

## Known faults in 1.4

- File sizes are rounded down to a whole cluster, though the comment says up.
  With 4K clusters, files under 4K count as nothing.
- Hard links are counted once for every name.

## What midden does differently

- Sizes are added up with exact integers, with no limit on disk size in
  practice.
- Equal sizes are ordered by name, so the picture is the same on every scan.
- Regions rounded down to no width or height are left out.
- The aspect-ratio setting is left out until there is a reason for it.
