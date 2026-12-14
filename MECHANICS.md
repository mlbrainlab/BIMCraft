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
| New wall's top | the level above; 8000 mm when there is none | estimated: not stored in the templates (they hold no walls and no such setting was found) |
| Level 2 height in a new project | 4000 mm metric, 10' imperial | found: decoded from the level records of the original's default templates (DefaultMetric.rte, default.rte) |
| Generic wall width | 200 mm metric, 8" imperial | found: wall types of the same templates (the reader lists every wall type with its layer widths) |
| Views in a new project | floor and ceiling plans for Level 1 and Level 2, four elevations, a Site plan; 1:100 metric, 1/8" = 1'-0" imperial | found: view records of the same templates |
| Curtain wall layout rule default | fixed number, 4 | found: spacing rule defaults, functions 0x180ac10e0 (number 4), 0x180ac10d0 (angle 0), 0x180ac1100 (margin 0) |
| Roof slope for a new roof | 30 degrees, all edges sloping | estimated |
| Room area | measured at the wall faces | estimated |

## Stairs, ramps and railings (library: the stairs and ramps DLL)

| Rule | Value | Source |
| --- | --- | --- |
| Stair types in a new project | three: assembled, cast-in-place, precast | found: add default stair types, function 0x1802f7d50 (construction methods 0, 1, 2) |
| Stair rules | each type carries a maximum riser height, a minimum tread depth and a minimum run width | found: type getters 0x1800b56d0, 0x1800b56f0, 0x1800b56e0 |
| Maximum riser height | metric: 190 mm assembled stair, 180 mm cast-in-place and precast; imperial: 7" | found: stair type records of the original's default templates |
| Minimum tread depth | metric: 250 mm assembled, 280 mm cast-in-place and precast; imperial: 11" assembled, 12" the others | found: same records |
| Minimum run width | 1000 mm metric, 36" imperial | found: same records |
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
| Ribbon tabs and their order | Architecture, Structure, Concrete, Steel, Systems, Insert, Annotate, Analyze, Massing & Site, Collaborate, View, Manage, Add-Ins, Modify | found: read from the original's open window |
| Architecture tab panels | Select, Build, Circulation, Model, Room & Area, Opening, Datum, Work Plane (every tab starts with Select) | found: read from the original's open window |
| Quick bar | small pictures only: open, save, undo, redo, measure, aligned dimension, tag by category, text, default 3D view, section, thin lines, close inactive views | found: read from the original's open window (its sync, print and switch-windows buttons are not built) |
| Modify tab while working | the ribbon jumps to a green tab named "Modify \| what is selected or being placed" and goes back afterwards | found: a picture of the original's window supplied by the person; the greens are judged from that picture |
| Scale text in a feet-and-inches project | inches to the foot, such as 1/8" = 1'-0" | found: read from the original's open window |
| A plan view opens with | detail level Coarse, visual style Hidden Line | found: read from the original's open window |
| What sits on the Concrete and Steel tabs | reinforcement and steel connection commands | estimated: only the Architecture tab's contents could be read |
| Two-letter keyboard shortcuts | WA, DR, WN, LL, GR, MV, CO, RO, MM, TR, DI, ... | estimated: the shortcut file was not found |
| Rendering exposure default | -9 (not used: rendering is not built) | found: the original's render settings file |

## Commands

The original's own list of commands has 590 entries (read from its programming
interface library). The ones built here are on the ribbon as buttons. The rest are
listed under "More" on each ribbon tab, marked as not built yet.

## The original's project, template and family files

Worked out from the bytes of the original's own sample projects, templates and
families (no code of the original is used). Every row is "found" in that sense.

| Rule | Value |
| --- | --- |
| Container | a compound file (a small file system in a file) of named streams |
| Packed data | most streams hold gzip blocks; each block is followed by its check sum and size, and the reader verifies both |
| Long streams | stored in pages: 64,896 bytes of content, then 353 bytes that are not content (purpose unknown). All blocks pass their check sums only when read this way |
| Class list | one stream names every kind of object with the name and type of each field; classes are numbered in order of first appearance, starting at 12 |
| Element table | a count, then one 40-byte row per element that starts with the element's id |
| Element record | id (8 bytes), check value (4), length (4), data, length again (4). The data is the element's own fields in class-list order (parents first), then the objects it points at, and so on |
| A record is trusted | only when reading it this way ends exactly at its last byte; anything else is left out and reported |
| Lengths | feet |
| File information | text lines "Key: value" (release, build, identity); user names and folder paths are not read |
| Preview | a PNG picture inside its own stream |
| Family types | listed with their sizes in a text part of the family file |
| Duct, pipe, cable tray, conduit | a straight centre line (a point, a direction and two distances along it, in 3D), width or diameter, height, level; round sizes are written with a diameter sign |
| What a run carries | a number: 1 supply air, 2 return air, 3 exhaust air, 16 sanitary (1, 2 and 16 seen in the samples; the other names are estimated) |
| View | name, scale (drawing size over real size: 0.0104167 is 1:96), the level a plan was made from, its zero point and its right, up and toward-the-eye directions |
| View placed on a sheet | sheet, view, and the place on the paper where the view's own zero point lands (feet on paper from the paper's lower left corner); a second point for its title |
| Place on the paper | paper point = placed point + (model point seen along the view's right and up directions, minus the view's zero point) x scale |
| Text note | owner view or sheet, corner point, direction of the lines, box size; the words are stored as formatted text. The letter size is the box height divided by its rows (rows of 0.0182 ft in boxes of 1, 4 and 5 rows); the half points in the text are used only where smaller |
| Text alignment | bits 7-8 of the note's flags: 0 left, 1 centre, 2 right; bit 11 set means the text stands on its bottom edge (checked against the person's picture: the project name sits above the line under it) |
| Text box | a note with a box width breaks its lines at that width (seen in the person's picture of the cover's consultant boxes) |
| Loaded families | a partition holds the project's own elements first, then one run per loaded family; those elements name their family. A placed type belongs to the family with the nearest id below its own |
| Title block | a placed family marked as title block; its lines give the paper size (42 x 30 in on the sample's cover, as the original shows), its texts, labels and pictures are drawn on the sheet |
| Label | stores a sample text that names what it shows ("Client Name", "Project Name", "2000.01" for the project number ...); the shown text comes from the project's details |
| Project details | pairs of a number and a text: -1006321 issue date, -1006320 status, -1006319 client, -1006318 address, -1006317 name, -1006316 number, -1019008 organization name, -1019006 building name |
| Drawn line | owner view or family, a straight line or an arc, and its line style; the "invisible" style is never drawn |
| Picture | centre point, direction, a picture type with width and height in feet, scale factors, and the stored picture file (JPEG, PNG or TIFF) |
| Placed schedule | sheet, top-left point on the paper, the schedule it shows |
| Crop box | a zero point, three directions and six reaches (high, low for right, up, depth), each with an on/off switch |
| Linked project | name, position, directions and the path of the linked file |
| Fitting, equipment | a placed family that carries air or water keeps a stick model: points, and pieces between two points with the area and inner diameter of the opening |
| Sheet colours of ducts | supply air blue, return air magenta, exhaust air green (seen in the person's picture of the sample's cover sheet) |

What Atrium reads from them: levels, straight grids, straight walls (line, bottom,
height, type, levels), wall types with layer widths, stair types, the file's own
plans, 3D views and elevations (name, scale, level, direction), sheets with the views
placed on them and their text notes, straight ducts, pipes, cable trays and conduits
with what they carry, family types with their sizes. Checked on the original's sample
projects: 18 levels, 28 grids and 1,196 walls (architecture sample); 1,053 ducts and
the cover sheet's 3D view and notes landing where the original shows them (services
sample, compared with the person's picture). Also read since: title blocks with their
texts, labels and pictures; drawn lines; pictures; sheet lists placed on sheets; crop
boxes; the walls of linked files found in the same folder (drawn grey, estimated
look); the stick models of fittings and equipment (1,565 of 1,581 placed families of
the services sample read to their exact end), drawn as short runs that take the size
of the straight run they meet (estimated). Where a sheet has no title block its paper
size is estimated: the smallest usual size that holds everything placed on the file's
sheets. Estimated as well: 1.2 letter sizes per text row, the letter widths used for
breaking lines, pictures kept at 1,400 px at most.

Read since then (checked on the architecture sample: 188 floors, 78 ceilings, 20
roofs, 214 rooms, 148 doors, 154 windows; all 204 floor, 86 ceiling, 30 roof, 214 room
and 9,285 placed-family records read to their exact end, 3,194 of 3,275 family types):

| Rule | Value |
| --- | --- |
| Floor, ceiling, roof | level, and its outlines as rows of straight lines and arcs in 3D at their real height; a floor also gives its top and bottom |
| Room | level, a point inside it, and texts by number: -1006900 name, -1006901 number |
| Family | name and category number (seen with matching names: -2000023 doors, -2000014 windows, -2000080 furniture, -2001000 casework, -2001350 specialty equipment, -2000151 generic models, -2000100 columns, -2001120 lighting fixtures, -2001160 plumbing fixtures, -2001043 food service equipment, -2001360 planting, -2001260 site, -2001180 parking, -2000170 curtain panels, -2000171 mullions) |
| Family type | its family, name, the box around its shape (low and high corner), and for doors and windows the outline of the hole it cuts in its wall (a 36 x 84 in door cuts 40 x 88 in) |
| Placed family | type, level, host, and its place as a point with three directions; a mark text under number -1001203 |
| Text style | font name, text size and colour sit in a font record owned by the style (1 in for the cover's project name; its box is 1.62 sizes high) |

How Atrium uses them: floors, ceilings and roofs become slabs with the largest
outline; doors and windows go into the nearest wall of the project at their place,
with the size of the hole they cut; other placed families get the box around their
type's shape. On top of that, elements whose true shape could be read are drawn in it
(see "True shapes" below): roofs with their slopes, floors with their holes, doors and
windows with frames and glass, furniture and fixtures with their real outlines; the
slab or box stays for sections and for elements without a readable shape. Estimated: a
door or window is given to a wall within 0.75 ft of its face. A plan now also
shows what stands on another level but reaches into the slice from its level up to
7 ft 6 in above it (estimated: the usual top of a plan's view range), so buildings
with split ground levels show whole.

Not read: the values in schedule columns that Atrium does not keep (finishes, fire
ratings and the like), schedule filters, grouping and totals, schedules of areas,
planting, parking and other things Atrium does not list apart, faces ruled between
curves of the "control points and weights" kind (14 faces in the sample), flexible ducts, title block parts switched by the sheet's type (all are
shown), text colours (the cover's blue titles: not found in the text styles looked
at), the "not for construction" stamp, what curtain panels are made of, the step counts and rules of stairs and railings (they come in as shapes only),
curved walls and grids, materials, parameters. Writing these files is not built.

Drop-down lists on ribbon buttons: the Component list ("Place a Component", "Model
In-Place") and which Architecture buttons carry an arrow were read from the person's
picture of the original; the entries of the other lists are grouped from the
original's command names (estimated).

### True shapes (turn 15)

Worked out from the bytes of the original's Architectural sample; checked by the tests
`sample_door_type_gives_its_true_shape` and `original_files_open_as_projects`.

- Beside an element's own record the file keeps a second record (class `GElement`) under
  the same number that holds its shape. For a placed family the shape is kept once, under
  the number of its type, in the type's own directions; floors, ceilings and roofs keep
  theirs under their own number, already where they stand in the model.
- The shape is a tree: groups, filters with conditions, and solids. A solid lists its faces
  and its edges. Solids under a "cut" condition, a "selected" condition or a direction
  condition other than comparison 8 are the stand-ins for plans and cut views and are left
  out; comparison 8 with the direction straight up is used for "not in plan" (the door's
  panel and frame carry it), so those are kept. (The meaning of comparison 8 is read from
  how the sample door uses it: estimated.)
- An edge gives its points (first, in-between, last) as positions on the two faces it
  joins: four numbers per point, two for each face. A face lies on a surface:
  - flat: point = origin + u x + v y;
  - round (cylinder): point = centre + radius (cos u x + sin u y) + v z.
  Check: in the sample door type all 288 edges that join two such faces give the same
  points (within 0.001 ft) on both. (The other kinds of surface were worked out in
  turn 17: see "Curved faces" below.)
- The edges around a face are joined end to end into outlines; the largest is the outside,
  the others are holes. All 126 flat and round faces of the sample door close this way.
- Which side of a face looks outwards (corrected in turn 16): a surface carries a switch
  and a face carries a mark of its own (value 2 in its switches) that turns it round once
  more. The outward side is x cross y (for a cylinder: away from the axis) when exactly
  the surface's switch is on and the face's mark is off, or the other way round; else it
  is the opposite side. Check: seen from the side this rule calls the outside, the
  outside outline of every one of the 126 faces of the sample door runs anticlockwise when
  it is followed the way the file links it, and of 31,314 faces of the sample's stairs,
  railings, wall trims, panels and mullions all but 5. (Turn 15 used the surface's switch
  alone, which is wrong for faces made by a cut.)
- A solid names a line style; the line style record names the part of the category. Parts
  -2000031 (in doors) and -2000016 (in windows) are see-through: in the sample door the
  one solid of part -2000031 is a quarter-inch sheet set inside the panel, and all five
  solids of part -2000016 in three window types are thin sheets.
- Placing a family: the nine turning numbers of a placed family hold the directions of
  its x, y and z side by side (first parts of each, then second, then third). Check: read
  this way the x direction of all 302 doors and windows of the sample runs along the wall
  they sit in; read the other way round 43 of them (those in walls that are not square to
  the model) do not. (Turns 13-14 read them the other way round; fixed.)
- A family placed inside another one (window trim) is already placed in the model's own
  directions, not measured from the family it belongs to.

### Curved faces (turn 17)

Worked out from the bytes of the original's Architectural sample (records 470033,
782193, 1270820, 1208963, 2899418). The check for every rule below is the same one: an
edge gives its points on both faces it joins, and both faces must put them at the same
place in space (within 0.001 ft). With these rules all 179,763 edges that join two read
faces in the sample's stairs, railings, wall trims, panels, mullions and family types
agree, and 14 faces of about 76,000 stay unread.

- Turned surface (a curve turned about an axis): the surface has a centre and three
  directions x, y, z; its curve is given in those directions, not in the model's. With
  p the curve's point at v: point = centre + (p.x cos u - p.y sin u) x +
  (p.x sin u + p.y cos u) y + p.z z.
- Cone: point = centre + v (sin a (cos u x + sin u y) + cos a z), a the half angle at
  the tip.
- Ruled surface (straight lines between two curves): point = (1 - v) first(u) +
  v second(u), where each curve runs from its own start at u = 0 to its own end at u = 1.
- Free-form surface: a grid of points, written row by row (all u places of the first v
  place, then of the second, and so on), with the lists of the u places and the v
  places. Each point carries the way the surface runs along u and along v there and how
  the two change together. Between four neighbouring points the surface is the smooth
  blend of those (weights 2s^3 - 3s^2 + 1 and -2s^3 + 3s^2 for the two points, s^3 -
  2s^2 + s and s^3 - s^2 for their slopes, slopes times the distance between the places;
  the same along v, and the two multiplied).
- Curves: a line (zero point + t direction); an arc (centre + radius (cos t x +
  sin t y)); an ellipse (the same with a length of its own on x and on y); a spiral
  (an arc that also moves along z by a stored amount per unit of angle); a free-form
  curve (points, each with its place along the curve and the way the curve is heading
  there, blended with the same weights as above). Each curve gives the places where it
  starts and ends.
- Where a turned curve touches its axis (the top of a dome) or at the tip of a cone the
  outline of a face has no edge: two neighbouring edges end at different places on the
  surface that are the same point in space. Outlines are followed across such points.
  With this every one of the faces read in the sample closes (before: 314 did not).
- For drawing, a curved face is cut into flat cells: one for every 22.5 degrees of a turn
  (estimated; at most 24 along u and 8 along a turned curve), two for every stretch
  between two points of a free-form curve or surface (estimated; at most 12 each way).
  The cuts between cells are not drawn as lines.
- A solid whose faces are all read and that comes out inside out is a mirror copy and is
  turned round (as in turn 16); in the sample door all ten solids are closed now and two
  of them (the far side's handle) are such copies.

### Schedules (turn 17)

Worked out from the bytes of the original's Architectural sample (120 schedule records,
all read to their exact end; for example record 510933, "Door Schedule"); checked by the
test `original_files_open_as_projects`.

- A schedule's record holds its set-up: the category it lists, its columns in order
  (each with its heading, the number of the value it shows and a "hidden" switch), the
  columns it is sorted by (named by each column's own number), its filters, and a table
  of cells.
- The table keeps the words of the title and heading cells and of group and total rows
  ("L5: 8", "Grand total: 54"), but not the values of ordinary rows: those cells only
  name the value and are empty. The original fills them from the elements each time, so
  Atrium does the same from what it keeps.
- Which value a column shows was read off the sample's columns that still carry the
  original's own headings: -1152353 Count, -1002050 Type, -1002051 Family, -1002052 and
  -1139998 Family and Type, -1002062 / -1006916 / -1133500 Level, -1001203 Mark,
  -1010106 Comments, -1001301 and -1001000 Width, -1001300 Height, -1004005 Length,
  -1006900 Name and -1006901 Number (rooms), -1006902 Area, -1006917 Perimeter,
  -1007400 Sheet Name, -1007401 Sheet Number, -1005112 View Name, -1008000 Name (levels,
  grids), -1007102 Elevation. Columns of other values come in with their heading and
  stay blank.
- Categories that come in: doors -2000023, windows -2000014, rooms -2000160, walls
  -2000011, floors -2000032, roofs -2000035, ceilings -2000038, lighting -2001120,
  plumbing -2001160, mechanical equipment, air terminals, electrical equipment and
  fixtures, sprinklers, sheets -2003100, levels -2000240, grids -2000220, views
  -2000279. Revision lists inside title blocks (-2006070, 72 of the 120) are skipped.
  On the sample 22 schedules come in and the rest (areas, planting, parking, spaces,
  panels and the like) are left out and counted in the summary.
- Estimated: rows are one per element (the original can fold equal rows together),
  sorted upwards by the named columns with numbers inside words read as numbers;
  filters, grouping, totals and the widths of columns are not applied.

### Stairs, railings, wall trims, curtain panels and mullions (turn 16)

Worked out from the bytes of the original's Architectural sample; checked by the tests
`sample_door_type_gives_its_true_shape` and `original_files_open_as_projects`.

- Following an outline: a face names its first outline; an outline names its first edge;
  an edge names, for each of its two faces, the next and the previous edge around that
  face; the chain ends when it names the outline again. The side of an edge a face lies on
  does not tell which way the edge runs along the outline (tried on the sample door: true
  for 16 of 134 outlines only), so each edge is laid to start where the one before ended.
- A face that names no outline, and an edge that names no next and no previous edge, are
  no longer part of the solid: the file keeps what a later step (a cut) took away. In the
  sample's stairs, railings and trims 9,360 such faces are skipped.
- Groups whose switches hold 0x0A000000 keep helper faces that are never drawn (the sides
  a stair landing or a wall trim is measured from): all 5,680 solids under such groups in
  the sample are single open faces. They are left out.
- A shape can show another record's shape inside itself, moved and turned (a stair run
  its treads, a railing its rails and balusters, a landing its slab): the record names the
  other record's number and gives nine turning numbers and a zero point. Followed up to
  three steps deep.
- A solid made as the mirror image of another is kept inside out as a whole (in the sample
  door: the handle on the far side of the panel; 12 of 1,555 closed solids of the sample's
  stairs, railings, trims, panels and mullions). A closed solid whose faces enclose a
  volume below zero is turned round.
- What comes in this way from the sample: 230 stair parts (43 runs, 17 landings, 170
  supports), 347 railings and rails, about 350 wall trims, and about 2,000 curtain panels
  and mullions. Panels and mullions are placed families whose types are of two classes of
  their own and keep no box; their categories are numbers -2000170 and -2000171.
- A placed thing can keep a shape under its own number as well (127 of 7,708 in the
  sample, those changed where they stand); it then stands in the model's own directions
  and goes before the type's shape. Such a record is at least 4,446 bytes long in the
  sample; the others, which only name the type's shape, at most 2,604.

Choices of this rebuild (estimated): all curtain panels are drawn as glass (what they are
made of is not read); a curtain wall whose panels came in as things of their own draws no
panels and mullions itself; a stair or railing brought in this way is a line down the
middle of its shape with the shape's width and height, and has no step count or rules;
a placed thing's own record is looked at for faces only from 1,200 bytes on; the kept
picture of a very large view holds at most 2,000,000 corner points (a view needing more
leaves out its smallest pieces, from 2 pixels upward) because twice as much ran out of
memory on a computer with 4 GB; linked files are read two at a time, and for a file over
96 MB the second look for shapes is finished before the linked files are read (the
sample building needed 2.6 GB while opening before, about 2 GB after); the libraries are
built for speed in the everyday build.

Choices of this rebuild (estimated): round faces are drawn as flat strips of at most 22.5
degrees; a shape keeps at most 160 faces, the largest first, and beyond the first 24 only
faces of 0.02 sq ft and more (handles and bevels are dropped) so that large models stay
quick to draw; in plan a shaped family shows its upward faces, lower ones first; the
drawing of a view is kept between frames and pieces under about one pixel are skipped;
views with more than 40,000 pieces are painted as one mesh without smoothing.

## Where this rebuild differs

- Projects are saved in this program's own file format. The original's projects,
  templates and families can be opened in part (see above) but not saved.
- Types are named and sized in millimetres even in a feet-and-inches project.
- Shafts, rooms and tags are drawn but shafts do not cut floors in 3D.
- Roofs are hip roofs over convex outlines; other outlines get a flat roof.
- Stairs are single straight runs.
