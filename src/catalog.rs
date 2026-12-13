//! The tabs of tools along the top: what is built, and what the original also offers that is not built yet.

pub struct Btn {
    pub id: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
}
pub struct Panel {
    pub name: &'static str,
    pub btns: &'static [Btn],
}
pub struct Tab {
    pub name: &'static str,
    pub panels: &'static [Panel],
    /// Commands of the original that are listed but not built yet, separated by '|'.
    pub more: &'static str,
}
const fn b(id: &'static str, label: &'static str, tip: &'static str) -> Btn {
    Btn { id, label, tip }
}

/// The first panel of every tab in the original.
const SELECT: Panel = Panel { name: "Select", btns: &[b("modify", "Modify", "Select and edit (Esc)")] };
const LEVEL: Btn = b("level", "Level", "Add a level: click a height in an elevation or section (LL)");
const GRID: Btn = b("grid", "Grid", "Draw a grid line in a plan (GR)");

pub const TABS: &[Tab] = &[
    Tab {
        name: "Architecture",
        panels: &[
            SELECT,
            Panel { name: "Build", btns: &[
                b("wall", "Wall", "Draw walls: click start and end (WA)"),
                b("door", "Door", "Place a door in a wall (DR)"),
                b("window", "Window", "Place a window in a wall (WN)"),
                b("component", "Component", "Place furniture (CM)"),
                b("column", "Column", "Place an architectural column"),
                b("roof", "Roof", "Draw a roof outline; all edges slope"),
                b("ceiling", "Ceiling", "Draw a ceiling outline"),
                b("floor", "Floor", "Draw a floor outline"),
                b("curtain_wall", "Curtain Wall", "Draw a glazed wall"),
            ] },
            Panel { name: "Circulation", btns: &[
                b("railing", "Railing", "Draw a railing path"),
                b("ramp", "Ramp", "Draw a ramp from bottom to top"),
                b("stair", "Stair", "Draw a straight stair run; risers are worked out from the level height"),
            ] },
            Panel { name: "Model", btns: &[b("model_text", "Model Text", "Place 3D text"), b("model_line", "Model Line", "Draw a line that shows in every view")] },
            Panel { name: "Room & Area", btns: &[
                b("room", "Room", "Click inside closed walls to add a room (RM)"),
                b("room_sep", "Room Separator", "Draw a line that divides rooms"),
                b("tag_room", "Tag Room", "Click a room to tag it (RT)"),
            ] },
            Panel { name: "Opening", btns: &[b("shaft", "Shaft", "Draw a shaft opening outline")] },
            Panel { name: "Datum", btns: &[LEVEL, GRID] },
            Panel { name: "Work Plane", btns: &[b("ref_plane", "Ref Plane", "Draw a reference plane (RP)")] },
        ],
        more: "Wall by Face|Wall Sweep|Wall Reveal|Roof by Extrusion|Roof by Face|Roof Soffit|Fascia|Gutter|Floor by Face|Slab Edge|Automatic Ceiling|Curtain System|Curtain Grid|Mullion|Model In-Place|Model Group|Area|Area Boundary|Area Tag|Opening by Face|Wall Opening|Vertical Opening|Dormer Opening|Set Work Plane|Show Work Plane|Work Plane Viewer|Stair Path|Tread and Riser Numbers|Multistory Stairs",
    },
    Tab {
        name: "Structure",
        panels: &[
            SELECT,
            Panel { name: "Structure", btns: &[
                b("beam", "Beam", "Draw a beam (BM)"),
                b("struct_wall", "Wall", "Draw structural walls"),
                b("struct_column", "Column", "Place a structural column (CL)"),
                b("struct_floor", "Floor", "Draw a structural floor"),
                b("brace", "Brace", "Draw a brace between two levels (BR)"),
            ] },
            Panel { name: "Foundation", btns: &[
                b("found_isolated", "Isolated", "Place a footing"),
                b("found_wall", "Wall", "Draw a strip footing"),
                b("found_slab", "Slab", "Draw a foundation slab"),
            ] },
            Panel { name: "Datum", btns: &[LEVEL, GRID] },
        ],
        more: "Truss|Beam System|Analytical Member|Analytical Link|Analytical Panel|Boundary Conditions|Loads|Load Cases|Load Combinations|Structural Settings",
    },
    // The original shows a Concrete and a Steel tab here. Their names and place were read from its
    // open window; which commands sit on them is assumed from its reinforcement and steel commands.
    Tab {
        name: "Concrete",
        panels: &[SELECT, Panel { name: "Concrete", btns: &[
            b("struct_wall", "Wall", "Draw structural walls"),
            b("struct_column", "Column", "Place a structural column (CL)"),
            b("struct_floor", "Floor", "Draw a structural floor"),
            b("found_slab", "Slab", "Draw a foundation slab"),
        ] }],
        more: "Rebar|Area Reinforcement|Path Reinforcement|Fabric Area|Fabric Sheet|Rebar Cover|Rebar Coupler|Free Form Rebar|Reinforcement Settings|Precast Split|Precast Mounting Parts|Precast Shop Drawings",
    },
    Tab {
        name: "Steel",
        panels: &[SELECT, Panel { name: "Steel", btns: &[
            b("beam", "Beam", "Draw a beam (BM)"),
            b("struct_column", "Column", "Place a structural column (CL)"),
            b("brace", "Brace", "Draw a brace between two levels (BR)"),
        ] }],
        more: "Structural Connection|Connection Settings|Steel Plate|Bolts|Anchors|Holes|Shear Studs|Welds|Corner Cut|Cope|Miter|Shorten|Contour Cut|Saw Cut|Cut Through|Cut By",
    },
    Tab {
        name: "Systems",
        panels: &[
            SELECT,
            Panel { name: "HVAC", btns: &[
                b("duct", "Duct", "Draw a duct (DT)"),
                b("air_terminal", "Air Terminal", "Place a diffuser"),
                b("mech_equipment", "Mechanical Equipment", "Place a unit"),
            ] },
            Panel { name: "Plumbing & Piping", btns: &[
                b("pipe", "Pipe", "Draw a pipe (PI)"),
                b("plumbing_fixture", "Plumbing Fixture", "Place a sink, toilet or bath"),
                b("sprinkler", "Sprinkler", "Place a sprinkler"),
            ] },
            Panel { name: "Electrical", btns: &[
                b("cable_tray", "Cable Tray", "Draw a cable tray (CT)"),
                b("conduit", "Conduit", "Draw a conduit (CN)"),
                b("light_fixture", "Lighting Fixture", "Place a light"),
                b("elec_fixture", "Electrical Fixture", "Place a receptacle"),
                b("elec_equipment", "Electrical Equipment", "Place a panel"),
            ] },
        ],
        more: "Duct Placeholder|Duct Fitting|Duct Accessory|Flex Duct|Convert to Flex Duct|Pipe Placeholder|Parallel Pipes|Pipe Fitting|Pipe Accessory|Flex Pipe|Wire (Arc, Spline, Chamfered)|Parallel Conduits|Cable Tray Fitting|Conduit Fitting|Communication Device|Data Device|Fire Alarm Device|Lighting Device|Nurse Call Device|Security Device|Telephone Device|Mechanical Control Device|Plumbing Equipment|Fabrication Part|Multi-Point Routing|Schematic Modeler|Space|Space Separator|Space Tag|Zone|Panel Schedules|Check Duct Systems|Check Pipe Systems|Check Circuits|Show Disconnects|System Browser|Mechanical Settings|Electrical Settings|Duct Legend|Pipe Legend|Sizing Calculator|Pressure Loss Reports|Load Classifications|Demand Factors",
    },
    Tab {
        name: "Insert",
        panels: &[SELECT, Panel { name: "Import", btns: &[b("import_dxf", "Import DXF Lines", "Bring the lines of a DXF drawing into the current view")] }],
        more: "Link Building Model|Link IFC|Link CAD|Link Topography|Link PDF|Link Image|Coordination Model|Point Cloud|Decal|Manage Links|Import CAD (DWG, DGN, SAT, SKP)|Import gbXML|Import PDF|Import Image|Manage Images|Load Component File|Load from Online Library|Load as Group|Insert Views from File|Insert 2D Elements from File|Import Line Weights",
    },
    Tab {
        name: "Annotate",
        panels: &[
            SELECT,
            Panel { name: "Dimension", btns: &[
                b("dim_aligned", "Aligned", "Dimension between two points (DI)"),
                b("dim_linear", "Linear", "Horizontal or vertical dimension"),
                b("dim_angular", "Angular", "Dimension an angle: corner, then both sides"),
                b("spot_elev", "Spot Elevation", "Show the height of a point (EL)"),
            ] },
            Panel { name: "Detail", btns: &[
                b("detail_line", "Detail Line", "Draw a line in this view only (DL)"),
                b("filled_region", "Region", "Draw a filled shape"),
                b("masking_region", "Masking Region", "Draw a shape that covers what is below"),
                b("rev_cloud", "Revision Cloud", "Draw a cloud around a change"),
            ] },
            Panel { name: "Text", btns: &[b("text", "Text", "Place a note (TX)")] },
            Panel { name: "Tag", btns: &[b("tag", "Tag by Category", "Click an element to tag it (TG)"), b("tag_all", "Tag All", "Tag every door, window and room in this view")] },
        ],
        more: "Radial Dimension|Diameter Dimension|Arc Length Dimension|Spot Coordinate|Spot Slope|Alignment Station|Detail Component|Repeating Detail|Insulation|Detail Group|Check Spelling|Find and Replace|Multi-Category Tag|Material Tag|Tag by Example|Beam Annotations|Element Keynote|Material Keynote|User Keynote|Keynote Legend|Colour Fill Legend|Symbol|Span Direction|Stair Path|View Reference|Rebar Bending Detail|Multi-Rebar Annotation|Dimension Types|Arrowheads|Loaded Tags and Symbols",
    },
    Tab {
        name: "Analyze",
        panels: &[
            SELECT,
            Panel { name: "Check", btns: &[b("warnings", "Review Warnings", "List problems in the model"), b("interference", "Interference Check", "Find elements that run into each other")] },
            Panel { name: "Reports", btns: &[b("schedule", "Schedule", "Make a table of elements"), b("takeoff", "Material Takeoff", "Total areas and volumes by material")] },
        ],
        more: "Energy Model|Energy Settings|Heating and Cooling Loads|Systems Analysis|Solar Study|Sun Settings|Daylight Potential|Wind Estimate|Wind Simulation|Micro Climate|Path of Travel|Multiple Paths|Reveal Obstacles|One-Way Indicator|People Content|Spatial Grid|Analytical Automation|Analysis Display Styles|Building and Space Type Settings|Area and Volume Computations|Export gbXML|Loads Reports|Manage Scenarios",
    },
    Tab {
        name: "Massing & Site",
        panels: &[SELECT, Panel { name: "Model Site", btns: &[
            b("toposolid", "Ground", "Draw a ground outline"),
            b("property_line", "Property Line", "Draw a property line"),
            b("site_component", "Site Component", "Place a tree"),
            b("parking", "Parking", "Place a parking space"),
        ] }],
        more: "In-Place Mass|Place Mass|Show Mass|Mass Floors|Curtain System by Face|Roof by Face|Wall by Face|Floor by Face|Ground from Import|Ground by Face|Graded Region|Label Contours|Sub-Divide Ground|Smooth Shading|Property Line Data",
    },
    Tab {
        name: "Collaborate",
        panels: &[SELECT, Panel { name: "Coordinate", btns: &[b("interference", "Interference Check", "Find elements that run into each other"), b("warnings", "Review Warnings", "List problems in the model")] }],
        more: "Collaborate (Worksharing)|Collaborate in Cloud|Worksets|Synchronize with Central|Reload Latest|Relinquish All Mine|Show History|Restore Backup|Editing Requests|Worksharing Monitor|Copy/Monitor|Coordination Review|Coordination Settings|Reconcile Hosting|Shared Views|Publish Settings|Issues|Manage Cloud Models|Repair Central Model|Gray Inactive Worksets",
    },
    Tab {
        name: "View",
        panels: &[
            SELECT,
            Panel { name: "Graphics", btns: &[b("visibility", "Visibility/ Graphics", "Choose which categories show in this view (VG)"), b("thin_lines", "Thin Lines", "Draw every line one pixel wide (TL)")] },
            Panel { name: "Create", btns: &[
                b("view3d", "3D View", "Open the 3D view"),
                b("section", "Section", "Draw a section line in a plan"),
                b("plan_view", "Plan Views", "Make floor and ceiling plans for every level"),
                b("drafting_view", "Drafting View", "A blank drawing for details"),
                b("legend", "Legend", "A blank drawing for legends"),
                b("schedule", "Schedules", "Make a table of elements"),
                b("dup_view", "Duplicate View", "Copy the current view"),
            ] },
            Panel { name: "Sheet Composition", btns: &[b("new_sheet", "Sheet", "Add a sheet with a title block"), b("place_view", "Place View", "Put a view on the current sheet")] },
            Panel { name: "Windows", btns: &[
                b("close_inactive", "Close Inactive", "Close every tab but this one"),
                b("toggle_props", "Properties", "Show or hide Properties (PP)"),
                b("toggle_browser", "Project Browser", "Show or hide the Project Browser"),
            ] },
        ],
        more: "View Templates|Filters|Show Hidden Lines|Remove Hidden Lines|Cut Profile|Render|Render in Cloud|Render Gallery|Camera|Walkthrough|Callout|New Elevation Marker|Framing Elevation|Structural Plan|Area Plan|Plan Region|Scope Box|Duplicate with Detailing|Duplicate as Dependent|Sheet List|Note Block|View List|Graphical Column Schedule|Title Block|Revisions|Guide Grid|Matchline|View Reference|Tile Views|Canvas Theme|Displace Elements|Navigation Wheel",
    },
    Tab {
        name: "Manage",
        panels: &[
            SELECT,
            Panel { name: "Settings", btns: &[
                b("materials", "Materials", "Materials used by each type"),
                b("snaps", "Snaps", "Snap steps and object snaps"),
                b("project_info", "Project Information", "Name, number, client"),
                b("project_units", "Project Units", "Millimetres or feet and inches (UN)"),
                b("purge", "Purge Unused", "Remove types nothing uses"),
            ] },
            Panel { name: "Inquiry", btns: &[
                b("ids_of_selection", "IDs of Selection", "Show the ids of what is selected"),
                b("select_by_id", "Select by ID", "Select an element by its id"),
                b("warnings", "Warnings", "List problems in the model"),
            ] },
            Panel { name: "Help", btns: &[b("shortcuts", "Keyboard Shortcuts", "List the two-letter shortcuts (KS)")] },
        ],
        more: "Object Styles|Project Parameters|Shared Parameters|Global Parameters|Parameters Service|Transfer Project Standards|Line Styles|Line Weights|Line Patterns|Fill Patterns|Material Assets|Halftone / Underlay|Callout Tags|Elevation Tags|Section Tags|Temporary Dimensions|Detail Level Table|Assembly Code|Location|Coordinates (Acquire, Publish, Specify, Report)|Position (Relocate, Rotate True North, Mirror Project, Rotate Project North)|Design Options|Phases|Decal Types|Starting View|Selection Sets (Save, Load, Edit)|Macro Manager|Macro Security|Visual Programming|Script Player|Generative Design (Create Study, Explore Outcomes)|Browser Organization|Keynoting Settings|Options",
    },
    // Extra tools that come with the original as separate add-ins (seen in its install folder).
    Tab {
        name: "Add-Ins",
        panels: &[SELECT],
        more: "External Tools|Assistant (AI helper)|Batch Print|Transmit a Model|Model Browser|Convert 3D Sketch|Open in Visualisation App|Energy Analysis|Total Carbon Analysis|Route Analysis|Numbering|Space Naming|Host Finish Automation|Annotation Cleanup|Align Multiple Annotations",
    },
    Tab {
        name: "Modify",
        panels: &[
            SELECT,
            Panel { name: "Properties", btns: &[b("type_props", "Type Properties", "Sizes and material of the selected type")] },
            Panel { name: "Clipboard", btns: &[
                b("cut", "Cut", "Cut the selection (Ctrl+X)"),
                b("copy_clip", "Copy", "Copy the selection (Ctrl+C)"),
                b("paste", "Paste", "Paste next to the original (Ctrl+V)"),
                b("paste_same", "Paste Same Place", "Paste exactly where it was, on the current level"),
                b("match_type", "Match Type", "Click a source, then elements to change (MA)"),
            ] },
            Panel { name: "Modify", btns: &[
                b("align", "Align", "Click a reference line, then the element to line up (AL)"),
                b("offset", "Offset", "Click beside a wall or line to copy it at a distance (OF)"),
                b("mirror", "Mirror", "Draw the mirror line with two clicks (MM)"),
                b("move", "Move", "Two clicks: from and to (MV)"),
                b("copy", "Copy", "Two clicks: from and to (CO)"),
                b("rotate", "Rotate", "Two clicks around the centre, or type an angle (RO)"),
                b("trim", "Trim/Extend", "Click two walls or lines to make a corner (TR)"),
                b("split", "Split", "Click a wall or line to cut it in two (SL)"),
                b("array", "Array", "Two clicks give the spacing (AR)"),
                b("pin", "Pin", "Lock in place (PN)"),
                b("unpin", "Unpin", "Unlock (UP)"),
                b("delete", "Delete", "Delete the selection (DE)"),
            ] },
            Panel { name: "View", btns: &[
                b("hide_elem", "Hide Elements", "Hide the selection in this view (EH)"),
                b("hide_cat", "Hide Category", "Hide the selection's categories in this view (VH)"),
                b("isolate", "Isolate", "Temporarily show only the selection (HI)"),
                b("reset_hide", "Reset Temporary", "End temporary hide/isolate (HR)"),
                b("unhide_all", "Unhide All", "Show everything hidden in this view"),
            ] },
            Panel { name: "Measure", btns: &[b("measure", "Measure", "Click two points to measure")] },
            Panel { name: "Create", btns: &[b("create_similar", "Create Similar", "Place more of the selected kind (CS)")] },
            Panel { name: "Phasing", btns: &[b("demolish", "Demolish", "Mark the selection as demolished")] },
        ],
        more: "Scale|Trim/Extend Single Element|Trim/Extend Multiple Elements|Split with Gap|Mirror - Pick Axis|Join Geometry|Unjoin Geometry|Switch Join Order|Cut Geometry|Uncut Geometry|Wall Joins|Beam/Column Joins|Join/Unjoin Roof|Paint|Remove Paint|Split Face|Override Graphics by Element|Override by Category|Override by Filter|Linework|Create Group|Create Assembly|Create Parts|Measure Along Element|Paste Aligned to Selected Levels|Paste Aligned to Selected Views",
    },
];

/// Buttons that open a list of related tools (the small arrow under the button's name).
/// Each entry: the name shown, and the command it runs; an empty command means "in the
/// original, not built yet". The Component list was read from the original's open window;
/// the others follow the original's command names.
pub const DROPS: &[(&str, &[(&str, &str)])] = &[
    ("wall", &[("Wall: Architectural", "wall"), ("Wall: Structural", "struct_wall"), ("Wall: Curtain", "curtain_wall"), ("Wall by Face", ""), ("Wall: Sweep", ""), ("Wall: Reveal", "")]),
    ("struct_wall", &[("Wall: Structural", "struct_wall"), ("Wall: Architectural", "wall"), ("Wall by Face", ""), ("Wall: Sweep", ""), ("Wall: Reveal", "")]),
    ("component", &[("Place a Component", "component"), ("Model In-Place", "")]),
    ("column", &[("Column: Architectural", "column"), ("Structural Column", "struct_column")]),
    ("struct_column", &[("Structural Column", "struct_column"), ("Column: Architectural", "column")]),
    ("roof", &[("Roof by Footprint", "roof"), ("Roof by Extrusion", ""), ("Roof by Face", ""), ("Roof: Soffit", ""), ("Roof: Fascia", ""), ("Roof: Gutter", "")]),
    ("ceiling", &[("Sketch Ceiling", "ceiling"), ("Automatic Ceiling", "")]),
    ("floor", &[("Floor: Architectural", "floor"), ("Floor: Structural", "struct_floor"), ("Floor by Face", ""), ("Floor: Slab Edge", "")]),
    ("struct_floor", &[("Floor: Structural", "struct_floor"), ("Floor: Architectural", "floor"), ("Floor by Face", ""), ("Floor: Slab Edge", "")]),
    ("found_slab", &[("Structural Foundation: Slab", "found_slab"), ("Floor: Slab Edge", "")]),
    ("railing", &[("Sketch Path", "railing"), ("Place on Stair/Ramp", "")]),
    ("room", &[("Room", "room"), ("Room Separator", "room_sep")]),
    ("tag_room", &[("Tag Room", "tag_room"), ("Tag All Not Tagged", "tag_all")]),
    ("beam", &[("Beam", "beam"), ("Beam System", ""), ("Truss", "")]),
    ("duct", &[("Duct", "duct"), ("Duct Placeholder", ""), ("Flex Duct", "")]),
    ("pipe", &[("Pipe", "pipe"), ("Pipe Placeholder", ""), ("Parallel Pipes", ""), ("Flex Pipe", "")]),
    ("conduit", &[("Conduit", "conduit"), ("Parallel Conduits", "")]),
    ("dim_aligned", &[("Aligned", "dim_aligned"), ("Linear", "dim_linear"), ("Angular", "dim_angular"), ("Radial", ""), ("Diameter", ""), ("Arc Length", "")]),
    ("spot_elev", &[("Spot Elevation", "spot_elev"), ("Spot Coordinate", ""), ("Spot Slope", "")]),
    ("filled_region", &[("Filled Region", "filled_region"), ("Masking Region", "masking_region")]),
    ("text", &[("Text", "text"), ("Model Text", "model_text"), ("Check Spelling", ""), ("Find and Replace", "")]),
    ("tag", &[("Tag by Category", "tag"), ("Tag All Not Tagged", "tag_all"), ("Multi-Category Tag", ""), ("Material Tag", "")]),
    ("schedule", &[("Schedule/Quantities", "schedule"), ("Material Takeoff", "takeoff"), ("Sheet List", "sheet_list"), ("Graphical Column Schedule", ""), ("Note Block", ""), ("View List", "")]),
    ("view3d", &[("Default 3D View", "view3d"), ("Camera", ""), ("Walkthrough", "")]),
    ("plan_view", &[("Floor and Ceiling Plans", "plan_view"), ("Structural Plan", ""), ("Plan Region", ""), ("Area Plan", "")]),
    ("section", &[("Section", "section"), ("Callout", ""), ("Elevation", ""), ("Framing Elevation", "")]),
    ("dup_view", &[("Duplicate", "dup_view"), ("Duplicate with Detailing", ""), ("Duplicate as Dependent", "")]),
    ("new_sheet", &[("Sheet", "new_sheet"), ("Sheet List", "sheet_list"), ("Title Block", ""), ("Revisions", "")]),
    ("toposolid", &[("Sketch Ground", "toposolid"), ("Ground from Import", ""), ("Ground by Face", "")]),
    ("paste", &[("Paste from Clipboard", "paste"), ("Aligned to Same Place", "paste_same"), ("Aligned to Selected Levels", ""), ("Aligned to Selected Views", "")]),
    ("trim", &[("Trim/Extend to Corner", "trim"), ("Trim/Extend Single Element", ""), ("Trim/Extend Multiple Elements", "")]),
    ("split", &[("Split Element", "split"), ("Split with Gap", "")]),
    ("mirror", &[("Mirror - Draw Axis", "mirror"), ("Mirror - Pick Axis", "")]),
    ("measure", &[("Measure Between Two References", "measure"), ("Measure Along An Element", "")]),
    ("hide_elem", &[("Hide Elements", "hide_elem"), ("Hide Category", "hide_cat"), ("Hide by Filter", "")]),
    ("import_dxf", &[("Import DXF Lines", "import_dxf"), ("Import CAD (DWG, DGN, SAT, SKP)", ""), ("Import PDF", ""), ("Import Image", "")]),
];

/// The list of related tools behind a button, if it has one.
pub fn drops(id: &str) -> Option<&'static [(&'static str, &'static str)]> {
    DROPS.iter().find(|d| d.0 == id).map(|d| d.1)
}

/// Two-letter shortcuts (estimated: the original's own shortcut file was not found in the evidence).
pub const KEYS: &[(&str, &str)] = &[
    ("WA", "wall"), ("DR", "door"), ("WN", "window"), ("CM", "component"), ("CL", "struct_column"), ("RM", "room"), ("RT", "tag_room"),
    ("LL", "level"), ("GR", "grid"), ("RP", "ref_plane"), ("BM", "beam"), ("BR", "brace"), ("DT", "duct"), ("PI", "pipe"),
    ("CT", "cable_tray"), ("CN", "conduit"), ("TX", "text"), ("DI", "dim_aligned"), ("EL", "spot_elev"), ("DL", "detail_line"),
    ("TG", "tag"), ("MV", "move"), ("CO", "copy"), ("RO", "rotate"), ("MM", "mirror"), ("DM", "mirror"), ("AR", "array"), ("OF", "offset"),
    ("TR", "trim"), ("SL", "split"), ("AL", "align"), ("DE", "delete"), ("PN", "pin"), ("UP", "unpin"), ("MA", "match_type"),
    ("CS", "create_similar"), ("VG", "visibility"), ("VV", "visibility"), ("TL", "thin_lines"), ("ZF", "zoom_fit"), ("ZE", "zoom_fit"),
    ("ZA", "zoom_fit"), ("EH", "hide_elem"), ("VH", "hide_cat"), ("HH", "temp_hide"), ("HI", "isolate"), ("HR", "reset_hide"), ("UN", "project_units"),
    ("PP", "toggle_props"), ("KS", "shortcuts"),
];
