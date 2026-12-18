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
    /// Commands of the original that need an online service or an unpublished file format,
    /// separated by '|'.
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
                b("stair", "Stair", "Draw a straight stair run; risers are worked out from the level height. Stairs that turn are in the list below"),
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
        more: "",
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
                b("beam_system", "Beam System", "Draw an outline and fill it with evenly spaced beams"),
            ] },
            Panel { name: "Foundation", btns: &[
                b("found_isolated", "Isolated", "Place a footing"),
                b("found_wall", "Wall", "Draw a strip footing"),
                b("found_slab", "Slab", "Draw a foundation slab"),
            ] },
            Panel { name: "Datum", btns: &[LEVEL, GRID] },
        ],
        more: "",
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
        more: "",
    },
    Tab {
        name: "Steel",
        panels: &[SELECT, Panel { name: "Steel", btns: &[
            b("beam", "Beam", "Draw a beam (BM)"),
            b("struct_column", "Column", "Place a structural column (CL)"),
            b("brace", "Brace", "Draw a brace between two levels (BR)"),
        ] }],
        more: "",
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
                b("dev_fire", "Device", "Place a fire alarm, data, security or other device"),
            ] },
            Panel { name: "Check", btns: &[b("open_ends", "Show Disconnects", "Select ducts, pipes, trays and conduits with an end that meets nothing")] },
        ],
        more: "",
    },
    Tab {
        name: "Insert",
        panels: &[SELECT, Panel { name: "Import", btns: &[b("import_dxf", "Import DWG Lines", "Bring the lines of a DWG or DXF drawing into the current view"), b("import_image", "Import Image", "Bring a picture into the current view")] }],
        more: "Import SKP and DGN Version 8|Load from Online Library",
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
            Panel { name: "Text", btns: &[b("text", "Text", "Place a note (TX)"), b("find_replace", "Find/ Replace", "Find words in the notes and swap them (FR)")] },
            Panel { name: "Tag", btns: &[b("tag", "Tag by Category", "Click an element to tag it (TG)"), b("tag_all", "Tag All", "Tag every door, window and room in this view")] },
        ],
        more: "",
    },
    Tab {
        name: "Analyze",
        panels: &[
            SELECT,
            Panel { name: "Check", btns: &[b("warnings", "Review Warnings", "List problems in the model"), b("interference", "Interference Check", "Find elements that run into each other")] },
            Panel { name: "Reports", btns: &[b("schedule", "Schedule", "Make a table of elements"), b("takeoff", "Material Takeoff", "Total areas and volumes by material")] },
            Panel { name: "Route Analysis", btns: &[b("travel", "Path of Travel", "Find the shortest way on foot between two points, round walls and through doors")] },
        ],
        more: "",
    },
    Tab {
        name: "Massing & Site",
        panels: &[SELECT, Panel { name: "Model Site", btns: &[
            b("toposolid", "Ground", "Draw a ground outline"),
            b("property_line", "Property Line", "Draw a property line"),
            b("site_component", "Site Component", "Place a tree"),
            b("parking", "Parking", "Place a parking space"),
        ] }],
        more: "",
    },
    Tab {
        name: "Collaborate",
        panels: &[SELECT, Panel { name: "Coordinate", btns: &[b("interference", "Interference Check", "Find elements that run into each other"), b("warnings", "Review Warnings", "List problems in the model")] }],
        more: "",
    },
    Tab {
        name: "View",
        panels: &[
            SELECT,
            Panel { name: "Graphics", btns: &[b("templates", "View Templates", "Keep a view's scale, detail and style, and give them to other views"), b("visibility", "Visibility/ Graphics", "Choose which categories show in this view (VG)"), b("thin_lines", "Thin Lines", "Draw every line one pixel wide (TL)")] },
            Panel { name: "Create", btns: &[
                b("view3d", "3D View", "Open the 3D view"),
                b("section", "Section", "Draw a section line in a plan"),
                b("callout", "Callout", "Draw a box around a part to show it larger in a view of its own"),
                b("new_elevation", "Elevation", "Click where to stand and the direction to look in"),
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
        more: "Render in Cloud",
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
                b("start_view", "Starting View", "Open the project on the current view from now on (again: off)"),
            ] },
            Panel { name: "Inquiry", btns: &[
                b("ids_of_selection", "IDs of Selection", "Show the ids of what is selected"),
                b("select_by_id", "Select by ID", "Select an element by its id"),
                b("sel_sets", "Selection Sets", "Keep a selection under a name and choose it again later"),
                b("warnings", "Warnings", "List problems in the model"),
            ] },
            Panel { name: "Help", btns: &[b("shortcuts", "Keyboard Shortcuts", "List the two-letter shortcuts (KS)")] },
        ],
        more: "Parameters Service",
    },
    // Extra tools that come with the original as separate add-ins (seen in its install folder).
    Tab {
        name: "Add-Ins",
        panels: &[SELECT, Panel { name: "Assistant", btns: &[b("assistant", "Assistant", "Talk with an AI assistant that works in the project with you, using a key of your own")] }],
        more: "",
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
                b("scale", "Scale", "Make lines, walls, outlines and pictures larger or smaller (RE)"),
                b("pin", "Pin", "Lock in place (PN)"),
                b("delete", "Delete", "Delete the selection (DE)"),
            ] },
            Panel { name: "View", btns: &[
                b("hide_elem", "Hide Elements", "Hide the selection in this view (EH)"),
                b("isolate", "Isolate", "Temporarily show only the selection (HI)"),
                b("override", "Override Graphics", "Give the selection its own colours and line weight in this view"),
            ] },
            Panel { name: "Measure", btns: &[b("measure", "Measure", "Click two points to measure")] },
            Panel { name: "Create", btns: &[
                b("create_similar", "Create Similar", "Place more of the selected kind (CS)"),
                b("group", "Create Group", "Keep the selected elements together (GP)"),
            ] },
            Panel { name: "Phasing", btns: &[b("demolish", "Demolish", "Mark the selection as demolished")] },
        ],
        more: "",
    },
];

/// The tools that are lists on each tab rather than large buttons: tab, then subject, then the
/// name shown and the command it runs.
pub const TOOLS: &[(&str, &[(&str, &[(&str, &str)])])] = &[
    ("Architecture", &[
        ("Walls", &[("Wall by Face", "wall_face"), ("Wall Sweep", "wall_sweep"), ("Wall Reveal", "wall_reveal"), ("Curtain Wall by Face", "curtain_face"), ("Curtain Grid", "curtain_grid"), ("Mullion", "mullion"), ("Curtain System", "glass_roof")]),
        ("Roofs and Floors", &[("Gable End", "roof_gable"), ("Slope of One Side", "roof_side"), ("Roof by Extrusion", "roof_extrusion"), ("Roof by Face", "roof_face"), ("Roof Soffit", "soffit"), ("Fascia", "fascia"), ("Gutter", "gutter"), ("Floor by Face", "mass_floors"), ("Slab Edge", "slab_edge")]),
        ("Stairs and Railings", &[("Stair with Turns", "stair_turns"), ("Stair: U-Shape", "stair_u"), ("Curved or Spiral Stair", "stair_spiral"), ("Railing on Stair/Ramp", "stair_rails"), ("Railing Types", "rail_types"), ("Multistory Stairs", "multi_stairs"), ("Stair Path", "stair_path"), ("Tread and Riser Numbers", "treads")]),
        ("Openings", &[("Opening by Face", "open_face"), ("Wall Opening", "open_wall"), ("Vertical Opening", "open_vertical"), ("Dormer Opening", "open_dormer")]),
        ("Areas", &[("Area", "area"), ("Area Boundary", "area_line"), ("Area Tag", "area_tag"), ("Area Plan", "area_plan"), ("Colour Schemes", "color_schemes"), ("Model In-Place", "in_place")]),
        ("Work Plane", &[("Set Work Plane", "set_plane"), ("Show Work Plane", "show_plane"), ("Work Plane Viewer", "plane_viewer")]),
    ]),
    ("Structure", &[
        ("Framing", &[("Truss", "truss"), ("Member Check", "load_report")]),
        ("Analytical Model", &[("Analytical Member", "ana_member"), ("Analytical Link", "ana_link"), ("Analytical Panel", "ana_panel"), ("From the Building", "ana_auto")]),
        ("Loads", &[("Boundary Conditions", "support"), ("Point Load", "load_point"), ("Line Load", "load_line"), ("Area Load", "load_area"), ("Load Cases", "load_cases"), ("Load Combinations", "load_combos")]),
        ("Settings", &[("Structural Settings", "struct_settings")]),
    ]),
    ("Concrete", &[
        ("Reinforcement", &[("Rebar", "rebar"), ("Area Reinforcement", "area_rebar"), ("Path Reinforcement", "path_rebar"), ("Fabric Area", "fabric_area"), ("Fabric Sheet", "fabric_sheet"), ("Free Form Rebar", "free_rebar"), ("Rebar Coupler", "coupler"), ("Rebar Cover", "rebar_cover")]),
        ("Lists and Settings", &[("Bar List", "bar_list"), ("Cover Settings", "cover_settings"), ("Reinforcement Settings", "rebar_settings")]),
        ("Precast", &[("Precast Split", "precast_split"), ("Precast Mounting Parts", "precast_mount"), ("Precast Shop Drawings", "precast_shop")]),
    ]),
    ("Steel", &[
        ("Connections", &[("Structural Connection", "connection"), ("Steel Plate", "steel_plate"), ("Bolts", "steel_bolts"), ("Anchors", "steel_anchors"), ("Holes", "steel_holes"), ("Shear Studs", "steel_studs"), ("Welds", "steel_welds"), ("Connection Settings", "conn_settings")]),
        ("Cuts", &[("Corner Cut", "corner_cut"), ("Cope", "cope"), ("Miter", "miter"), ("Shorten", "shorten"), ("Contour Cut", "contour_cut"), ("Saw Cut", "saw_cut"), ("Cut Through", "cut_through"), ("Cut By", "cut_by")]),
    ]),
    ("Systems", &[
        ("Ducts", &[("Duct Placeholder", "duct_placeholder"), ("Duct Fitting", "duct_fit"), ("Duct Accessory", "duct_acc"), ("Flex Duct", "flex_duct"), ("Convert to Flex Duct", "convert_flex"), ("Fabrication Part", "fabrication"), ("Multi-Point Routing", "multi_route")]),
        ("Pipes", &[("Pipe Placeholder", "pipe_placeholder"), ("Pipe Fitting", "duct_fit"), ("Pipe Accessory", "duct_acc"), ("Flex Pipe", "flex_pipe"), ("Plumbing Equipment", "plumbing_equipment")]),
        ("Wires and Trays", &[("Wire (Arc, Spline, Chamfered)", "wire"), ("Cable Tray Fitting", "duct_fit"), ("Conduit Fitting", "duct_fit"), ("Panel Schedules", "panel_schedules")]),
        ("Spaces and Zones", &[("Space", "space"), ("Space Separator", "space_sep"), ("Space Tag", "space_tag"), ("Zone", "zone")]),
        ("Sizing", &[("Sizing Calculator", "sizing"), ("Apply Sizes", "apply_sizes"), ("Pressure Loss Reports", "pressure_loss"), ("Duct Legend", "legend_ducts"), ("Pipe Legend", "legend_pipes"), ("Flow Arrows", "flow_arrows")]),
        ("Checks", &[("System Browser", "system_browser"), ("Check Duct Systems", "check_ducts"), ("Check Pipe Systems", "check_pipes"), ("Check Circuits", "check_circuits"), ("Schematic Modeler", "schematic")]),
        ("Settings", &[("Mechanical Settings", "mech_settings"), ("Electrical Settings", "elec_settings"), ("Load Classifications", "load_class"), ("Demand Factors", "demand_factors")]),
    ]),
    ("Insert", &[
        ("Link", &[("Link Building Model", "link_model"), ("Link IFC", "link_ifc"), ("Link CAD", "link_cad"), ("Link Topography", "link_topo"), ("Link PDF", "link_pdf"), ("Link DWF", "link_dwf"), ("Link Image", "link_image"), ("Coordination Model", "coord_model"), ("Point Cloud", "point_cloud"), ("Manage Links", "manage_links")]),
        ("Bring In", &[("Import Drawing or 3D Shape (DWG, SAT, FBX ...)", "import_cad"), ("Import PDF", "import_pdf"), ("Import gbXML", "import_gbxml"), ("Import Line Weights", "import_weights"), ("Manage Images", "manage_images")]),
        ("Load From Files", &[("Make or Edit a Family", "families"), ("Load Component File", "load_component"), ("Load as Group", "load_group"), ("Insert Views from File", "insert_views"), ("Insert 2D Elements from File", "insert_2d")]),
        ("Decals", &[("Decal", "decal"), ("Decal Types", "decal_types")]),
    ]),
    ("Annotate", &[
        ("Dimensions", &[("Radial Dimension", "dim_radial"), ("Diameter Dimension", "dim_diameter"), ("Arc Length Dimension", "dim_arc"), ("Alignment Station", "station"), ("Dimension Types", "dim_types"), ("Arrowheads", "arrowheads")]),
        ("Details", &[("Detail Component", "detail_item"), ("Repeating Detail", "repeat_detail"), ("Insulation", "insulation"), ("Detail Group", "detail_group"), ("Symbol", "symbol"), ("Check Spelling", "check_spelling")]),
        ("Tags", &[("Tag by Example", "tag_example"), ("Beam Annotations", "beam_note"), ("Span Direction", "span_dir"), ("Stair Path", "stair_path"), ("View Reference", "view_ref"), ("Loaded Tags and Symbols", "loaded_tags")]),
        ("Keynotes", &[("Element Keynote", "keynote_elem"), ("Material Keynote", "keynote_mat"), ("User Keynote", "keynote_user"), ("Keynote Legend", "legend_keynotes"), ("Keynote List", "keynotes")]),
        ("Legends and Bars", &[("Colour Fill Legend", "legend_fill"), ("Rebar Bending Detail", "bending"), ("Multi-Rebar Annotation", "multi_rebar")]),
    ]),
    ("Analyze", &[
        ("Energy", &[("Energy Model", "energy_model"), ("Energy Settings", "energy_settings"), ("Heating and Cooling Loads", "heating_cooling"), ("Systems Analysis", "systems_analysis"), ("Loads Reports", "loads_report"), ("Manage Scenarios", "scenarios"), ("Building and Space Type Settings", "space_types"), ("Area and Volume Computations", "area_volume"), ("Export gbXML", "export_gbxml")]),
        ("Sun and Wind", &[("Solar Study", "solar_study"), ("Sun Settings", "sun_settings"), ("Daylight Potential", "daylight"), ("Wind Estimate", "wind_estimate"), ("Wind Simulation", "wind_simulation"), ("Micro Climate", "micro_climate"), ("Analysis Display Styles", "display_styles")]),
        ("People and Space", &[("Multiple Paths", "multiple_paths"), ("Reveal Obstacles", "reveal_obstacles"), ("One-Way Indicator", "one_way"), ("People Content", "people_content"), ("Spatial Grid", "spatial_grid")]),
        ("Structure", &[("Analytical Automation", "ana_auto"), ("Member Check", "load_report")]),
    ]),
    ("Massing & Site", &[
        ("Masses", &[("In-Place Mass", "mass_inplace"), ("Place Mass", "place_mass"), ("Show Mass", "show_mass"), ("Mass Floors", "mass_floors")]),
        ("Model by Face", &[("Curtain System by Face", "glass_face"), ("Roof by Face", "roof_face"), ("Wall by Face", "wall_face"), ("Floor by Face", "mass_floors")]),
        ("Ground", &[("Ground from Import", "ground_import"), ("Ground by Face", "ground_face"), ("Ground Point", "ground_point"), ("Graded Region", "graded"), ("Sub-Divide Ground", "subdivide"), ("Label Contours", "label_contours"), ("Smooth Shading", "smooth_ground"), ("Site Settings", "site_settings")]),
        ("Property", &[("Property Line Data", "property_data")]),
    ]),
    ("Collaborate", &[
        ("Work Together", &[("Collaborate (Worksharing)", "worksharing"), ("Synchronize with Central", "sync"), ("Reload Latest", "reload_latest"), ("Relinquish All Mine", "relinquish"), ("Worksets", "worksets"), ("Gray Inactive Worksets", "gray_worksets")]),
        ("Central Project", &[("Show History", "history"), ("Restore Backup", "restore_backup"), ("Repair Central Model", "repair_central"), ("Editing Requests", "edit_requests"), ("Worksharing Monitor", "ws_monitor")]),
        ("Other Projects", &[("Copy/Monitor", "copy_monitor"), ("Coordination Review", "coord_review"), ("Coordination Settings", "coord_settings"), ("Reconcile Hosting", "reconcile")]),
        ("Share", &[("Shared Views", "shared_views"), ("Issues", "issues")]),
        ("Cloud and Shared Folders", &[("Collaborate in Cloud", "cloud_share"), ("Manage Cloud Models", "cloud_models"), ("Publish", "publish"), ("Publish Settings", "publish_settings")]),
    ]),
    ("View", &[
        ("Graphics", &[("Filters", "filters"), ("Show Hidden Lines", "show_hidden"), ("Remove Hidden Lines", "unshow_hidden"), ("Cut Profile", "cut_profile"), ("Displace Elements", "displace"), ("Extras of This View", "view_extras")]),
        ("Pictures", &[("Render", "render"), ("Render Gallery", "gallery"), ("Camera", "camera"), ("Walkthrough", "walkthrough")]),
        ("More Views", &[("Framing Elevation", "framing_elev"), ("Area Plan", "area_plan"), ("Plan Region", "plan_region"), ("Scope Box", "scope_box"), ("Duplicate as Dependent", "dependent"), ("Note Block", "note_block"), ("Graphical Column Schedule", "column_schedule")]),
        ("Sheets", &[("Title Block", "title_block"), ("Revisions", "revisions"), ("Guide Grid", "guide_grid"), ("Matchline", "matchline"), ("View Reference", "view_ref")]),
        ("Window", &[("Tile Views", "tile_views"), ("Theme: Same as the System", "theme_system"), ("Theme: Light", "theme_light"), ("Theme: Dark", "theme_dark"), ("Canvas Theme", "canvas_theme"), ("Navigation Wheel", "nav_wheel")]),
    ]),
    ("Manage", &[
        ("Styles", &[("Object Styles", "object_styles"), ("Line Styles", "line_styles"), ("Line Weights", "line_weights"), ("Line Patterns", "line_patterns"), ("Fill Patterns", "fill_patterns"), ("Material Assets", "material_assets"), ("Halftone / Underlay", "halftone"), ("Detail Level Table", "detail_table"), ("Decal Types", "decal_types")]),
        ("Tags and Marks", &[("Callout Tags", "callout_tags"), ("Elevation Tags", "elevation_tags"), ("Section Tags", "section_tags"), ("Temporary Dimensions", "temp_dims"), ("Keynoting Settings", "keynotes"), ("Keynotes by Type", "keynote_types"), ("Assembly Code", "assembly_code")]),
        ("Parameters", &[("Project Parameters", "project_params"), ("Shared Parameters", "shared_params"), ("Global Parameters", "global_params"), ("Transfer Project Standards", "transfer_standards"), ("Browser Organization", "browser_org")]),
        ("Place and Phases", &[("Location", "location"), ("Coordinates (Acquire, Publish, Specify, Report)", "coordinates"), ("Position (Relocate, Rotate True North, Mirror Project, Rotate Project North)", "position"), ("Design Options", "design_options"), ("Phases", "phases")]),
        ("Macros and Scripts", &[("AI Assistant", "ai_assistant"), ("Macro Manager", "macro_manager"), ("Macro Security", "macro_security"), ("Visual Programming", "visual_prog"), ("Script Player", "script_player"), ("Create Study", "gen_study"), ("Explore Outcomes", "gen_outcomes")]),
        ("Program", &[("Options", "options")]),
    ]),
    ("Add-Ins", &[
        ("Tools", &[("External Tools", "external_tools"), ("Command Finder", "helper"), ("Model Browser", "model_browser"), ("Open in Visualisation App", "open_viewer"), ("Transmit a Model", "transmit"), ("Batch Print", "batch_print")]),
        ("Analysis", &[("Energy Analysis", "energy_model"), ("Total Carbon Analysis", "carbon"), ("Route Analysis", "route_analysis")]),
        ("Helpers", &[("Numbering", "numbering"), ("Space Naming", "space_naming"), ("Host Finish Automation", "host_finish"), ("Convert 3D Sketch", "convert_sketch")]),
        ("Notes", &[("Annotation Cleanup", "anno_cleanup"), ("Align Multiple Annotations", "align_notes")]),
    ]),
    ("Modify", &[
        ("Geometry", &[("Join Geometry", "join_geom"), ("Unjoin Geometry", "unjoin_geom"), ("Switch Join Order", "switch_join"), ("Cut Geometry", "cut_geom"), ("Uncut Geometry", "uncut_geom"), ("Wall Joins", "wall_joins"), ("Beam/Column Joins", "beam_joins"), ("Join/Unjoin Roof", "join_roof")]),
        ("Surfaces", &[("Paint", "paint"), ("Remove Paint", "unpaint"), ("Split Face", "split_face"), ("Linework", "linework"), ("Override by Filter", "filters")]),
        ("Assemblies", &[("Create Assembly", "assembly"), ("Create Parts", "parts")]),
    ]),
];

/// Buttons that open a list of related tools (the small arrow under the button's name).
/// Each entry: the name shown, and the command it runs; (an
/// empty command would mean "not built"). The Component list was read from the original's open window;
/// the others follow the original's command names.
pub const DROPS: &[(&str, &[(&str, &str)])] = &[
    ("wall", &[("Wall: Architectural", "wall"), ("Wall: Structural", "struct_wall"), ("Wall: Curtain", "curtain_wall"), ("Wall by Face", "wall_face"), ("Wall: Sweep", "wall_sweep"), ("Wall: Reveal", "wall_reveal")]),
    ("struct_wall", &[("Wall: Structural", "struct_wall"), ("Wall: Architectural", "wall"), ("Wall by Face", "wall_face"), ("Wall: Sweep", "wall_sweep"), ("Wall: Reveal", "wall_reveal")]),
    ("component", &[("Place a Component", "component"), ("Model In-Place", "in_place"), ("Make or Edit a Family", "families")]),
    ("column", &[("Column: Architectural", "column"), ("Structural Column", "struct_column")]),
    ("struct_column", &[("Structural Column", "struct_column"), ("Column: Architectural", "column")]),
    ("stair", &[("Straight Run", "stair"), ("Stair with Turns", "stair_turns"), ("U-Shape", "stair_u"), ("Curved or Spiral", "stair_spiral"), ("Railing on Stair", "stair_rails"), ("Multistory Stairs", "multi_stairs")]),
    ("roof", &[("Roof by Footprint", "roof"), ("Gable End", "roof_gable"), ("Slope of One Side", "roof_side"), ("Roof by Extrusion", "roof_extrusion"), ("Roof by Face", "roof_face"), ("Roof: Soffit", "soffit"), ("Roof: Fascia", "fascia"), ("Roof: Gutter", "gutter")]),
    ("ceiling", &[("Sketch Ceiling", "ceiling"), ("Automatic Ceiling", "auto_ceiling")]),
    ("floor", &[("Floor: Architectural", "floor"), ("Floor: Structural", "struct_floor"), ("Floor by Face", "mass_floors"), ("Floor: Slab Edge", "slab_edge")]),
    ("struct_floor", &[("Floor: Structural", "struct_floor"), ("Floor: Architectural", "floor"), ("Floor by Face", "mass_floors"), ("Floor: Slab Edge", "slab_edge")]),
    ("found_slab", &[("Structural Foundation: Slab", "found_slab"), ("Floor: Slab Edge", "slab_edge")]),
    ("railing", &[("Sketch Path", "railing"), ("Place on Stair/Ramp", "stair_rails"), ("Railing Types ...", "rail_types")]),
    ("grid", &[("Straight Grid Line", "grid"), ("Curved Grid Line", "grid_arc")]),
    ("room", &[("Room", "room"), ("Room Separator", "room_sep")]),
    ("tag_room", &[("Tag Room", "tag_room"), ("Tag All Not Tagged", "tag_all")]),
    ("beam", &[("Beam", "beam"), ("Beam System", "beam_system"), ("Truss", "truss")]),
    ("duct", &[("Duct", "duct"), ("Duct Placeholder", "duct_placeholder"), ("Flex Duct", "flex_duct")]),
    ("pipe", &[("Pipe", "pipe"), ("Pipe Placeholder", "pipe_placeholder"), ("Parallel Pipes", "parallel_runs"), ("Flex Pipe", "flex_pipe")]),
    ("conduit", &[("Conduit", "conduit"), ("Parallel Conduits", "parallel_runs")]),
    ("dev_fire", &[("Communication", "dev_comm"), ("Data", "dev_data"), ("Fire Alarm", "dev_fire"), ("Lighting", "dev_light"), ("Nurse Call", "dev_nurse"), ("Security", "dev_security"), ("Telephone", "dev_phone"), ("Mechanical Control", "dev_control")]),
    ("dim_aligned", &[("Aligned", "dim_aligned"), ("Linear", "dim_linear"), ("Angular", "dim_angular"), ("Radial", "dim_radial"), ("Diameter", "dim_diameter"), ("Arc Length", "dim_arc"), ("Equal Spacing", "dim_equal")]),
    ("spot_elev", &[("Spot Elevation", "spot_elev"), ("Spot Coordinate", "spot_coord"), ("Spot Slope", "spot_slope")]),
    ("filled_region", &[("Filled Region", "filled_region"), ("Masking Region", "masking_region")]),
    ("text", &[("Text", "text"), ("Model Text", "model_text"), ("Check Spelling", "check_spelling"), ("Find and Replace", "find_replace")]),
    ("tag", &[("Tag by Category", "tag"), ("Tag All Not Tagged", "tag_all"), ("Multi-Category Tag", "tag"), ("Material Tag", "material_tag")]),
    ("schedule", &[("Schedule/Quantities", "schedule"), ("Material Takeoff", "takeoff"), ("Sheet List", "sheet_list"), ("Graphical Column Schedule", "column_schedule"), ("Note Block", "note_block"), ("View List", "view_list")]),
    ("view3d", &[("Default 3D View", "view3d"), ("Camera", "camera"), ("Walkthrough", "walkthrough")]),
    ("plan_view", &[("Floor and Ceiling Plans", "plan_view"), ("Structural Plan", "struct_plan"), ("Plan Region", "plan_region"), ("Area Plan", "area_plan")]),
    ("section", &[("Section", "section"), ("Callout", "callout"), ("Elevation", "new_elevation"), ("Framing Elevation", "framing_elev")]),
    ("dup_view", &[("Duplicate", "dup_view"), ("Duplicate with Detailing", "dup_detail"), ("Duplicate as Dependent", "dependent")]),
    ("new_sheet", &[("Sheet", "new_sheet"), ("Sheet List", "sheet_list"), ("Title Block", "title_block"), ("Revisions", "revisions")]),
    ("toposolid", &[("Sketch Ground", "toposolid"), ("Ground from Import", "ground_import"), ("Ground by Face", "ground_face")]),
    ("paste", &[("Paste from Clipboard", "paste"), ("Aligned to Same Place", "paste_same"), ("Aligned to Selected Levels", "paste_levels"), ("Aligned to Selected Views", "paste_views")]),
    ("trim", &[("Trim/Extend to Corner", "trim"), ("Trim/Extend Single Element", "trim_one"), ("Trim/Extend Multiple Elements", "trim_many")]),
    ("split", &[("Split Element", "split"), ("Split with Gap", "split_gap")]),
    ("mirror", &[("Mirror - Draw Axis", "mirror"), ("Mirror - Pick Axis", "mirror_pick")]),
    ("measure", &[("Measure Between Two References", "measure"), ("Measure Along An Element", "measure_along")]),
    ("hide_elem", &[("Hide Elements", "hide_elem"), ("Hide Category", "hide_cat"), ("Hide by Filter", "filters"), ("Unhide All", "unhide_all")]),
    ("isolate", &[("Isolate Element", "isolate"), ("Hide Element for Now", "temp_hide"), ("Reset Temporary Hide/Isolate", "reset_hide")]),
    ("pin", &[("Pin", "pin"), ("Unpin", "unpin")]),
    ("group", &[("Create Group", "group"), ("Ungroup", "ungroup")]),
    ("import_dxf", &[("Import DWG or DXF Lines", "import_dxf"), ("Import Drawing or 3D Shape (DWG, SAT, FBX ...)", "import_cad"), ("Import PDF", "import_pdf"), ("Import Image", "import_image")]),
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
    ("PP", "toggle_props"), ("KS", "shortcuts"), ("RE", "scale"), ("GP", "group"), ("UG", "ungroup"), ("FR", "find_replace"),
];
