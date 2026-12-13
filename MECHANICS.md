# Mechanics sheet

Rules and numbers this rebuild uses, and where each one comes from. Values marked
**found** were read out of the original's program files (the function address and the
library it lives in are given). Values marked **estimated** were looked for in the
program files and not found there; they are sensible defaults and can be changed.

Inside the original every length is stored in feet. Where a default exists for both
unit systems the original keeps a pair (a value in feet for imperial projects and a
value in metres for metric projects) and picks one from the project's units. This
rebuild also stores feet and shows millimetres or feet-and-inches.

## Snapping (library: the model database DLL)

| Rule | Value | Source |
| --- | --- | --- |
| Length snap steps, metric | 1000, 100, 20, 5 mm | found: default metric snaps, function 0x180959650, table 0x181e07bc0 |
| Length snap steps, imperial | 4', 6", 1", 1/4" | found: default imperial snaps, function 0x180959610, table 0x181e07ba0 |
| Angle snap steps | 90, 45, 15, 5, 1 degrees | found: default angle snaps, function 0x1809595d0, table 0x181e07be0 |
| Which step is used | the smallest step that still covers about 5 pixels at the current zoom (10 pixels of arc for angles) | estimated: the pixel thresholds were not found |
| Object snap reach | 9 pixels | estimated |
| Object snaps on by default | endpoints, midpoints, intersections, nearest | estimated |

## Views and scales

| Rule | Value | Source |
| --- | --- | --- |
| Default drawing scale, metric | 1 : 100 | found: default view scale, function 0x1811259f0, constant 0x181c0d490 (0.01) |
| Default drawing scale, imperial | 1 : 96 (1/8" = 1'-0") | found: same function, constant 0x181bea790 (0.0104166) |
| Detail level from scale, metric | coarser than 1:50 is Coarse, down to 1:10 is Medium, finer is Fine | found: default scale bounds, function 0x1811b57a0, table 0x181edf768 = {50, 10} |
| Detail level from scale, imperial | bounds 1:48 and 1:12 | found: same function, table 0x181edf770 = {48, 12} |
| Elevation marker body radius | 1/4" on paper (6.35 mm) | found: interior elevation default body radius, function 0x1802a7480, constant 0x180a18d20 (host-objects DLL) |
| Printed pen widths 1..16 | 0.10 ... 10 mm | estimated: the pen table was not found |
| Sheet size | A1 (841 x 594 mm) or 36" x 24" | estimated |
| Mouse wheel zoom speed | about 25% per notch | estimated |

## Building elements

| Rule | Value | Source |
| --- | --- | --- |
| Floor thickness | the total thickness of its type | found: floor default thickness, function 0x1802e4e00 (host-objects DLL) |
| Roof thickness | the total thickness of its type | found: roof default thickness, function 0x1803a4010 (host-objects DLL) |
| Glazed (curtain) roof thickness | 4" imperial, 100 mm metric | found: same function, constants 0x180a4fa70 (0.3333 ft) and 0x1809fde78 (0.1 m) |
| Wall height | read from the wall's own settings, not a fixed number | found: wall height getter, function 0x1807f5ee0 (host-objects DLL) |
| New wall's top | the level above; 8000 mm when there is none | estimated: comes from the original's templates, which are not in the program folder |
| Level 2 height in a new project | 4000 mm, or 10' | estimated: same reason |
| Curtain wall layout rule default | fixed number, 4 | found: spacing rule defaults, functions 0x180ac10e0 (number 4), 0x180ac10d0 (angle 0), 0x180ac1100 (margin 0) |
| Roof slope for a new roof | 30 degrees, all edges sloping | estimated |
| Room area | measured at the wall faces | estimated |

## Stairs, ramps and railings (library: the stairs and ramps DLL)

| Rule | Value | Source |
| --- | --- | --- |
| Stair types in a new project | three: assembled, cast-in-place, precast | found: add default stair types, function 0x1802f7d50 (construction methods 0, 1, 2) |
| Stair rules | each type carries a maximum riser height, a minimum tread depth and a minimum run width | found: type getters 0x1800b56d0, 0x1800b56f0, 0x1800b56e0 |
| Maximum riser height | 180 mm | estimated: the number comes from the original's templates |
| Minimum tread depth | 280 mm | estimated: same reason |
| Minimum run width | 1000 mm | estimated: same reason |
| Number of risers | the stair's height divided by the maximum riser height, rounded up | estimated (follows from the rule above) |
| Ramp maximum slope | 1 : 12 | found: add default ramp type, function 0x18009f450 (12.0) |
| Ramp maximum incline length | 30' imperial, 10 m metric | found: same function, constants 0x1805f74d8 and 0x1805f2c28 |
| Ramp thickness | 3" imperial, 150 mm metric | found: same function, constants 0x1805f20a0 (0.25 ft) and 0x1805f74d0 (0.15 m) |
| Ramp default height | 3' | found: ramp default height, function 0x180070db0, constant 0x1805f17d8 |
| Railing height | 3' imperial, 900 mm metric | found: add default railing type, function 0x1803cf080, constants 0x1805f17d8 and 0x18063ab88 |
| Railing second size | 5 1/2" imperial, 140 mm metric (used here as baluster spacing) | found: same function, constants 0x18063ab80 and 0x18063ab78; what it measures is inferred |

## Window layout and colours

| Rule | Value | Source |
| --- | --- | --- |
| Left dock | 275 wide; Properties above, Project Browser below | found: the original's default layout file |
| Panels hidden at first | system browser, rebar browser, fabrication parts, work plane viewer and others | found: same file (not built here) |
| Panel backgrounds | #EFEFEF, #E1E1E1, #BBBBBB, #A6A6A6 | found: the original's light theme file |
| Text | #000000 | found: light theme file |
| Buttons and fields | #FEFEFE | found: light theme file |
| Selected item | #CAE2F7 | found: light theme file |
| Item under the pointer | #D1EBFA to #C6E8F7 | found: light theme file |
| Focus border and halo | #0160BF and #4195DB | found: light theme file |
| Disabled | #C0C0C0 | found: light theme file |
| Search box background | #F2F2F2 | found: light theme file |
| Ribbon tabs and their order | Architecture, Structure, Systems, Insert, Annotate, Analyze, Massing & Site, Collaborate, View, Manage, Modify | estimated: built at run time in the original, not found as a list |
| Two-letter keyboard shortcuts | WA, DR, WN, LL, GR, MV, CO, RO, MM, TR, DI, ... | estimated: the shortcut file was not found |
| Rendering exposure default | -9 (not used: rendering is not built) | found: the original's render settings file |

## Commands

The original's own list of commands has 590 entries (read from its programming
interface library). The ones built here are on the ribbon as buttons. The rest are
listed under "More" on each ribbon tab, marked as not built yet.

## Where this rebuild differs

- Projects are saved in this program's own file format; the original's project and
  family files cannot be opened or saved.
- Types are named and sized in millimetres even in a feet-and-inches project.
- Shafts, rooms and tags are drawn but shafts do not cut floors in 3D.
- Roofs are hip roofs over convex outlines; other outlines get a flat roof.
- Stairs are single straight runs.
