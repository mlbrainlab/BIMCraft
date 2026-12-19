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
| Which step is used | the largest step that takes up less than 2 mm on the screen at the current zoom (along the arc for angles); the smallest when none is that small | found: the original's Snaps window states the rule ("The largest value that represents less than 2mm on screen is used") |
| Object snap reach | 9 pixels | estimated |
| Object snaps on by default | endpoints, midpoints, intersections, nearest | estimated |

## Views and scales

| Rule | Value | Source |
| --- | --- | --- |
| Default drawing scale, metric | 1 : 100 | found: default view scale, function 0x1811259f0, constant 0x181c0d490 (0.01) |
| Default drawing scale, imperial | 1 : 96 (1/8" = 1'-0") | found: same function, constant 0x181bea790 (0.0104166) |
| Detail level from scale, metric | 1:50 and smaller is Coarse, 1:25 to 1:10 Medium, finer Fine | found: default scale bounds, function 0x1811b57a0, table 0x181edf768 = {50, 10}; the side a bound belongs to from the original's window "View scale-to-detail level correspondence" (1:50 Coarse, 1:10 Medium) |
| Detail level from scale, imperial | bounds 1:48 and 1:12, a bound on the coarser side | found: same function, table 0x181edf770 = {48, 12}; the side taken from the metric table, not looked at in an imperial project |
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
| Dark theme: panels, headers, menus | #3B4453, #2E3440, #454F61 | found: the original's dark theme file |
| Dark theme: lines and fields | #4E5A6E | found: the original's dark theme file |
| Dark theme: selected item | #416A86 and #397899 | found: the original's dark theme file |
| Dark theme: focus | #38ABDF | found: the original's dark theme file |
| Dark theme: text | #F5F5F5, lighter notes #D9D9D9 | found: the original's dark theme file |
| Menu rows: letters, space around them, least width | 14.5 px; 14 by 7 px; 210 px | estimated: own choice |
| Rows of the lists under the ribbon | 36 px high | estimated: own choice |
| Theme to start with | the one the computer uses (light or dark); it can be fixed in Options | estimated: own choice |
| Ribbon tabs and their order | Architecture, Structure, Concrete, Steel, Systems, Insert, Annotate, Analyze, Massing & Site, Collaborate, View, Manage, Add-Ins, Modify | found: read from the original's open window |
| Architecture tab panels | Select, Build, Circulation, Model, Room & Area, Opening, Datum, Work Plane (every tab starts with Select) | found: read from the original's open window |
| Quick bar | small pictures only: open, save, undo, redo, measure, aligned dimension, tag by category, text, default 3D view, section, thin lines, close inactive views | found: read from the original's open window (its sync, print and switch-windows buttons are not built) |
| Modify tab while working | the ribbon jumps to a green tab named "Modify \| what is selected or being placed" and goes back afterwards | found: a picture of the original's window supplied by the person; the greens are judged from that picture |
| Ribbon wider than the window | keeps its height; the mouse wheel over it, or the thin bar on its lower edge, slides the buttons left and right | estimated: own choice, the wheel asked for by the person |
| Assistant window | a window of its own, 480 by 640 at first and at least 430 by 380, first shown at the right of BIMCraft's window; in front of other windows unless switched off | estimated: own choice, asked for by the person |
| Scale text in a feet-and-inches project | inches to the foot, such as 1/8" = 1'-0" | found: read from the original's open window |
| A plan view opens with | detail level Coarse, visual style Hidden Line | found: read from the original's open window |
| What sits on the Concrete and Steel tabs | reinforcement and steel connection commands | estimated: only the Architecture tab's contents could be read |
| Two-letter keyboard shortcuts | WA, DR, WN, LL, GR, MV, CO, RO, MM, TR, DI, ... | estimated: the shortcut file was not found |
| Rendering exposure default | -9 (not used: BIMCraft's own rendering sets its brightness itself) | found: the original's render settings file |

## Commands

The original's own list of commands has 590 entries (read from its programming
interface library). The ones built here are on the ribbon, as buttons and in the
lists beside them. What needs an online service of the original's maker, or a file format
that is not published, is listed under "Not built" on its tab.

## Numbers of the added tools

These are BIMCraft's own choices (estimated), not read from the original, except those the
section "Values measured in the running original" names. The first table holds what the
settings windows start with; a project can change every one of them.

| Settings window | Starts with |
| --- | --- |
| Line Weights | 1: 0.10; 2: 0.18; 3: 0.25; 4: 0.35; 5: 0.50; 6: 0.70; 7: 1.00; 8: 1.40; 9: 2.00; 10: 2.80; 11: 4.00; 12: 5.00; 13: 6.00; 14: 7.00; 15: 8.00; 16: 10.00 |
| Line Styles | Thin Lines: 1, 0,0,0, Solid; Medium Lines: 3, 0,0,0, Solid; Wide Lines: 6, 0,0,0, Solid; Hidden: 2, 0,0,0, Dash; Centre: 1, 0,0,0, Centre; Demolished: 2, 180,40,40, Dash; Overhead: 1, 0,0,0, Overhead |
| Line Patterns | Solid: ; Dash: 4 2; Centre: 12 3 2 3; Overhead: 6 3; Dot: 0.5 1.5; Dash dot dot: 8 2 1 2 1 2 |
| Fill Patterns | Diagonal up: 2, 45, No, 0,0,0; Diagonal down: 2, 135, No, 0,0,0; Crosshatch: 2.5, 45, Yes, 0,0,0; Vertical: 2, 90, No, 0,0,0; Earth: 1.2, 30, Yes, 110,80,50; Grid: 5, 0, Yes, 120,120,120 |
| Material Assets | Concrete: 170,170,168, 2400, 1.75, 180, 300; Reinforced concrete: 165,165,163, 2500, 2.0, 320, 370; Brick: 178,92,70, 1800, 0.72, 420, 390; Brick and block: 185,110,85, 1600, 0.6, 380, 300; Concrete block: 175,175,172, 1400, 0.5, 220, 190; Gypsum board on studs: 238,236,230, 300, 0.12, 260, 110; Timber: 186,140,92, 500, 0.13, 650, 130; Steel: 140,148,158, 7850, 50, 14000, 12200; Glass: 150,200,230, 2500, 1.0, 3200, 3600; Galvanised steel: 150,156,164, 7850, 50, 16000, 20000; Copper: 184,115,60, 8960, 390, 75000, 36000; Plaster: 240,238,232, 1200, 0.5, 300, 140; Insulation: 245,225,120, 30, 0.035, 150, 60 |
| Halftone / Underlay | Halftone brightness (%): 50 |
| Callout Tags | Head radius (mm): 6; Corner radius (mm): 3 |
| Elevation Tags | Body radius (mm): 6.35 |
| Section Tags | Head radius (mm): 4 |
| Temporary Dimensions | Show for the selected element (Yes/No): Yes; Measure walls from (Faces/Centres): Centres; Text size (points): 12 |
| Detail Level Table | for scales larger than 1 : n — Fine: 10; Medium: 50; Coarse: 100000 |
| Keynotes by Type | Brick: 04.1; Concrete: 03.1; Steel: 05.1; Timber: 06.1 |
| Dimension Types | Diagonal 2.5 mm: 2.5, Diagonal; Arrow 2.5 mm: 2.5, Arrow; Dot 2.5 mm: 2.5, Dot |
| Loaded Tags and Symbols | Doors: 2.5; Windows: 2.5; Rooms: 2.5; Walls: 2.5; Everything else: 2.5 |
| Title Block | Margin (mm): 10; Title strip width (mm): 110 |
| Site Settings | Contour interval (mm): 1000 |
| Load Cases | Dead: Permanent, 1; Live: Variable, 0; Snow: Variable, 0; Wind: Variable, 0; Earthquake: Accidental, 0 |
| Load Combinations | Strength 1: 1.35, 1.5, 0.75, 0, 0; Strength 2: 1.35, 1.05, 0.75, 1.5, 0; Service: 1, 1, 0.5, 0, 0 |
| Structural Settings | Steel strength (N/mm²): 235; Steel stiffness (N/mm²): 210000; Largest deflection, span /: 300; Join members closer than (mm): 300 |
| Reinforcement Settings | Bar strength (N/mm²): 500; Lap length, times the diameter: 50; Stock length (mm): 12000; Bar weight (kg/m³): 7850 |
| Rebar Cover | Rebar Cover 1: 25; Foundations: 75 |
| Connection Settings | Bolt size (mm): 20; Plate thickness (mm): 12 |
| Mechanical Settings | Air density (kg/m³): 1.2; Duct roughness (mm): 0.09; Duct friction (Pa/m): 0.8; Pipe roughness (mm): 0.0015; Water velocity, at most (m/s): 1.5; Duct velocity, at most (m/s): 6 |
| Electrical Settings | Voltage (V): 230; Breaker (A): 16; Circuit load, at most (%): 80; Ways in a panel: 24 |
| Load Classifications | Lighting: Lighting Fixtures, 60; Receptacles: Electrical Fixtures, 180; Motors: Mechanical Equipment, 1500; Heating: Plumbing Fixtures, 0 |
| Demand Factors | Lighting: 100; Receptacles: 50; Motors: 80; Heating: 100 |
| Energy Settings | Winter outside (°C): -10; Summer outside (°C): 32; Inside, heating (°C): 21; Inside, cooling (°C): 24; Outside air (changes an hour): 0.5; Wall U-value (W/m²K): 0.35; Roof U-value (W/m²K): 0.25; Floor U-value (W/m²K): 0.3; Window U-value (W/m²K): 1.6; Window solar share: 0.5; Heating degree days: 3100; Cooling degree days: 400; Energy price per kWh: 0.25; Carbon of energy (kg/kWh): 0.3 |
| Building and Space Types | Office: 10, 9, 12; Meeting: 40, 10, 8; Classroom: 35, 10, 6; Dwelling: 4, 5, 5; Shop: 20, 14, 6; Corridor: 0, 5, 0; Storage: 1, 5, 0 |
| Area and Volume Computations | Room height (Level above/Own height): Level above; Round areas to (m² or SF): 0.01 |
| Analysis Display Styles | Coloured surface, fine: 300; Coloured surface, coarse: 1000 |
| Property Line Data | 30: 90; 20: 0; 30: 270; 20: 180 |

| Rule | Value | Source |
| --- | --- | --- |
| heat a person gives off | 130 W | estimated |
| heat a cubic metre of air carries | 0.33 Wh per degree | estimated |
| strongest sun on glass: sunny side, side, away | 400; 550; 120 W/m² | estimated |
| points kept of a point cloud | 60000  | estimated |
| points kept of ground from a file | 2000  | estimated |
| lines kept of a drawing | 25000  | estimated |
| distance from which a linked file is moved to the middle | 20000 ft | estimated |
| numbers each person may give in a shared project | 1000000000  | estimated |
| earlier states of a central project kept | 40  | estimated |
| safety copies kept beside a project | 10  | estimated |
| a lock left behind counts as gone after | 120 s | estimated |
| most steps of a script | 300000  | estimated |
| most things one script makes | 20000  | estimated |
| longest time for a study | 20 s | estimated |
| depth of a row when numbering in reading order | 2000 mm | estimated |
| room finishes to start with: walls, floor, ceiling, height | 15; 20; 12; 2600 mm | estimated |
| dark canvas | #212830  | estimated |
| Felt temperature | the Australian weather service's published formula | published |
| Friction in ducts and pipes | Darcy-Weisbach with Swamee-Jain's friction factor | published |

## The original's project, template and family files

Worked out from the bytes of the original's own sample projects, templates and
families (no code of the original is used). Every row is "found" in that sense.

| Rule | Value |
| --- | --- |
| Container | a compound file (a small file system in a file) of named streams |
| Packed data | most streams hold gzip blocks; each block is followed by its check sum and size, and the reader verifies both |
| Long streams | stored in pages: 64,896 bytes of content, then 353 bytes of check bits that can repair damage. All blocks pass their check sums only when read this way |
| Check bits of a page | many Hamming codes side by side: bit i (lowest first) belongs to lane i mod L, row i div L. Each lane is divided by a polynomial; what is left follows after the last row, highest power first |
| Polynomials | 4 bits 0x13, 5 bits 0x25, 6 bits 0x43, 7 bits 0x83, 9 bits 0x211, 11 bits 0x805 |
| Which one a page uses | by its bytes of content: 4 bits to 105, 5 bits to 245 at least, 6 bits from 341 to 548, 7 bits to 1274, 9 bits to 4747 at least, 11 bits from 5447. Lengths between were never seen and are not written |
| Lanes of a page | an odd number, 65 at least; more only when the rows would pass the most the code allows (a full page: 255) |
| End of the last row | its last 4 (4 to 6 check bits), 5 (7), 7 (9) or 9 (11) bits tell how many whole bytes before them are empty |
| Check value of an element record | Adler-32 of its data (20,001 of 20,001 records agree) |
| Frame of a packed block | 63 0f, kind (4 whole records; 6, 7, 5 the first, middle and last piece of one large element), number of records, packed size + 8, size of the data less 20 (elements) or 16 (headers) per record, part number; after the block 5c 0f and the packed size again |
| Pieces of a large element | 131,072 bytes each |
| End of the model's own elements | an empty frame, then a 64-byte mark by which the original vouches for data it wrote. BIMCraft never copies or imitates it: changed data carries an empty mark, as one of the original's own sample files does |
| Walls without faces of their own | curtain walls (bottom: value -1001108 above the level; height: value -1001101) and pieces that close the hole of a removed door or window (the box they fill is kept with them) |
| Words of a text note | formatted text (RTF), one byte a letter, in the note's RtfData object: first the number of bytes with the closing zero, then the bytes. Line breaks are \par; letters outside the Western code page \uN? |
| Place of a text note | m_orig, the corner it hangs from, in the units of its drawing; leader lines keep points of their own (such notes are not moved) |
| Scale of a view | m_scale: size drawn over real size (1/96 for 1 : 96) |
| Detail level of a view | value -1011002: 1 coarse, 2 medium, 3 fine |
| Display style of a view | m_surfaces of its display settings: 1 wireframe, 2 hidden line, 3 to 6 and 8 shaded or realistic kinds, 7 consistent colours. Shaded is written as 4, the kind the samples use most |
| Place of a placed thing | kept twice, with the thing and with how it is drawn: zero point m_or and nine numbers m_3x3 (first of the x, y and z directions side by side, then second, then third); with the thing also m_instOrigin and m_RefDir, with the drawing also two boxes |
| Which things can be moved in a copy | those without a host, group, parent family, nested families, connectors or cuts, not owned by another element, with both places alike. The box around a turned thing is the box around its turned old box (own choice) |
| Steps of a stair | StairsElement: number of risers, riser height, tread depth, height, levels and type; a run: width and its first and last riser. In 26 of 26 sample stairs the runs hold as many risers as the stair counts |
| Rules of a stair type | riser at most, tread at least, run width at least; comfort rule: 2 risers + 1 tread between 1.9167 and 2.125 ft in the sample |
| Type of a railing | name, height of the top rail, names and heights of the rails below it |
| Class list | one stream names every kind of object with the name and type of each field; classes are numbered in order of first appearance, starting at 12 |
| Element table | two bytes, a count, then one 40-byte row per element in the order of the elements' numbers: a number that equals the element's own unless it came into the model as a copy (8 bytes), three save counts (made, seen, changed), the element's number (20 bytes into the row), one more number or -1, four empty bytes. After the rows 24 bytes; the last number handed out stands 12 bytes into them. (The original's own log names the number 20 bytes into a row when that element's records are missing) |
| Records of a placed thing | three in its partition: a header (number, length, data, length; no check value), the thing itself, and how it is drawn. Headers stand before all other records. A header names its element's number once, the thing's record once (m_id), the drawn record twice (m_tag, m_elementId) |
| Box around an element in its header | the same six numbers as m_bBox of the drawn record; a moved or copied thing gets the new box in both |
| Lists by category | in the stream Global/Latest: a category's (negative) number, a count, and elements' numbers in rising order. Not every element stands in one; a copy is put into the list of the one it was made from |
| Shared streams | eight bytes, then one packed block to the end of the stream; stored in pages like the partitions |
| Which things can be taken away or copied in a copy | those that can be moved, with all three records and their table row found. One is taken away only when its number stands nowhere else in the model's own elements and shared streams (a tag, a dimension or a view that hides it keeps it in place). A copy gets the next number after the last one handed out, and the row of the one it was made from with its own number in both places (own choice) |
| Copies tried in the original | copies of a sample with a thing moved, one taken away, two copied and a level renamed opened in release 2027.4 without a notice about the file; its check on loading reported nothing missing |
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

What BIMCraft reads from them: levels, straight grids, straight walls (line, bottom,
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

How BIMCraft uses them: floors, ceilings and roofs become slabs with the largest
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

Not read: numbers and yes/no values typed in for elements, the typed-in words of walls,
floors and roofs,
schedules of revisions, typed-in lists and seating, faces ruled between
curves of the "control points and weights" kind (14 faces in the sample), title block parts switched by the sheet's type (all are
shown), text colours (the cover's blue titles: not found in the text styles looked
at), the "not for construction" stamp, patterns and pictures of materials, the rules for placing balusters on railings,
curved grids. Writing these files is not built.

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
  BIMCraft does the same from what it keeps.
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
  (Turn 24 added areas, spaces, groups, planting, parking, curtain panels, entourage and
  lists of every category; what is still left out is counted in the summary.)
- Estimated (turn 17, replaced in turn 18 by the rules below): rows one per element,
  sorted upwards.

Turn 18, read off the tables the original last showed (kept in the same records; the
words of number cells such as counts, areas and sizes are kept there, the words of text
cells are not):

- "Every element has a row" is a switch of the schedule. When it is off, elements that
  agree in all the sorted columns share a row: the count and the columns marked for
  totals add up, the other cells show their common words. Check: "WV_Wall Schedule"
  (sorted by family, then type) shows one row per wall type with its count; BIMCraft's
  rows agree with the stored ones (Block 37: 4, Block 39: 10, Core - Concrete 12": 28
  ...). Where they differ BIMCraft writes "<varies>" (the original's own word for it, seen
  in a stored cell).
- Each sorted column carries switches for its groups, added up: 2 a heading row with the
  group's value, 4 a total row after the group, 16 an empty row between two groups, 32
  and 64 the group's name and its count in the total row ("L5: 8"). Read off: 2 alone
  gives headings only ("Parking Schedule"), 6 headings and total rows without words
  ("Solar Panel Schedule"), 22 the same with empty rows between, 16 alone empty rows
  only, 118 all of them. Which of 32 and 64 is the name and which the count is estimated
  (only seen together). The empty row comes after a group's total row and before the
  next group's heading, and not after the last group.
- A grand total row ends the schedule when its switch is on: its title ("Grand total"),
  a colon and the count when those two switches are on, and sums under the columns
  marked for totals ("Grand total: 14 ... 76616.96 SF").
- A column is marked for totals by a display number other than 0 (estimated: only 0 and
  non-0 are told apart).
- Hidden columns still sort and group (the wall schedule's family column is hidden and
  gives the heading rows "Basic Wall", "Curtain Wall").
- Filters name a column, a way of comparing and a value. Ways seen: 2 equal (checked:
  "Room Schedule" filters the level column to one level and all its stored rows show
  that level), 3 not equal, 8 contains, 9 does not contain, 10 begins with, 13 does not
  end with (3 to 13 are estimated from their order). BIMCraft applies a filter only where
  it has the column's words as the file had them (mark, type, family, level, name,
  number); the others are counted in the summary.
- Estimated: where a sorted column is a value BIMCraft does not keep, the type stands in
  for it when rows are shared; such a column gives no heading or total rows; sorting
  downwards for a sort order other than 0; capitals do not count in filters.
- Not applied: column widths, grouped headings above columns, conditional colours.

### Phases, design options, areas and spaces (turn 18)

- The project's phases of work are records with a name; one record lists them in order
  (the sample: Legends, Existing, New Construction, Retail Space 108). Every element
  names the phase it was made in and the phase it was taken down in; a room names the one
  phase it belongs to. A schedule names the phase it shows among its own settings
  (setting -1012102).
- BIMCraft keeps the list of phases, each placed thing's and room's phase and each
  schedule's phase. A schedule lists what was made in its phase or earlier; rooms only
  of its own phase. (Until turn 22 things taken down were left out altogether and phase
  filters were not read: see "Phase filters and things taken down" below.)
  Turn 20: walls, floors, roofs, stairs and railings carry their phase too, and plans,
  sections and 3D views carry the phase the file gives them (245 views of the sample show
  New Construction, 27 the shop fit-out, 2 Existing), so a drawing leaves out what was
  made in a later phase. The properties panel shows "Phase Created" for an element and
  "Phase" for a drawing where the project has phases ("None" and "Show All" are
  BIMCraft's own words for no phase).
- Each set of design options names its main option. Things inside any other option are
  alternatives: the original leaves them out of views and schedules unless asked, and
  BIMCraft leaves them out when the file comes in.
- Rooms, areas of area plans and heating and cooling spaces are the same kind of record.
  An area names its area scheme, a space its scheme of zones, a room neither. BIMCraft
  brings in the rooms only.
- Check against the original's own tables in the Architectural sample: "Room Schedule"
  (level L5) has 8 rooms there and in BIMCraft (30 before); the per-level counts of "Room
  Finish Schedule" (Parking 6, L1 - Block 35 5, L1 - Block 37 5, L1 - Block 43 2, L2 7,
  L3 8, L4 10, L5 8) are the same in BIMCraft. "WV_Door Schedule" ends in "Grand total:
  141" there and in BIMCraft. "Door Schedule" stores 136 rows: three of headings, one left
  empty, 132 doors; BIMCraft has the same 132 (its filter takes away the nine openings whose
  marks end in "OPN").

### Marks, typed-in words and room outlines (turn 19)

- A door's mark ("S15", "506OPN") is kept with the door's own details (a small object
  the placed door points at), not among its typed-in values. BIMCraft shows exactly that
  mark; a door or window without one has none (before, BIMCraft numbered them itself).
- Every element and every type carries a list of typed-in words, each under the number of
  its kind of value (frame material, finishes, fire rating, type mark; the project's own
  values have numbers above zero). BIMCraft keeps these lists for placed things (with their
  type's words added) and for rooms, and a schedule column that names such a number shows
  the words; filters on such columns are applied. Checked by eye on the sample: the door
  schedule's material and finish columns and the room finish schedule's floor, base, wall
  and ceiling finishes fill in. Numbers and yes/no values kept the same way are not read
  yet, nor the words of walls, floors and roofs.
- A room's own shape is kept in the file as a solid under the room's number. The outline
  of its bottom is the room's boundary, rings inside it are islands (columns): the area is
  the outline's less the islands', the perimeter the sum of all rings. BIMCraft uses this
  outline for as long as the room's point lies inside it, and the walls around the room
  otherwise. Check: the eight rooms of the sample's "Room Schedule" come to 204, 304, 593,
  804, 812, 915, 1105 and 2234 SF, the areas in the original's own table.

### The project's units (turn 21)

- One record holds the project's units: for each kind of measure (area, length, volume,
  angle ...) the unit it is written in and the step it is rounded to. The Architectural
  sample: areas in square feet to a step of 1, lengths in feet and fractional inches to
  1/32 inch, volumes in cubic feet to 0.01, angles in degrees to 0.01.
- BIMCraft takes feet-and-inches or metric from the unit of lengths (before: guessed from
  drawing scales and wall widths, which stays the fallback), and writes areas to the
  file's step when the file's unit of area is the one BIMCraft shows (square feet or square
  metres). Check: the sample's room schedule now reads "2234 SF", as in the original's
  own table. A project of BIMCraft's own keeps two decimals (estimated).
- Not applied yet: the steps of lengths, volumes and angles, other units of area (acres,
  hectares), digit grouping and the unit signs the file chooses.

### Titles above schedule columns, and typed-in words in the properties panel (turn 21)

- A schedule's heading can have titles above groups of columns ("Door" over mark and
  size, "Size" over width, height and thickness, "Frame" over the frame's columns). They
  are kept only in the heading rows the original last showed (the rows before the first
  empty row of the stored table, which count the shown columns only). BIMCraft keeps those
  rows less each column's own heading and shows them above the headings. Which columns a
  title spans is not read: the title stands over the first of them. Check: the sample's
  "Door Schedule" has "Door" over the first column, "Frame" over the eighth and "Size"
  over the second.
- The properties panel lists the typed-in words of the chosen element under "From the
  File" (BIMCraft's own title, estimated), each under the name a schedule of the file gives
  that value; words no schedule names are not shown.

### Phase filters and things taken down (turn 22)

- This replaces the turn 18 simplification above: things taken down are no longer left
  out. Every wall, floor, roof, placed thing, stair and railing comes in with the phase it
  was made in and the phase it was taken down in (the sample: 105 such things, 99 taken
  down in New Construction).
- How a thing stands in a view's phase: new (made in it), existing (made earlier),
  demolished (made earlier, taken down in it), temporary (made and taken down in it);
  made later or taken down earlier it is not there at all.
- A phase filter is a record with a name and, right after the name and one yes/no byte, a
  count of seven and seven whole numbers: how things show that are none, past, existing,
  demolished, new, temporary and future (0 not shown, 1 as they are, 2 drawn
  differently). Read in the sample: Show Previous Phase (existing 2), Show Previous + New
  (new 1, existing 2), Show Previous + Demo (existing 2, demolished 2), Show Demo + New
  (new 1, demolished 2, temporary 2), Show All (new 1, the other three 2), Show Complete
  (new 1, existing 1), Show New (new 1). The numbers agree with the names.
- A view names its phase filter among its own settings (setting -1012103), a schedule the
  same way. BIMCraft keeps the filters, gives each view and schedule the one the file names,
  and shows or hides things by it; without a filter everything of the phase shows as it
  is; a view without a phase shows what was not taken down.
- Drawn differently (estimated looks, the original's own are settings not read): existing
  things thin and grey (127) with paler fills, demolished things thin and dashed without
  fill, temporary things thin, dashed and blue.
- The properties panel shows "Phase Demolished" under "Phase Created" for an element and
  "Phase Filter" under "Phase" for a drawing. (Fix: a changed "Phase Created" was shown
  but not kept; it is kept now.)
- Check: the sample's "Existing North" elevation uses Show Previous + Demo and shows 99
  demolished things, all dashed; "North" uses Show Complete and shows none of them. The
  counts checked in turn 18 (doors, rooms, walls of the schedules) are unchanged.

### Lists of views, and columns that were empty (turn 22)

- A kind of view is a record with a name and the number of its family: 102 3D View, 103
  Walkthrough, 104 Rendering, 105 Schedule, 107 Sheet, 108 Drafting View, 109 Floor Plan,
  111 Ceiling Plan, 112 Section, 113 Detail View, 114 Elevation, 117 Legend, 120
  Structural Plan; kinds of area plan are a record type of their own (Area Plan). The
  family names are the group headings the original last showed in the sample's list of
  views ("3D View: 3D Coordination", "Area Plan: Gross Building", "Elevation: Interior
  Elevation" ...); Legend, Schedule, Sheet and Structural Plan do not appear there and are
  named after their only kind (estimated).
- A plan, section or 3D view names its kind itself. An elevation does not: the marker that
  made it names the kind and lists its arrows, and each arrow names its view.
- A view keeps its detail level (setting -1011002: 1 coarse, 2 medium, 3 fine) and its
  discipline (setting -1005163: 1 architectural; 2 structural, 4 mechanical, 8 electrical,
  16 plumbing and 4095 coordination are estimated, the sample has only 1) among its
  whole-number settings, its title on a sheet as words of its own, and the view template
  it follows by number. BIMCraft now takes the detail level from the file (before: guessed
  from the scale).
- A list of views in BIMCraft shows for each view: family and type, the number and name of
  the sheet it is on, name, view template ("<None>" without one, estimated wording), title
  on sheet, level, detail level, discipline, phase, phase filter and the scale's number;
  filters on those columns are applied (the sample's second list keeps plans at 1 : 96).
  Legends, schedules and sheets are not listed, as in the original. The table the original
  last showed is older than the model (it lacks the views of the later shop fit-out), so
  it confirms headings, grouping, order and wording, not the count of rows. Not filled:
  scope box, view anchor, saved position, sheet collection; camera views show a scale
  where the original shows none.
- Rooms: height ("Unbounded Height"), upper limit, limit offset and base offset are kept
  with the room and shown in schedules. Check: the sample's "Room Schedule" shows 12' - 10"
  for the five indoor rooms of L5 and 25' - 0" for the three roof gardens, as in the
  original's own table.
- Walls: their typed-in words and their type's (fire rating, type mark) are kept like those
  of placed things, and "Top Constraint" is written "Up to level: <name>" or "Unconnected"
  (estimated wording; the original's table does not keep these cells).

### Typed-in numbers (turn 22)

- Besides the list of typed-in words, an element can carry a list of numbers and a list of
  whole numbers (yes/no values among them), each under the number of its kind of value.
  In the Architectural sample only walls carry such numbers (389 walls: base offset
  -1001108, and next to it -1001109, -1001105, -1001101, -1001111, -1012828, -1012829);
  the sizes and ratings of doors, windows and lights are in their family's own table
  (next section).
- A value the project defines itself is a record with a name and the measure it is in
  (the sample's "Ceiling Height": a length). BIMCraft reads these definitions.
- BIMCraft writes a number out only when it knows what it measures (from the project's
  definition, or for the few values whose headings were seen: base offset, head height,
  sill height, door thickness as lengths, wattage as power, a level's "structural" and
  "building story" as yes/no); other numbers are dropped rather than shown in a wrong
  unit. Power is kept in the file's own units, 10.7639 to the watt (the square of feet per
  metre): the sample's lights keep 1076.391, 1614.587 and 430.556, which are 100, 150 and
  40 watts exactly.

### Sizes and ratings of families (turn 23)

- Every family type points at a table of values, and a placed family at a second one with
  the values it has for itself (those go first). A row holds the number of its kind of
  value, words, a number, a whole number and an element; which one counts follows from the
  kind of value. Door thickness is -1001302 (0.14583 ft = 1 3/4 inch for 125 of the
  sample's 142 doors), fire rating -1001206 (words: "NR", "20 MIN" ... "180 MIN"), wattage
  -1150103 (written in whole watts, the step in the sample's units record), model
  -1010109, width -1001301 and height -1001300.
- BIMCraft keeps the values a schedule of the file shows, and always thickness, fire
  rating, wattage, model and description; the properties panel lists them. A family's many
  other values (they steer its shape) are not kept, nor are values that name another
  element (a material).
- The width and height of a door or window are the ones its family states. The hole in the
  wall is larger by the frame around it; BIMCraft keeps that allowance with the opening, so
  changing the width changes both. (Before, schedules showed the hole: 3' - 2 1/2" for a 3'
  - 0" door.) A difference over 1.5 ft is not taken for a frame (estimated). Check against
  the cells the original last showed in "Door Schedule": 6' - 0" x 7' - 10" once, 6' - 0" x
  8' - 8" twice, 6' - 0" x 9' - 1 3/4" once, 3' - 0" x 7' - 2" once; the same in BIMCraft.
- Head height is worked out: the top of the opening above the level its wall stands on
  (estimated; the original's table does not keep those cells).
- Frame type, head, jamb, sill and the glazing columns of the sample's schedules stay
  blank because no door or window has anything typed in there.
- A light without a stated wattage stays blank (178 of the sample's 471).

### Areas, groups, materials, levels, grids and sheets in schedules (turn 24)

Worked out from the bytes of the original's Architectural sample and compared with the
tables the original last showed, kept in the same file; checked by the test
`original_files_open_as_projects`.

- Area boundary lines are lines that name an area scheme and a level. Each is kept as
  stretches with a start, an end and a shift; the stretch counts where it lies after being
  moved by the shift to the right of its direction (onto the face of its wall, say).
- An area has no size of its own in the file: it is what the moved lines close in around
  its point, less what is closed in apart inside it.
- Two ends that met before the lines were moved stay one corner afterwards: both lines are
  drawn out or cut back to the point where the moved lines cross; where they cross outside
  both stretches the ends are joined straight; lines that run side by side are joined square
  across. An end keeps the longest reach any of its partners asks for. (How close two ends
  must be to count as meeting, 1.6 ft, is estimated.)
- Measured against the report the original itself writes for this file (its room and area
  report, release 2027.4; 32 area names): of the 12 gross areas in the report 10 are within
  1 SF and 2 within 1 in 100 (Level 1 10,220, Level 2 7,747, Level 3 11,696, Level 5 9,215,
  Parking 13,054, outdoors 2,486, 1,450 and 669 SF); of 87 rentable areas 82 within 1 SF and
  4 within 1 in 100; one, the roof garden (6,702 SF), has no report of its own. The tables
  kept in the file were older than its lines (11,647 and 1,512 SF) and are no measure.
- A room's outline is the largest of three: the faces at its lowest height, all faces that
  look down, all faces that look up (a face counts when it is less steep than 45 degrees).
  Against the same report, of 57 rooms 43 are within 1 SF and 12 within 1 in 100; two differ
  (Café Kitchen 433 for 440 SF, Green Roof 5,177 for 5,693 SF).
- Spaces are the heating and cooling twins of rooms and take their size from their own shape.
- A placed group names its type in its list of cells. Its type holds the name and the type
  mark. Groups that belong to a view group only drawings and are not listed. A copy in a row
  of copies belongs to the design alternative its row belongs to: without those of the other
  alternatives 107 remain, the original's own total, with the same number on every level.
  "Origin Level Offset" is -1133501 and "Type Mark" -1001405.
- Levels are sorted by their height, not by their name (the original's tables run Parking,
  L1, M1, L2 ... R2, and R1, Block 39 - Parapet, R2).
- Schedules by material give one row for each thing and each material of its type's layers
  (the sample's "Green Roof Materials": 36 rows, the same). The height of a floor's top is
  kept in the file as it stands.
- Levels and grids name a type, and levels a scope box and whether they are a storey. The
  words "Project Base Point", "Survey Point" and "Default" (story above) are estimated.
- Sheets name their collection and their date of issue; a sheet can be kept out of lists.
- A varied twin of a family type has no name or values of its own and names the type that
  does. This is how planting (117), parking (18 of type P90) and solar panels (29 of 582 SF
  in all per bay, 2,286 SF in total) list as in the original.
- A curtain panel's width and height are its own, not those of the box around it. Panels and
  mullions carry no design alternative of their own: they leave with the wall that holds
  them. With that the panels count as in the original's own exchange-file export of this
  file: 250 glazed, 114 solar, 63 solar wall edges, 31 solid, 4 thresholds. The 41 panels
  that are walls are listed there under their wall's or frame's name (18 and 23); BIMCraft
  lists them under one name.
- Against the same export: 133 doors, 116 windows and 20 roofs, the same in BIMCraft once
  what was taken down in a later phase (5 roofs, 18 windows) and the bare openings (9 of
  door types, 38 of a window type) are set aside.
- A door's "from" room is estimated: the one on the side away from the way it faces,
  swapped where the file says so. Entourage without a size stands as a box of 18 x 12 inches
  with its own height (estimated).
- "WV_Sheet List" gives 67 sheets, and so does a new sheet list made in the original
  (release 2027.4) from the same file; the table of 48 kept in the file was older than its
  sheets. Not agreeing: the kept parking table lists 43 spaces in a group "Project" of which
  the file holds none.

### Name, icon and project files (turn 23)

- The program is called BIMCraft (before: Atrium); the person chose the name and described
  the icon: one arch on a rounded blueprint-blue square, the left half as thin white
  drafting lines with a small dimension, the right half a solid in warm sand. It is drawn
  by the program itself; `bimcraft --write-icons assets` writes the files a build uses.
- Projects are saved with the ending .bimcraft; projects saved before as .atrium open too.

### Curved walls (turn 18)

- A curved wall's line is an arc lying level (centre, two directions, radius, start and
  end angle); its bottom and top are the reach of its upright round side faces. Checked
  on the Architectural sample: 32 of its 33 curved walls read this way (one has no such
  faces).
- BIMCraft has no curved wall of its own: each comes in as a run of straight pieces of at
  most 7.5 degrees of turn (estimated), so doors find their place in the nearest piece
  and schedules count the pieces.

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

Choices of this rebuild (estimated): a curtain wall whose panels came in as things of their own draws no
panels and mullions itself; a stair or railing brought in this way is a line down the
middle of its shape with the shape's width and height;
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

### Colours, display styles, area types, worked-out columns, flexible ducts (turn 25)

- A material keeps its colour as one number: lowest byte red, then green, then blue; and
  how see-through it is, from 0 to 1. A face names its material; one that names none has
  the material of its category's style; a panel or mullion type names its own. Checked on
  the sample: the glass type is "Glass", the solar infill is 100, 100, 100, and the solar
  panels, brick and green roofs show in those colours.
- A view's display style is a number: 1 wireframe, 2 hidden line, 3 shaded, 4 shaded with
  edges, 5 rendering, 6 realistic, 7 consistent colours, 8 realistic with edges, 9 textures
  (the list of names the original publishes for add-ins).
- The type of an area: 0 gross building, 1 and 3 exterior, 2 building common, 4 floor,
  5 major vertical penetration, 6 office, 7 store (the original's own words for them, in
  that order; checked against the names of the sample's areas).
- A worked-out schedule column is kept as a small tree: numbers, other columns of the same
  row, and sums of two parts (1 adds, 4 divides; 2 subtracts and 3 multiplies are
  estimated), with round up (19), round down (20) and round (18, estimated). Empty cells
  count as 0. Checked: the sample's occupancy loads (52, 2, 3, 29, 18, 27 and 15, with
  totals 57, 133, 88 and 49) come out the same as in its stored table.
- A flexible duct's line is a list of points, each with a direction and how far along it
  lies; between two points it is the usual smooth cubic. All 31 of the services sample read
  this way; one was checked closely (its ends, and its length within 4% of the stored one).

Choices of this rebuild (estimated): a material that is see-through by 0.55 or more is drawn
as glass, others solid; a wall, floor or roof has the colour of its first layer that has a
width and a known colour; realistic views are drawn shaded; a view through a camera is drawn
whole and without perspective; a flexible duct is six short straight pieces between two of
its points.

### Tools added in turn 25 (choices of this rebuild, estimated)

- Path of Travel: walls, columns, furniture and equipment stand in the way, doors let
  through; walking speed 4.4 ft a second (3 miles an hour); steps of 3 in or more.
- Beam System: beams run along the outline's first side, evenly spaced, at most 1800 mm
  apart to begin with, none on the edges.
- Split with Gap: 25 mm to begin with. Parallel runs: 300 mm apart to begin with.
- Callout: a view of its own at twice the size of the drawing it is taken from.
- PDF: pens as wide as on screen; a drawing that is not a sheet gets a 10 mm border; letters
  the standard font does not have (Japanese, for one) come out as question marks.
- IFC: version 4; every element with its shape, colour, type and mark, rooms as spaces,
  lengths in metres.

### Changing the model in a schedule, and dimensions that follow (choices of this rebuild, estimated)

- Every row of a schedule knows what it stands for. What is typed into a cell is written to
  all of it as one step back; a row shared by several elements changes them all.
- Can be typed: marks, comments, room numbers and names, a room's words from a file, project
  parameters, sizes and sill heights of doors and windows, the height of a wall that is not
  tied to a level, thickness of floors, roofs and ceilings, offsets; names and heights of
  levels, names of grid lines, views and sheets, sheet numbers, the scale of a view. Chosen
  from a list: type, level, phase, detail level, yes or no. Everything else (areas, lengths,
  volumes, counts, calculated columns) follows from the model.
- Refused, with the reason: a length that is not one, a size of zero, an empty or used sheet
  number or level, grid or view name, anything from a linked file. A mark or room number used
  twice is allowed, but said.
- At most 8 filters and 4 levels of sorting. Filters compare lengths, areas and volumes as
  numbers in the project's units; words without regard to capitals.
- A calculated column is a sum of other columns: + - * / with brackets, round( ), roundup( ),
  rounddown( ). When a column it uses is taken away its cells stay empty.
- A dimension remembers for each measured point what it was taken from: the middle or a face
  of a wall, the end or middle of a line, the edge or middle of a door or window, a grid line,
  the point something stands on, or (in elevations and sections) a level. Where two lines
  cross it keeps both. A point within 1/30 mm of something belongs to it; walls come before
  other things, and those before grid lines.
- The dimension line keeps its distance from what is measured. Moving only the dimension
  moves its line. A dimension goes when something it measured is deleted and nothing else is
  at that point.

### Typing a value on a dimension, and families made here (choices of this rebuild, estimated)

- A new value on a dimension moves what one of its two points belongs to; the second point
  unless the other is chosen. Walls, grid lines and levels move square to themselves and walls
  that meet a moved wall at its end stretch along. A door or window slides along its wall. The
  end of a wall goes out or in when the dimension runs along it, and what is in the wall stays
  where it is. Of an outline only the side that was measured moves; its neighbours keep their
  direction.
- Nothing changes, and the reason is said, when: the point belongs to nothing, the thing is
  pinned or linked, a door would leave its wall, a wall would get too short, both points go
  along together, or the dimension came from a file. Slanted walls are brought to the value in
  up to 12 steps, to within 1/300 mm.
- A family has named sizes (length, number, yes or no), types that give them values, and
  shapes: extrusion, blend, revolve, sweep and swept blend, as a solid or as a cut. Every
  measure can be a sum of named sizes with the project's formulas. A size with a formula is
  worked out from the others; a size marked "own" can differ for every placed one.
- Plain numbers are millimetres, or feet in a project of feet; numbers with a unit work too.
- A cut takes away only from the solids above it in the list. Whole circles have 32 corners.
  At most 200 copies of a shape, 20,000 faces in a family, 1,500 in a shape that is cut.
- Doors and windows use the sizes called Width and Height for the hole in the wall and can
  use "Wall Thickness". Other families take their width, depth and height from their shape.
- Placed ones follow their family at once. While a family can't be worked out they keep their
  last good shape. A family or type that is in use can't be taken away.
- A family is kept in its project and can be saved to a file of its own (.bimfamily). These
  are not the original's family files, and saved Revit copies do not contain them.
- In a section the cut through such a component is still a plain box, and in plan a door or
  window of a family has the usual door or window sign unless it has a symbol of its own.
- Views of up to 1,800 pieces are painted in their exact order from back to front; larger
  ones are sorted by the middles of their pieces, as before.

### Letters, assistants and scripts that run by themselves (choices of this rebuild, estimated)

- The window's letters are Inter 4.1 (asked for by the person), Regular for text and SemiBold
  for headings; signs it lacks come from the fonts used before. Its licence, the SIL Open Font
  License 1.1, is kept beside the font. PDF files still use the standard PDF font.
- Assistants speak the Model Context Protocol, one JSON message on each line of standard input
  and output. `--mcp` passes requests on to the open window; `--mcp <file>` works on a project
  file without a window and only looks unless `--allow values` or `--allow all` is given.
- The window listens on this computer only, at a port drawn by the system, and only while the
  person has switched assistants on (off at first). The port and a number drawn anew each time
  are in the person's settings folder; whoever does not give that number gets no answer.
- Every request is held against a strict description of its inputs. A change is made on a copy,
  compared with the project, and judged by what really differs: "Names and Values" lets
  through names, numbers, comments, own values and stored data, "Everything" the rest.
- The person is asked before every change (at first), only before big ones, or never. Big is:
  something is deleted, walls, floors, roofs, columns, beams, stairs or foundations change,
  a level or the types change, or more than 25 things are touched.
- A kept change is one undo step. If the project changed while the request ran, it runs again,
  up to three times. A trial collects changes on a copy until it is kept or thrown away.
- Everything asked is written down in a record file beside the settings; past 4 MB a new one
  starts and the last one stays.
- JavaScript runs in a helper process with no files and no network: 600 MB of memory, 20
  seconds without asking anything, 120 seconds altogether, 20 million rounds of one loop.
- A ray meets the surfaces things are drawn with. Two things are in each other's way when
  their solids overlap by more than 5 mm; things without solids count as their box. Rooms lie
  side by side where a wall has one on each side, looked at every 150 mm along it.
- Scripts with a line such as "when added Doors" run once after a change is finished, in the
  same undo step; what they do starts no other script, and undoing starts none.
- Views through a camera of up to 1,800 pieces are painted in their exact order as well.

### The window's top bar (choices of this rebuild, estimated)

- The quick buttons, the title and the window buttons share one bar, 36 high (asked for by the
  person). BIMCraft draws it itself; the system draws no title bar of its own.
- The title stands in the middle of the window, or of the room that is left, and is shortened
  when there is too little. A star after the project's name means unsaved changes.
- Dragging an empty part of the bar moves the window; a double click makes it fill the screen
  or puts it back. Each window button is 46 wide; Close turns red under the pointer.
- The window is resized from within 5 of its edge; a corner reaches 14 along both sides.
- On macOS the system's own three buttons stay, at the left of the same bar.

### Roofs, stairs, tied dimensions and buttons for assistants (choices of this rebuild, estimated)

- A roof over any outline: every side rises with the same slope from its edge, and the faces
  meet in ridges, hips and valleys. A side marked as a gable stands upright, and its
  neighbours run on to it. Side numbers count round the outline from its first corner. An
  outline that can't be closed this way gets a flat roof.
- A stair that turns has flights along its path and, at each turn, a level landing or steps
  that fan out round the inner corner. Every riser is used once and all are equally high; a
  landing takes the place of one tread. A turn can be at most about 137 degrees. The steps are
  250 mm thick at their lower edge. Railings follow both sides, flights and turns.
- A locked dimension keeps its length: when one end is moved the other comes along; what was
  moved stays. When it can't (both ends pinned) the lock opens and says why. "Equal Spacing"
  keeps a row of things evenly apart between its first and last; they show EQ.
- One click on a round edge places a radius or diameter. It follows its round thing. A new
  value changes a round outline, or the named size behind it in its family.
- In a project of feet and inches every usual type has the customary size next to its metric
  one (steps: 1/32" up to 7 mm, 1/8" up to 25 mm, 1/2" up to 150 mm, 1" up to 600 mm, 2" up to
  1200 mm, 6" above), and its name says so. Types read from the original's templates keep the
  sizes found there.
- Closing the window with unsaved changes asks: Save, Don't Save or Cancel.
- A family can stand inside another, at most 6 deep and never inside itself. Its sizes can be
  sums of the outer one's. A cut of the outer family goes through it. Saved to a file, a family
  takes along those inside it.
- A plan symbol is made of lines, rectangles, circles and arcs (a point every 7.5 degrees).
  With one, plans show it in place of the shape; ceiling plans, elevations and 3D do not.
- TypeScript: types are taken out before the code runs; nobody checks whether they are right.
  Code that can't be read as JavaScript but can as TypeScript is taken as that.
- An assistant's button is pressed on a copy of the project in a window nobody sees; what
  changed goes through the same rules and questions as every other change. Clicks reach 9 mm
  far, points are taken as given (no snapping), outlines go corner by corner. Files, printing,
  other programs, sharing and the program's own options stay out of reach, and so do opening,
  saving, undo and exit. At most 300 steps in one request; scripts can't press buttons.

## Rules added last (BIMCraft's own unless a source is named)

- A side of a roof can have a slope of its own; gable ends stay upright.
- Curved and spiral stairs: the steps turn about a centre; a post under 150 mm stands in the
  middle of a spiral; the walking line is drawn as arcs of 7.5 degrees; a stair that turns
  is 250 mm thick under its steps so that one can walk beneath it.
- A wall can lean: "Angle From Vertical", in degrees, tips it about its bottom line, more
  than 0 to its outer side (the left of its direction, the right when flipped), at most 80
  degrees. Doors and windows lean with their wall. A plan shows a leaning wall where a cut
  1200 mm above the level meets it; a section cuts it as a slanted piece.
- A grid line can be an arc through three points: its two ends and a point between them. It
  is drawn as straight pieces of at most 3 degrees, with its bubble past its second end, and
  is not shown in elevations and sections.
- Railing types can have rules: the height of the top rail, the heights of the rails below
  it, a row of balusters that repeats (each one: size along x across, distance from the one
  before, the heights it stands between), posts, and where left-over space goes (beginning,
  end, centre, or spread to fit).
- Material patterns: rows of parallel lines, each row with its direction, starting point,
  shift along and across, and dashes. A pattern is drawn on faces in elevations and 3D, on
  cut faces in sections and plans (from medium detail), and on floors in plans. Lines closer
  than 0.35 mm on paper, or under 3 pixels on screen, are not drawn; at most 12,000 lines
  for one face and 250,000 for a drawing.
- Python scripts run in a helper that has the language but none of its add-on libraries and
  no way to files, programs or the network; they work on the project through the same calls
  as JavaScript.
- DGN files: version 7 is read and written (30,480 steps to the foot in metric files, 12,000
  in customary ones); version 8 is read but not written. DWFx files are written as packages
  of pages and read back as lines and words; the flat pages of the older DWF kind are read.

- Cloud and shared folders (in place of the original's online service, which is not used):
  the folders of cloud drives are looked for where their programs put them (OneDrive: the
  places Windows names, or the folders under Library/CloudStorage on a Mac; Google Drive: a
  drive with a folder "My Drive"; Dropbox: the folder its own settings file names; iCloud
  Drive, Box, Nextcloud: their usual folders at home). Projects are kept in a folder
  "BIMCraft" inside, read one folder deep. A copy written there never replaces a file: the
  same name gets a number. Putting away moves a project to "Put Away"; nothing is deleted. A
  shared project keeps its name. Publishing writes into "Published / project / date and
  time". Files are written beside their place first and then renamed, so the drive's program
  never carries half a file.
- A shared project is only synchronized when the project in the folder and the team's list
  beside it name the same revision; otherwise the drive's program is still carrying files.
  Copies the drive's program makes when two computers write at once are known by their
  names: "conflict" in the name, a number in brackets, or a computer's name in capitals after
  a dash.
- The Assistant window: the model may use tools 40 times in a row before it has to answer;
  an answer of a tool longer than 60,000 letters is cut; the model's own answer may be 8,192
  tokens long; the service gets 20 seconds to connect and 15 minutes to answer. A key is
  only sent to an address that begins with https, or to this computer itself. The models
  suggested to begin with were in the services' public lists on 2026-12-18.

## From the original's files, found by looking at sample files

- Fill patterns: a list of rows, each with an angle, a starting point, the shift along and
  across to the next line, and dashes given as lengths drawn and left out. A switch says
  whether the pattern keeps its size in the model (brick courses) or on paper (hatching).
  A material names a pattern and a colour for its surface and for its cut face.
- Railing types hold their baluster rules as a repeating row (each baluster: its family,
  distance from the one before, bottom and top with offsets; top "-2" means the top rail),
  the space at the end of a row, how left-over space is shared (0 beginning, 1 end, 2 centre,
  3 spread to fit: estimated from the order of the original's list), and posts at the
  start, the end and corners.
- A leaning wall's side faces run along its line and rise at a slant; how far they move
  sideways for each unit of height is its lean. Its line is kept at a height of its own and
  is brought down the slant to the wall's bottom. Read from four walls of the sample
  building; BIMCraft takes walls leaning up to 80 degrees.
- A curved grid line would be an upright round surface between two angles, the way the round
  sides of curved walls are kept. No file at hand holds one, so this is an estimate.
- A family file keeps the family being made and, after it, the families placed inside it.
  Its shape is made of its forms, of forms joined into one, and of the families placed in
  it. Left out: forms that cut hollows (they carry whole-number value -1155218 set to 1, and
  no material), placed families that are nothing but hollows, and the block that stands in
  for whatever the family is to be placed on (named by the family's record, or marked 0x1001
  on its solid). Checked on the 28 precast families and 62 templates the original installs;
  the two marks are estimates from those.
- Things placed on a floor keep their place the same way as things that stand by
  themselves, with the floor's number as what they are attached to. Those on a work plane
  keep their place measured in that plane instead, and are not written yet.

## Other programs' files read with own code (older DWF, DGN version 8, SketchUp)

Worked out by looking at files, not from any published layout. The DWF and DGN files were
written by the original (release 2027.4) from its own sample projects and its default
template; the SketchUp files are the public test files of SketchUp's own test collection
(MIT licence). None of these files is part of BIMCraft.

- Older DWF: twelve letters "(DWF V06.00)" and then a packed folder. Its list (manifest)
  names the pages; a flat page has a drawing stream and a description with the paper size
  (mm or in) and sixteen numbers that carry stream steps to paper units. The stream is a
  row of commands: words in round brackets, byte groups in curly brackets with their
  length, and single letters followed by numbers. Every point is told as the step from the
  point before, across commands. Read: lines, polylines and outlines of filled areas,
  circles, arcs, ellipses, words with their height and turn (65,536 steps to the full
  turn), the clip window of a view, squeezed parts (zlib). Passed over: pictures,
  triangles, shaded areas, marks. Things drawn in white and hidden things are left out. 3D
  pages (another stream kind) are refused with a plain message. Checked on a 17-sheet file:
  every page's drawing lies exactly on its paper (1066.8 × 762 mm).
- DGN version 8: a compound file (the same container the original's project files use).
  Each model has a head stream and streams of drawn elements in parts of 1,000, each part a
  16-byte head and a zlib stream. An element: four empty bytes, then its kind, marks, size
  and where its attachments start (both counted in two-byte words), level, number, time,
  style, weight, colour, a box of six whole numbers, then its own data from byte 104. Kinds
  read: 3 line, 4 line string, 6 shape, 11 curve as its points, 15 ellipse, 16 arc (start,
  sweep, two radii, a four-number turn, centre), 17 words (one-byte or two-byte letters,
  height, turn, origin at the top left), 35 placed symbol (a 3×3 matrix and an origin; the
  symbol's name stands in an attachment, its parts in the shared stream under a kind-34
  head). Lengths: the head stream says how many steps make a unit; the original writes
  304,800 steps to the foot. Not read: solids and meshes (the original's own 3D export
  holds none), dimensions as such, references to other files. Checked by eye on an exported
  plan (17,791 lines, 117 words): grids, ducts, tags and words in their places; turned
  words agree with the same sheet's DWF.
- SketchUp (2021 and later): after the words "SketchUp Model", the version and "VFF", a
  packed folder (sizes kept in the long form). `model.dat` is a tree of parts, each a
  two-byte kind, a four-byte length and its data. Kinds are round numbers: 1500 entity
  (1502 its number), 2000 drawn thing (2001 material, 2003 marks: 1 hidden, 8 and 16
  softened or smoothed edge), 2500 vertex (2501 three reals, inches), 3000 edge (3001 and
  3002 its two vertices), 3500 face (3501 plane, 3502 loops), 4500 loop, 4000 edge use
  (4001 edge, 4002 whether it runs backwards), 5000 the things of a model or part (5001
  vertices, 5002 edges, 5003 faces), 5500 a part's definition (5502 name), 6500 a placing
  (6502 thirteen reals: three rows that turn and stretch, a shift, one divisor; 6503 the
  number of the placed part's things), 7500 group, 8000 picture, 13000 material (13004
  name). Each material's colour stands in a small text file in the folder `materials`. The
  first loop of a face is its outline, further loops are holes. Checked on seven sample
  files against the preview pictures they carry (a figure, a sliding door with glass, a
  picture standing upright).
- SketchUp before 2021 keeps everything as one stream of objects without lengths, each
  class with a layout per version: not read. NWC: no sample could be made (the original's
  exporter for it is a separate add-in that is not installed) and none was studied.

## Values measured in the running original (release 2027.4)

Read from the original's own settings windows, opened on a copy of its metric starting
project (and from what it wrote for a copy of its Architectural sample). Nothing was saved
with it. Each value is also in `mechanics.json` with its source.

- Snaps: every object snap is ticked to start with (endpoints, midpoints, nearest, work
  plane grid, quadrants, intersections, centers, perpendicular, tangents, points; remote
  objects, point clouds, coordination models). Length steps 1000 ; 100 ; 20 ; 5 and angle
  steps 90 ; 45 ; 15 ; 5 ; 1. The step in use is the largest that takes up less than 2 mm on
  the screen. BIMCraft now follows that rule; it has four of the object snaps.
- Temporary dimensions measure walls from their centerlines, doors and windows from their
  centerlines. BIMCraft now starts with centres.
- Detail level by scale: Coarse 1:5000 to 1:50, Medium 1:25 to 1:10, Fine 1:5 to 1:1.
  BIMCraft put 1:50 and 1:10 one level too fine before; corrected.
- Line weights: sixteen, 0.10 to 10.00 mm, the same in the annotation and the perspective
  table and the same as BIMCraft's. The model table gives each weight a width for each of
  six scales (1:10 to 1:500; weight 1 is 0.18 mm down to 0.10 mm); BIMCraft uses one width
  for each weight at every scale.
- Halftone: brightness 50, the same.
- Site: contours every 5000 mm through 0 with further ones every 1000 mm; the cut ground is
  filled down to -3000 mm with the material Earth; angles as degrees from north or south in
  degrees, minutes and seconds. BIMCraft now draws a contour every 1000 mm and every fifth
  heavier, which gives the same picture.
- Rebar cover: one setting, "Rebar Cover 1", 25.0 mm. BIMCraft now starts with it (and
  keeps one of its own for foundations).
- Phase filters of a starting project: Show All, Show Complete, Show Demolition, Show New +
  Existing, Show Only Current Phase. BIMCraft's "Add the usual phase filters" now adds these.
- Areas and volumes: both are worked out; rooms are measured at the wall finish.
- Sun: a lighting sun at azimuth 135 and altitude 35 degrees relative to the view. BIMCraft
  places its sun by place, day and hour instead.
- Load cases: DL1, LL1, WIND1, SNOW1, LR1, ACC1, TEMP1, SEIS1 (numbers 1 to 8, each with its
  kind of load). BIMCraft keeps its own five cases, which its load combinations name.
- Structural symbols are cut back 2.5 mm at braces, 1.5 mm at columns, 2.5 mm at beams and
  trusses. Hidden lines of ducts, pipes and wiring are drawn thin with gaps of 1.6 mm.
- Project units of the metric starting project: lengths in mm without decimals, areas in m2,
  angles with two decimals, digits grouped as 123,456,789.00.
- Not measured: the tables inside the Mechanical and Electrical Settings windows (duct,
  pipe, wiring and voltage pages), the contents of the line style, line pattern, fill
  pattern and object style lists beyond their first rows, the imperial starting project,
  and how near the pointer must be for an object snap to take hold. The values BIMCraft
  uses for those stay marked as estimated.

## Where this rebuild differs

- The original has no version for macOS. On a Mac this program puts its menus in the system's
  menu bar and uses the system's title bar, the way programs there do; none of that follows
  the original. Undo, Redo, Cut, Copy, Paste and Select All from that menu bar are passed on
  as the keys they stand for, to the text box or drawing that has the keyboard.
- Cloud projects, publishing and the assistant do not use the original maker's online
  service. They work through a cloud-drive or shared folder, and through an AI service the
  person has a key of their own for.
- Projects are saved in this program's own file format. The original's projects and
  templates can be opened in part (see above). Changed names, numbers, marks, comments,
  notes, room values, view scales and project details, and things that were moved and stand
  by themselves or stay on their level floor, can be written into a copy of them.
- Resized, new and deleted things, level heights, and things in groups or attached to walls
  are not written into such a copy: the original keeps the worked-out shape of everything
  that depends on them and only works it out again itself, so a copy changed from outside
  would disagree with itself.
- A family file keeps the shape of one size. BIMCraft's own rule for the other sizes (not
  the original's, which follows the family's rules): the type whose Width, Depth, Length,
  Height or Diameter fit the sides of the saved shape's box within 1% or 1 mm tells which
  size runs along which side; every other type shows the shape stretched by its size over
  that one, each way kept between 0.02 and 50. Where no type fits, every type shows the
  saved shape. Of the seven sample families with more than one type, two stretch.
- A material's picture: its record holds the appearance as a flat list of named values; a
  picture has its own run of them with a name for what it is used for (colour pictures are
  named with "albedo", "diffuse" or "color"; relief ones with "bump", "norm", "rough"), the
  real width and height one copy of the picture covers (with their unit), and the file as
  the same name in three sizes, "1/Mats/x.jpg|2/Mats/x.jpg|3/Mats/x.jpg". The pictures
  themselves are not in the project: the original installs them once per computer under
  Common Files, Autodesk Shared, Materials, Textures, in folders 1, 2 and 3 (small to
  large). 100 of the 300 materials of the sample project name a colour picture.
- BIMCraft's Realistic style (number 4 of its own; the original's 5, 6 and 8 come in as it)
  lays the picture on each face in real size: across along the face, up along the face's
  own upward direction, repeated, and lit like the shaded style. Only names inside the
  picture folders are followed: no whole paths, drive letters or steps upward.
