//! The tabs of tools along the top: what is built, and what the original also offers that is not built yet.
//!
//! Each tab follows the original's own panels, panel names and order of buttons, as read from
//! pictures of its open window (2027 version, window 1920 wide). Buttons of the original that
//! BIMCraft has no command for are left out, and named in the tab's `more`. Commands BIMCraft has
//! that the original does not show on its tab are in the lists behind a button (`DROPS`) or in
//! the list that opens below a panel's name (`Panel::down`).

/// How a button is drawn: large with its name under it, small with its name beside it (three to
/// a column), or small with only its picture (three to a column, the name shows on hover).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Big,
    Small,
    Icon,
}
pub struct Btn {
    pub id: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    pub size: Size,
}
pub struct Panel {
    pub name: &'static str,
    pub btns: &'static [Btn],
    /// More tools in a list that opens below the panel's name (the small arrow beside the name).
    pub down: &'static [(&'static str, &'static str)],
}
pub struct Tab {
    pub name: &'static str,
    pub panels: &'static [Panel],
    /// Buttons of the original that are not built here, separated by '|'.
    pub more: &'static str,
}
const fn b(id: &'static str, label: &'static str, tip: &'static str) -> Btn {
    Btn { id, label, tip, size: Size::Big }
}
const fn s(id: &'static str, label: &'static str, tip: &'static str) -> Btn {
    Btn { id, label, tip, size: Size::Small }
}
const fn i(id: &'static str, label: &'static str, tip: &'static str) -> Btn {
    Btn { id, label, tip, size: Size::Icon }
}
const fn p(name: &'static str, btns: &'static [Btn]) -> Panel {
    Panel { name, btns, down: &[] }
}
const fn pd(name: &'static str, btns: &'static [Btn], down: &'static [(&'static str, &'static str)]) -> Panel {
    Panel { name, btns, down }
}

/// The first panel of every tab in the original.
const SELECT: Panel = p("Select", &[b("modify", "Modify", "Select and edit (Esc)")]);
const LEVEL: Btn = b("level", "Level", "Add a level: click a height in an elevation or section (LL)");
const GRID: Btn = b("grid", "Grid", "Draw a grid line in a plan (GR)");
const DATUM: Panel = p("Datum", &[LEVEL, GRID]);
const OPENING: Panel = p("Opening", &[
    b("open_face", "By Face", "Cut an opening square to a face of a roof, floor or ceiling"),
    b("shaft", "Shaft", "Draw a shaft opening outline"),
    b("open_wall", "Wall", "Draw a rectangular opening in a wall"),
    b("open_vertical", "Vertical", "Cut an opening straight down through a roof, floor or ceiling"),
    b("open_dormer", "Dormer", "Cut a roof where a dormer meets it"),
]);
const SET_PLANE: Btn = b("set_plane", "Set", "Choose the plane that drawing works on");
const WORK_PLANE: Panel = p("Work Plane", &[
    SET_PLANE,
    b("show_plane", "Show", "Show or hide the work plane"),
    b("ref_plane", "Ref Plane", "Draw a reference plane (RP)"),
    b("plane_viewer", "Viewer", "Look at the work plane in a view of its own"),
]);
const MODEL_GROUP: Btn = b("group", "Model Group", "Keep the selected elements together (GP); the list loads a group from a file");
const COMPONENT: Btn = b("component", "Component", "Place furniture (CM)");
const CONNECTION: Panel = pd("Connection", &[b("connection", "Connection", "Join steel members with a connection")], &[("Connection Settings", "conn_settings")]);

pub const TABS: &[Tab] = &[
    Tab {
        name: "Architecture",
        panels: &[
            SELECT,
            p("Build", &[
                b("wall", "Wall", "Draw walls: click start and end (WA)"),
                b("door", "Door", "Place a door in a wall (DR)"),
                b("window", "Window", "Place a window in a wall (WN)"),
                COMPONENT,
                b("column", "Column", "Place an architectural column"),
                b("roof", "Roof", "Draw a roof outline; all edges slope"),
                b("ceiling", "Ceiling", "Draw a ceiling outline"),
                b("floor", "Floor", "Draw a floor outline"),
                b("glass_roof", "Curtain System", "Cover a face with glass panels"),
                b("curtain_grid", "Curtain Grid", "Divide a curtain wall with a grid line"),
                b("mullion", "Mullion", "Add mullions along curtain grid lines"),
            ]),
            p("Circulation", &[
                b("railing", "Railing", "Draw a railing path"),
                b("ramp", "Ramp", "Draw a ramp from bottom to top"),
                b("stair", "Stair", "Draw a straight stair run; risers are worked out from the level height. Stairs that turn are in the list below"),
            ]),
            p("Model", &[b("model_text", "Model Text", "Place 3D text"), b("model_line", "Model Line", "Draw a line that shows in every view"), MODEL_GROUP]),
            pd("Room & Area", &[
                b("room", "Room", "Click inside closed walls to add a room (RM)"),
                b("room_sep", "Room Separator", "Draw a line that divides rooms"),
                b("tag_room", "Tag Room", "Click a room to tag it (RT)"),
                b("area", "Area", "Click inside area boundaries in an area plan to add an area"),
                b("area_line", "Area Boundary", "Draw a line that bounds areas in an area plan"),
                b("area_tag", "Tag Area", "Click an area to tag it"),
            ], &[("Area and Volume Computations", "area_volume"), ("Colour Schemes", "color_schemes"), ("Area Plan", "area_plan")]),
            OPENING,
            DATUM,
            WORK_PLANE,
        ],
        more: "",
    },
    Tab {
        name: "Structure",
        panels: &[
            SELECT,
            pd("Structure", &[
                b("beam", "Beam", "Draw a beam (BM)"),
                b("struct_wall", "Wall", "Draw structural walls"),
                b("struct_column", "Column", "Place a structural column (CL)"),
                b("struct_floor", "Floor", "Draw a structural floor"),
                b("truss", "Truss", "Draw a truss between two points"),
                b("brace", "Brace", "Draw a brace between two levels (BR)"),
                b("beam_system", "Beam System", "Draw an outline and fill it with evenly spaced beams"),
            ], &[("Member Check", "load_report"), ("Structural Settings", "struct_settings")]),
            CONNECTION,
            p("Foundation", &[
                b("found_isolated", "Isolated", "Place a footing"),
                b("found_wall", "Wall", "Draw a strip footing"),
                b("found_slab", "Slab", "Draw a foundation slab"),
            ]),
            p("Model", &[COMPONENT, b("model_text", "Model Text", "Place 3D text"), b("model_line", "Model Line", "Draw a line that shows in every view"), MODEL_GROUP]),
            OPENING,
            DATUM,
            WORK_PLANE,
        ],
        more: "Connection Automation",
    },
    Tab {
        name: "Concrete",
        panels: &[
            SELECT,
            pd("Reinforcement", &[
                b("rebar", "Rebar", "Place reinforcing bars in a concrete element"),
                b("path_rebar", "Path", "Draw a path of bars along an edge"),
                b("area_rebar", "Area", "Draw an outline filled with bars"),
                b("fabric_area", "Fabric Area", "Draw an outline filled with mesh"),
                b("fabric_sheet", "Fabric Sheet", "Place one sheet of mesh"),
                b("rebar_cover", "Cover", "Set the concrete cover of faces"),
            ], &[("Free Form Rebar", "free_rebar"), ("Rebar Coupler", "coupler"), ("Bar List", "bar_list")]),
            p("Settings", &[b("cover_settings", "Cover Settings", "The cover distances to choose from"), b("rebar_settings", "Reinforcement Settings", "How bars are drawn and counted")]),
            p("Precast Detailing", &[
                b("precast_split", "Split", "Cut a precast wall or floor into pieces"),
                b("precast_mount", "Mounting Parts", "Place lifting and fixing parts"),
                b("precast_shop", "Shop Drawings", "Make a sheet for each precast piece"),
            ]),
            WORK_PLANE,
        ],
        more: "Morphed|Precast Reinforcement|Custom Fabric Sheet|CAM Export|Precast Configuration|CFS Config",
    },
    Tab {
        name: "Steel",
        panels: &[
            SELECT,
            CONNECTION,
            p("Fabrication Elements", &[
                b("steel_plate", "Plate", "Draw a steel plate"),
                b("steel_bolts", "Bolts", "Bolt plates and members together; the list has anchors, holes and shear studs"),
                b("steel_welds", "Welds", "Weld parts together"),
            ]),
            p("Modifiers", &[
                b("corner_cut", "Corner Cut", "Cut a corner off a plate"),
                b("cope_skewed", "Cope Skewed", "Cope the end of a beam with its inner edge at an angle"),
                b("shorten", "Shorten", "Shorten the end of a member"),
                b("contour_cut", "Contour Cut", "Cut a plate along a drawn outline"),
            ]),
            p("Parametric Cuts", &[
                b("cope", "Cope", "Cut one member around another"),
                b("miter", "Miter", "Cut two members to meet at an angle"),
                b("cut_through", "Cut Through", "Cut a hole for one member through another"),
                b("cut_by", "Cut By", "Cut a member by the shape of another"),
            ]),
            WORK_PLANE,
        ],
        more: "Connection Automation",
    },
    Tab {
        name: "Systems",
        panels: &[
            SELECT,
            pd("HVAC", &[
                b("duct", "Duct", "Draw a duct (DT)"),
                b("duct_placeholder", "Duct Placeholder", "Draw a duct as a single line"),
                s("duct_fit", "Duct Fitting", "Place an elbow, tee or other fitting"),
                s("duct_acc", "Duct Accessory", "Place a damper or other accessory"),
                s("convert_flex", "Convert to Flex Duct", "Change the end of a duct to flex duct"),
                b("flex_duct", "Flex Duct", "Draw a flexible duct"),
                b("air_terminal", "Air Terminal", "Place a diffuser"),
            ], &[("Sizing Calculator", "sizing"), ("Apply Sizes", "apply_sizes"), ("Flow Arrows", "flow_arrows")]),
            p("Fabrication", &[b("fabrication", "Fabrication Part", "Place a fabrication part"), b("multi_route", "Multi-Point Routing", "Route a run through several points")]),
            p("MEP Detailing", &[b("duct_stiffener", "MEP Fabrication Ductwork Stiffener", "Put stiffener rings along a section of fabrication ductwork")]),
            p("Piping Diagrams", &[b("schematic", "Piping Diagram", "Draw a system as a diagram and build it in the model")]),
            p("Mechanical", &[b("mech_equipment", "Mechanical Equipment", "Place a unit"), b("dev_control", "Mechanical Control Device", "Place a thermostat or other control")]),
            p("Plumbing & Piping", &[
                b("pipe", "Pipe", "Draw a pipe (PI)"),
                b("pipe_placeholder", "Pipe Placeholder", "Draw a pipe as a single line"),
                b("parallel_runs", "Parallel Pipes", "Copy pipes or conduits side by side"),
                i("duct_fit", "Pipe Fitting", "Place an elbow, tee or other fitting"),
                i("duct_acc", "Pipe Accessory", "Place a valve or other accessory"),
                i("flex_pipe", "Flex Pipe", "Draw a flexible pipe"),
                b("plumbing_equipment", "Plumbing Equipment", "Place a water heater or other equipment"),
                b("plumbing_fixture", "Plumbing Fixture", "Place a sink, toilet or bath"),
                b("sprinkler", "Sprinkler", "Place a sprinkler"),
            ]),
            p("Electrical", &[
                b("wire", "Wire", "Draw a wire between devices"),
                b("cable_tray", "Cable Tray", "Draw a cable tray (CT)"),
                b("conduit", "Conduit", "Draw a conduit (CN)"),
                b("parallel_runs", "Parallel Conduits", "Copy conduits or pipes side by side"),
                i("duct_fit", "Cable Tray Fitting", "Place a cable tray fitting"),
                i("duct_fit", "Conduit Fitting", "Place a conduit fitting"),
                b("elec_equipment", "Electrical Equipment", "Place a panel"),
                b("dev_fire", "Device", "Place a fire alarm, data, security or other device"),
                b("light_fixture", "Lighting Fixture", "Place a light"),
            ]),
            p("Model", &[COMPONENT]),
            p("Work Plane", &[
                SET_PLANE,
                i("show_plane", "Show Work Plane", "Show or hide the work plane"),
                i("ref_plane", "Ref Plane", "Draw a reference plane (RP)"),
                i("plane_viewer", "Work Plane Viewer", "Look at the work plane in a view of its own"),
            ]),
        ],
        more: "",
    },
    Tab {
        name: "Insert",
        panels: &[
            SELECT,
            p("Manage", &[b("manage_links", "Manage Links", "Reload, unload or remove linked files")]),
            p("Link", &[
                b("link_model", "Link Model", "Show another building project in this one"),
                b("link_ifc", "Link IFC", "Show an IFC building model in this one"),
                b("link_cad", "Link CAD", "Show a DWG or DGN drawing that follows changes to its file"),
                b("link_topo", "Link Topography", "Show ground from a file"),
                b("link_dwf", "DWF Markup", "Show the notes of a DWF file on its sheets"),
                b("decal", "Decal", "Place a picture on a face"),
                b("point_cloud", "Point Cloud", "Show the points of a scan"),
                b("coord_model", "Coordination Model", "Show a model from another program for checking"),
                b("link_pdf", "Link PDF", "Show a page of a PDF that follows changes to its file"),
                b("link_image", "Link Image", "Show a picture that follows changes to its file"),
            ]),
            pd("Import", &[
                b("import_cad", "Import CAD", "Bring a drawing or 3D shape (DWG, DGN, SAT, FBX ...) into the project"),
                b("import_gbxml", "Import gbXML", "Bring rooms in from a gbXML file"),
                b("import_pdf", "Import PDF", "Bring the lines of a PDF into the current view"),
                b("import_image", "Import Image", "Bring a picture into the current view"),
            ], &[("Import DWG or DXF Lines", "import_dxf"), ("Import Line Weights", "import_weights"), ("Manage Images", "manage_images")]),
            p("Load from Library", &[
                b("load_component", "Load Family", "Load a component from a file"),
                b("load_group", "Load as Group", "Load a project file as a group"),
                b("insert_views", "Insert from File", "Bring views or 2D elements from another project"),
            ]),
        ],
        more: "Extended Properties|Load from Online Library",
    },
    Tab {
        name: "Annotate",
        panels: &[
            SELECT,
            pd("Dimension", &[
                b("dim_aligned", "Aligned", "Dimension between two points (DI)"),
                b("dim_linear", "Linear", "Horizontal or vertical dimension"),
                b("dim_angular", "Angular", "Dimension an angle: corner, then both sides"),
                b("dim_radial", "Radial", "Dimension the radius of an arc"),
                b("dim_diameter", "Diameter", "Dimension the diameter of an arc"),
                b("dim_arc", "Arc Length", "Dimension the length of an arc"),
                b("spot_elev", "Spot Elevation", "Show the height of a point (EL)"),
                b("spot_coord", "Spot Coordinate", "Show the coordinates of a point"),
                b("spot_slope", "Spot Slope", "Show the slope at a point"),
            ], &[("Equal Spacing", "dim_equal"), ("Alignment Station", "station"), ("Dimension Types", "dim_types"), ("Arrowheads", "arrowheads")]),
            p("Detail", &[
                b("detail_line", "Detail Line", "Draw a line in this view only (DL)"),
                b("filled_region", "Region", "Draw a filled shape"),
                b("detail_item", "Component", "Place a detail component"),
                s("rev_cloud", "Revision Cloud", "Draw a cloud around a change"),
                s("detail_group", "Detail Group", "Keep detail lines and notes together"),
                s("insulation", "Insulation", "Draw insulation along a line"),
            ]),
            p("Text", &[
                s("text", "Text", "Place a note (TX)"),
                s("check_spelling", "Check Spelling", "Check the spelling of the notes"),
                s("find_replace", "Find/ Replace", "Find words in the notes and swap them (FR)"),
            ]),
            pd("Tag", &[
                b("tag", "Tag", "Click an element to tag it (TG)"),
                b("tag_all", "Tag All", "Tag every door, window and room in this view"),
                b("isolate_anno", "Isolate Annotations", "For a moment show only the annotations, or the selection and the annotations that point at it (Reset Temporary brings everything back)"),
                s("beam_note", "Beam Annotations", "Place notes at the ends and middle of beams"),
                s("tag", "Multi- Category", "Tag elements of any category"),
                s("material_tag", "Material Tag", "Tag the material of a layer"),
                s("area_tag", "Area Tag", "Click an area to tag it"),
                s("tag_room", "Room Tag", "Click a room to tag it (RT)"),
                s("space_tag", "Space Tag", "Click a space to tag it"),
                s("view_ref", "View Reference", "Name the view that shows the rest"),
                s("treads", "Tread Number", "Number the treads of a stair"),
                s("multi_rebar", "Multi- Rebar", "One note for several bars"),
            ], &[("Tag by Example", "tag_example"), ("Loaded Tags and Symbols", "loaded_tags")]),
            p("", &[b("keynote_elem", "Keynote", "Place an element keynote; the list has material and user keynotes")]),
            p("Color Fill", &[
                i("legend_ducts", "Duct Legend", "A legend of duct colours"),
                i("legend_pipes", "Pipe Legend", "A legend of pipe colours"),
                i("legend_fill", "Color Fill Legend", "A legend of room colours"),
            ]),
            p("Symbol", &[
                b("symbol", "Symbol", "Place a symbol"),
                s("span_dir", "Span Direction", "Show which way a floor spans"),
                s("beam_sys_sym", "Beam", "Beam System Symbol: how many beams of a beam system, of what, how far apart"),
                s("stair_path", "Stair Path", "Show the walking line of a stair"),
                s("area_reo_sym", "Area", "Area Reinforcement Symbol: the bars and spacing of area reinforcement"),
                s("path_reo_sym", "Path", "Path Reinforcement Symbol: the bars and spacing of path reinforcement"),
                s("bending", "Rebar", "Rebar Bending Detail: draw the shape of a bar"),
                s("fabric_sym", "Fabric", "Fabric Reinforcement Symbol: the sheet type of fabric reinforcement"),
            ]),
        ],
        more: "",
    },
    Tab {
        name: "Analyze",
        panels: &[
            SELECT,
            pd("Structural Analytical Model", &[
                b("ana_member", "Member", "Draw an analytical member"),
                b("ana_panel", "Panel", "Draw an analytical panel"),
                b("ana_link", "Link", "Link two analytical members"),
                b("support", "Boundary Conditions", "Fix a point, line or area"),
                b("load_point", "Loads", "Place a load; the list has line and area loads, cases and combinations"),
                b("ana_auto", "Analytical Automation", "Make the analytical model from the building"),
            ], &[("Member Check", "load_report")]),
            pd("Spaces", &[
                b("space", "Space", "Click inside closed walls to add a space"),
                b("space_sep", "Space Separator", "Draw a line that divides spaces"),
                b("space_tag", "Space Tag", "Click a space to tag it"),
                b("space_naming", "Space Naming", "Name spaces after the rooms they are in"),
            ], &[("Building and Space Type Settings", "space_types")]),
            p("Zoning", &[b("zone_sketch", "By Sketch", "Zone by Sketch: draw around spaces to put them together as a zone"), b("zone", "By Space", "Zone by Space: click spaces to put them together as a zone")]),
            p("Reports & Schedules", &[
                s("heating_cooling", "Heating and Cooling Loads", "Work out the heating and cooling loads"),
                s("panel_schedules", "Panel Schedules", "A table of the circuits of a panel"),
                s("schedule", "Schedule/ Quantities", "Make a table of elements"),
                s("pressure_loss", "Pressure Loss Reports", "Pressure losses of ducts and pipes"),
                s("loads_report", "Loads Reports", "A report of the loads"),
                s("takeoff", "Material Takeoff", "Total areas and volumes by material"),
            ]),
            p("MEP Connections", &[
                i("check_ducts", "Check Duct Systems", "Find ducts that belong to no system"),
                i("check_pipes", "Check Pipe Systems", "Find pipes that belong to no system"),
                i("check_circuits", "Check Circuits", "Find devices on no circuit"),
                i("open_ends", "Show Disconnects", "Select ducts, pipes, trays and conduits with an end that meets nothing"),
                i("system_browser", "System Browser", "List the systems and what is in them"),
            ]),
            p("Color Fill", &[
                i("legend_ducts", "Duct Legend", "A legend of duct colours"),
                i("legend_pipes", "Pipe Legend", "A legend of pipe colours"),
                i("legend_fill", "Color Fill Legend", "A legend of room colours"),
            ]),
            p("Sun and Wind", &[
                i("solar_study", "Solar Study", "Show the sun's path and shadows"),
                i("sun_settings", "Sun Settings", "Place, date and time of the sun"),
                i("daylight", "Daylight Potential", "How much daylight reaches the floors"),
                i("wind_estimate", "Wind Estimate", "A quick estimate of wind round the building"),
                i("wind_simulation", "Wind Simulation", "Simulate wind round the building"),
                i("micro_climate", "Micro Climate", "Comfort outside the building"),
                i("display_styles", "Analysis Display Styles", "Colours and legends of the results"),
            ]),
            p("Energy Optimization", &[
                i("energy_model", "Energy Model", "Make an energy model from the building"),
                i("energy_settings", "Energy Settings", "Settings of the energy model"),
                i("systems_analysis", "Systems Analysis", "Work out the energy use of the systems"),
                i("export_gbxml", "Export gbXML", "Save rooms and spaces as a gbXML file"),
            ]),
            p("Carbon", &[b("carbon", "Analyze", "Work out the carbon of the building's materials"), b("carbon_view", "View", "Carbon Results View: the carbon by category; a row selects its elements")]),
            p("Route Analysis", &[
                i("travel", "Path of Travel", "Find the shortest way on foot between two points, round walls and through doors"),
                i("multiple_paths", "Multiple Paths", "Paths of travel from several points"),
                i("reveal_obstacles", "Reveal Obstacles", "Show what paths go round"),
                i("one_way", "One-Way Indicator", "Let paths go through a door one way only"),
                i("people_content", "People Content", "Place people that paths go round"),
                i("spatial_grid", "Spatial Grid", "A grid of distances to the nearest exit"),
                i("route_analysis", "Route Analysis Settings", "Settings of the route analysis"),
            ]),
            WORK_PLANE,
            p("Structural Analysis", &[b("results_explorer", "Results Explorer", "The results of the analytical members: moments, shears, and what each one needs")]),
        ],
        more: "Electrical Analysis",
    },
    Tab {
        name: "Massing & Site",
        panels: &[
            SELECT,
            p("Conceptual Mass", &[
                b("show_mass", "Show Mass by View Settings", "Show or hide masses"),
                b("mass_inplace", "In-Place Mass", "Model a mass in this project"),
                b("place_mass", "Place Mass", "Place a mass from a file"),
                b("convert_sketch", "3D Sketch", "Turn a 3D sketch into building elements"),
            ]),
            p("Model by Face", &[
                b("glass_face", "Curtain System", "Cover a face of a mass with glass panels"),
                b("roof_face", "Roof", "Make a roof on a face of a mass"),
                b("wall_face", "Wall", "Make a wall on a face of a mass"),
                b("mass_floors", "Floor", "Make floors from the floors of a mass"),
                b("ground_face", "Toposolid", "Make ground from a face"),
            ]),
            pd("Model Site", &[
                b("toposolid", "Toposolid", "Draw a ground outline"),
                b("site_component", "Site Component", "Place a tree"),
                b("parking", "Parking Component", "Place a parking space"),
                b("property_line", "Property Line", "Draw a property line"),
                b("label_contours", "Label Contours", "Label the contour lines of the ground"),
            ], &[("Ground Point", "ground_point"), ("Sub-Divide Ground", "subdivide"), ("Smooth Shading", "smooth_ground"), ("Property Line Data", "property_data"), ("Site Settings", "site_settings")]),
            p("Analysis", &[b("graded", "Graded Region", "Change the ground in an outline to a new height")]),
        ],
        more: "Contextual Data",
    },
    Tab {
        name: "Collaborate",
        panels: &[
            SELECT,
            p("Communicate", &[b("edit_requests", "Editing Requests", "Ask for, give or refuse elements others are working on")]),
            p("Manage Collaboration", &[b("worksharing", "Collaborate", "Share this project so that others can work on it with you"), b("worksets", "Worksets", "Divide the project into worksets"), s("active_ws", "Active Workset", "What you make from now on belongs to it"), s("gray_worksets", "Gray Inactive Worksets", "Draw what is not in the active workset in grey")]),
            pd("Synchronize", &[
                b("sync", "Synchronize with Central", "Save your work to the central project and take others' work"),
                b("reload_latest", "Reload Latest", "Take others' work without saving yours"),
                b("relinquish", "Relinquish All Mine", "Give back all you have taken"),
            ], &[("Repair Central Model", "repair_central")]),
            pd("Manage Models", &[
                b("ws_monitor", "Worksharing Monitor", "Who is working on the central project"),
                b("history", "Show History", "Who changed an element and when"),
                b("restore_backup", "Restore Backup", "Go back to an earlier saved copy"),
                b("publish_settings", "Publish Settings", "Which views and sheets to publish"),
                b("scenarios", "Manage Scenarios", "Keep energy settings under a name"),
            ], &[("Open Cloud Model", "cloud_models"), ("Collaborate in Cloud", "cloud_share"), ("Publish", "publish")]),
            p("Coordinate", &[
                b("copy_monitor", "Copy/ Monitor", "Copy levels and grids from a link and watch them for changes"),
                b("coord_review", "Coordination Review", "Look at what changed in watched elements"),
                b("coord_settings", "Coordination Settings", "What Copy/Monitor copies"),
                b("reconcile", "Reconcile Hosting", "Elements whose host in a link has gone"),
                b("interference", "Interference Check", "Find elements that run into each other"),
                b("issues", "Issues", "Notes on problems, with the elements they are about"),
            ]),
            p("Share", &[b("shared_views", "Shared Views", "Views shared with others")]),
        ],
        more: "Coordination Model Changes",
    },
    Tab {
        name: "View",
        panels: &[
            SELECT,
            pd("Graphics", &[
                b("templates", "View Templates", "Keep a view's scale, detail and style, and give them to other views"),
                b("visibility", "Visibility/ Graphics", "Choose which categories show in this view (VG)"),
                b("filters", "Filters", "Show elements by rules in their own colours"),
                b("thin_lines", "Thin Lines", "Draw every line one pixel wide (TL)"),
                b("show_hidden", "Show Hidden Lines", "Show lines hidden behind an element"),
                b("unshow_hidden", "Remove Hidden Lines", "Hide them again"),
                b("cut_profile", "Cut Profile", "Change the cut outline of an element in this view"),
            ], &[("Displace Elements", "displace"), ("Extras of This View", "view_extras")]),
            p("Presentation", &[b("render", "Render", "A picture or film of the model; the list has the render gallery")]),
            p("Create", &[
                b("view3d", "3D View", "Open the 3D view"),
                b("section", "Section", "Draw a section line in a plan"),
                b("callout", "Callout", "Draw a box around a part to show it larger in a view of its own"),
                b("plan_view", "Plan Views", "Make floor and ceiling plans for every level"),
                b("new_elevation", "Elevation", "Click where to stand and the direction to look in"),
                b("drafting_view", "Drafting View", "A blank drawing for details"),
                b("dup_view", "Duplicate View", "Copy the current view"),
                b("legend", "Legends", "A blank drawing for legends"),
                b("schedule", "Schedules", "Make a table of elements"),
                b("scope_box", "Scope Box", "Draw a box that limits what views show"),
            ]),
            p("Sheet Composition", &[
                b("new_sheet", "Sheet", "Add a sheet with a title block"),
                b("place_view", "View", "Put a view on the current sheet"),
                b("title_block", "Title Block", "Change the title block of the sheet"),
                b("revisions", "Revisions", "The list of revisions"),
                b("guide_grid", "Guide Grid", "A grid to line up views on sheets"),
                s("matchline", "Matchline", "Draw where a view goes on in another"),
                s("view_ref", "View Reference", "Name the view that shows the rest"),
                s("activate_view", "Viewports", "Activate a view placed on the sheet to work in it, or go back to the sheet"),
            ]),
            p("Windows", &[
                b("switch_windows", "Switch Windows", "Go to the next open view (all of them are listed at the right end of the view tabs)"),
                b("close_inactive", "Close Inactive", "Close every tab but this one"),
                b("tab_views", "Tab Views", "One view at a time, the others as tabs above it"),
                b("tile_views", "Tile Views", "Show the open views side by side"),
                b("toggle_browser", "User Interface", "Show or hide the Project Browser; the list has the other panes and the theme"),
            ]),
            p("", &[b("canvas_theme", "Canvas Theme", "Colours of the drawing area")]),
        ],
        more: "Cloud Rendering",
    },
    Tab {
        name: "Manage",
        panels: &[
            SELECT,
            p("Settings", &[
                b("materials", "Materials", "Materials used by each type"),
                s("object_styles", "Object Styles", "Lines and colours of each category"),
                s("snaps", "Snaps", "Snap steps and object snaps"),
                s("project_info", "Project Information", "Name, number, client"),
                s("project_params", "Project Parameters", "Values you add to elements"),
                s("shared_params", "Shared Parameters", "Values shared between projects"),
                s("global_params", "Global Parameters", "Values the whole project uses"),
                s("transfer_standards", "Transfer Project Standards", "Take types and settings from another project"),
                s("purge", "Purge Unused", "Remove types nothing uses"),
                s("project_units", "Project Units", "Millimetres or feet and inches (UN)"),
                b("numbering", "Numbering", "Number elements in the order you click them"),
                s("struct_settings", "Structural Settings", "Settings of structural elements"),
                s("mech_settings", "MEP Settings", "Mechanical and electrical settings"),
                s("panel_templates", "Panel Schedule Templates", "Which columns panel schedules show"),
                b("line_styles", "Additional Settings", "Line styles, weights and patterns, fill patterns, tags and more"),
            ]),
            p("Project Location", &[
                s("location", "Location", "Where the project is on the earth"),
                s("coordinates", "Coordinates", "Acquire, publish, specify or report coordinates"),
                s("position", "Position", "Relocate, rotate true north, mirror or rotate the project"),
            ]),
            p("Design Options", &[
                b("design_options", "Design Options", "Keep other designs of parts of the project"),
                s("opt_add", "Add to Set", "Give what is selected to the active design option (chosen in the status bar)"),
                s("opt_pick", "Pick to Edit", "Make the design option of the selected element the active one"),
                s("active_opt", "Active Design Option", "What you make from now on belongs to it (Main Model: to no option)"),
            ]),
            p("Generative Design", &[b("gen_study", "Create Study", "Try many designs by rules"), b("gen_outcomes", "Explore Outcomes", "Look at the designs a study made")]),
            p("Manage Project", &[
                b("manage_links", "Manage Links", "Reload, unload or remove linked files"),
                b("decal_types", "Decal Types", "The pictures decals show"),
                b("start_view", "Starting View", "Open the project on the current view from now on (again: off)"),
            ]),
            p("Phasing", &[b("phases", "Phases", "The phases of the project")]),
            p("Selection", &[
                s("sel_save", "Save", "Keep the selection under a name"),
                s("sel_load", "Load", "Select a kept selection again"),
                s("sel_sets", "Edit", "Keep a selection under a name and choose it again later"),
            ]),
            p("Inquiry", &[
                i("select_by_id", "Select by ID", "Select an element by its id"),
                i("ids_of_selection", "IDs of Selection", "Show the ids of what is selected"),
                i("warnings", "Review Warnings", "List problems in the model"),
            ]),
            p("Macros", &[
                i("macro_manager", "Macro Manager", "Write and run macros"),
                i("macro_security", "Macro Security", "Which macros may run"),
                i("ai_assistant", "AI Assistant", "Settings of the AI assistant"),
            ]),
            p("Visual Programming", &[b("visual_prog", "Visual Programming", "Build a script by joining boxes"), b("script_player", "Script Player", "Run a saved script")]),
        ],
        more: "Parameters Service",
    },
    // Extra tools that come with the original as separate add-ins (seen in its install folder).
    Tab {
        name: "Add-Ins",
        panels: &[
            SELECT,
            p("External", &[b("external_tools", "External Tools", "Programs of your own, run from here")]),
            p("Tools", &[
                b("helper", "Command Finder", "Find a button by its name"),
                b("model_browser", "Model Browser", "Every element of the model in a list"),
                b("open_viewer", "Open in Visualisation App", "Open the model in a program for pictures"),
                b("transmit", "Transmit a Model", "Copy the project with everything it links to"),
                b("batch_print", "Batch Print", "Print several sheets at once"),
            ]),
            p("Helpers", &[
                s("space_naming", "Space Naming", "Name spaces after the rooms they are in"),
                s("host_finish", "Host Finish Automation", "Floor and wall finishes in rooms"),
                s("anno_cleanup", "Annotation Cleanup", "Move notes that overlap"),
                s("align_notes", "Align Multiple Annotations", "Line up notes"),
            ]),
            p("Assistant", &[b("assistant", "Assistant", "Talk with an AI assistant that works in the project with you, using a key of your own")]),
        ],
        more: "",
    },
    Tab {
        name: "Modify",
        panels: &[
            SELECT,
            p("Properties", &[b("type_props", "Type Properties", "Sizes and material of the selected type"), b("toggle_props", "Properties", "Show or hide Properties (PP)")]),
            p("Clipboard", &[
                b("paste", "Paste", "Paste next to the original (Ctrl+V)"),
                i("cut", "Cut", "Cut the selection (Ctrl+X)"),
                i("copy_clip", "Copy", "Copy the selection (Ctrl+C)"),
                i("match_type", "Match Type", "Click a source, then elements to change (MA)"),
            ]),
            p("Geometry", &[
                s("cut_geom", "Cut", "Cut one element by another"),
                s("join_geom", "Join", "Join elements so they meet cleanly"),
                i("split_face", "Split Face", "Divide a face to paint parts of it"),
                i("wall_joins", "Wall Joins", "How walls meet at a corner"),
                i("beam_joins", "Beam/Column Joins", "Which member runs through at a joint"),
                i("join_roof", "Join/Unjoin Roof", "Join a roof to a wall or another roof"),
                i("paint", "Paint", "Paint a face with a material"),
                i("linework", "Linework", "Change the look of one edge in this view"),
                i("demolish", "Demolish", "Mark the selection as demolished"),
            ]),
            p("Controls", &[b("activate_controls", "Activate", "Activate Controls: show the grips of everything selected, not only of one (again: off)")]),
            p("Modify", &[
                i("align", "Align", "Click a reference line, then the element to line up (AL)"),
                i("move", "Move", "Two clicks: from and to (MV)"),
                i("offset", "Offset", "Click beside a wall or line to copy it at a distance (OF)"),
                i("copy", "Copy", "Two clicks: from and to (CO)"),
                i("mirror_pick", "Mirror - Pick Axis", "Click a line to mirror about"),
                i("rotate", "Rotate", "Two clicks around the centre, or type an angle (RO)"),
                i("mirror", "Mirror - Draw Axis", "Draw the mirror line with two clicks (MM)"),
                i("trim", "Trim/Extend to Corner", "Click two walls or lines to make a corner (TR)"),
                i("split", "Split Element", "Click a wall or line to cut it in two (SL)"),
                i("split_gap", "Split with Gap", "Cut a wall in two with a gap"),
                i("array", "Array", "Two clicks give the spacing (AR)"),
                i("scale", "Scale", "Make lines, walls, outlines and pictures larger or smaller (RE)"),
                i("trim_one", "Trim/Extend Single Element", "Click a boundary, then the element to trim or extend"),
                i("trim_many", "Trim/Extend Multiple Elements", "Click a boundary, then each element"),
                i("pin", "Pin", "Lock in place (PN)"),
                i("unpin", "Unpin", "Free what is pinned (UP)"),
                i("delete", "Delete", "Delete the selection (DE)"),
            ]),
            p("View", &[
                i("hide_elem", "Hide in View", "Hide the selection in this view (EH)"),
                i("override", "Override Graphics", "Give the selection its own colours and line weight in this view"),
                i("isolate", "Temporary Hide/Isolate", "Temporarily show only the selection (HI)"),
            ]),
            p("Measure", &[i("measure", "Measure Between Two References", "Click two points to measure"), i("measure_along", "Measure Along An Element", "Click an element to measure its length")]),
            p("Create", &[
                i("assembly", "Create Assembly", "Put the selection together as an assembly"),
                i("parts", "Create Parts", "Divide the layers of the selection into parts"),
                i("group", "Create Group", "Keep the selected elements together (GP)"),
                i("create_similar", "Create Similar", "Place more of the selected kind (CS)"),
            ]),
        ],
        more: "",
    },
];

/// Buttons that open a list of related tools (the small arrow under the button's name).
/// Each entry: the name shown, and the command it runs. The Component list was read from the
/// original's open window; the others follow the original's command names.
pub const DROPS: &[(&str, &[(&str, &str)])] = &[
    ("wall", &[("Wall: Architectural", "wall"), ("Wall: Structural", "struct_wall"), ("Wall: Curtain", "curtain_wall"), ("Wall by Face", "wall_face"), ("Curtain Wall by Face", "curtain_face"), ("Wall: Sweep", "wall_sweep"), ("Wall: Reveal", "wall_reveal")]),
    ("struct_wall", &[("Wall: Structural", "struct_wall"), ("Wall: Architectural", "wall"), ("Wall by Face", "wall_face"), ("Wall: Sweep", "wall_sweep"), ("Wall: Reveal", "wall_reveal")]),
    ("component", &[("Place a Component", "component"), ("Model In-Place", "in_place"), ("Make or Edit a Family", "families")]),
    ("column", &[("Column: Architectural", "column"), ("Structural Column", "struct_column")]),
    ("roof", &[("Roof by Footprint", "roof"), ("Gable End", "roof_gable"), ("Slope of One Side", "roof_side"), ("Roof by Extrusion", "roof_extrusion"), ("Roof by Face", "roof_face"), ("Roof: Soffit", "soffit"), ("Roof: Fascia", "fascia"), ("Roof: Gutter", "gutter")]),
    ("ceiling", &[("Sketch Ceiling", "ceiling"), ("Automatic Ceiling", "auto_ceiling")]),
    ("floor", &[("Floor: Architectural", "floor"), ("Floor: Structural", "struct_floor"), ("Floor by Face", "mass_floors"), ("Floor: Slab Edge", "slab_edge")]),
    ("struct_floor", &[("Floor: Structural", "struct_floor"), ("Floor: Architectural", "floor"), ("Floor by Face", "mass_floors"), ("Floor: Slab Edge", "slab_edge")]),
    ("found_slab", &[("Structural Foundation: Slab", "found_slab"), ("Floor: Slab Edge", "slab_edge")]),
    ("railing", &[("Sketch Path", "railing"), ("Place on Stair/Ramp", "stair_rails"), ("Railing Types ...", "rail_types")]),
    ("stair", &[("Straight Run", "stair"), ("Stair with Turns", "stair_turns"), ("U-Shape", "stair_u"), ("Curved or Spiral", "stair_spiral"), ("Railing on Stair", "stair_rails"), ("Multistory Stairs", "multi_stairs")]),
    ("group", &[("Create Group", "group"), ("Load as Group", "load_group"), ("Ungroup", "ungroup")]),
    ("grid", &[("Straight Grid Line", "grid"), ("Curved Grid Line", "grid_arc")]),
    ("room", &[("Room", "room"), ("Room Separator", "room_sep")]),
    ("tag_room", &[("Tag Room", "tag_room"), ("Tag All Not Tagged", "tag_all")]),
    ("area", &[("Area", "area"), ("Area Plan", "area_plan"), ("Colour Schemes", "color_schemes")]),
    ("area_tag", &[("Tag Area", "area_tag"), ("Tag All Not Tagged", "tag_all")]),
    ("set_plane", &[("Set Work Plane", "set_plane"), ("Show Work Plane", "show_plane"), ("Work Plane Viewer", "plane_viewer")]),
    ("beam", &[("Beam", "beam"), ("Beam System", "beam_system"), ("Truss", "truss")]),
    ("steel_bolts", &[("Bolts", "steel_bolts"), ("Anchors", "steel_anchors"), ("Holes", "steel_holes"), ("Shear Studs", "steel_studs")]),
    ("miter", &[("Miter", "miter"), ("Saw Cut", "saw_cut")]),
    ("duct", &[("Duct", "duct"), ("Duct Placeholder", "duct_placeholder"), ("Flex Duct", "flex_duct")]),
    ("pipe", &[("Pipe", "pipe"), ("Pipe Placeholder", "pipe_placeholder"), ("Parallel Pipes", "parallel_runs"), ("Flex Pipe", "flex_pipe")]),
    ("conduit", &[("Conduit", "conduit"), ("Parallel Conduits", "parallel_runs")]),
    ("dev_fire", &[("Communication", "dev_comm"), ("Data", "dev_data"), ("Fire Alarm", "dev_fire"), ("Lighting", "dev_light"), ("Nurse Call", "dev_nurse"), ("Security", "dev_security"), ("Telephone", "dev_phone"), ("Mechanical Control", "dev_control"), ("Electrical Fixture", "elec_fixture")]),
    ("decal", &[("Place Decal", "decal"), ("Decal Types", "decal_types")]),
    ("coord_model", &[("Coordination Model", "coord_model"), ("Point Cloud", "point_cloud")]),
    ("insert_views", &[("Insert Views from File", "insert_views"), ("Insert 2D Elements from File", "insert_2d")]),
    ("import_cad", &[("Import CAD", "import_cad"), ("Import DWG or DXF Lines", "import_dxf")]),
    ("filled_region", &[("Filled Region", "filled_region"), ("Masking Region", "masking_region")]),
    ("detail_item", &[("Detail Component", "detail_item"), ("Repeating Detail", "repeat_detail")]),
    ("detail_group", &[("Place Detail Group", "detail_group"), ("Create Group", "group")]),
    ("tag", &[("Tag by Category", "tag"), ("Tag All Not Tagged", "tag_all"), ("Tag by Example", "tag_example"), ("Material Tag", "material_tag")]),
    ("multi_rebar", &[("Multi-Rebar Annotation", "multi_rebar"), ("Rebar Bending Detail", "bending")]),
    ("keynote_elem", &[("Element Keynote", "keynote_elem"), ("Material Keynote", "keynote_mat"), ("User Keynote", "keynote_user"), ("Keynote Legend", "legend_keynotes"), ("Keynote List", "keynotes")]),
    ("ana_panel", &[("Analytical Panel", "ana_panel"), ("Analytical Member", "ana_member")]),
    ("load_point", &[("Point Load", "load_point"), ("Line Load", "load_line"), ("Area Load", "load_area"), ("Load Cases", "load_cases"), ("Load Combinations", "load_combos")]),
    ("ana_auto", &[("Analytical Automation", "ana_auto"), ("Member Check", "load_report")]),
    ("show_mass", &[("Show Mass by View Settings", "show_mass"), ("Mass Floors", "mass_floors")]),
    ("toposolid", &[("Sketch Ground", "toposolid"), ("Ground from Import", "ground_import"), ("Ground by Face", "ground_face")]),
    ("sync", &[("Synchronize with Central", "sync"), ("Reload Latest", "reload_latest")]),
    ("copy_monitor", &[("Copy/Monitor", "copy_monitor"), ("Coordination Settings", "coord_settings")]),
    ("coord_review", &[("Coordination Review", "coord_review"), ("Reconcile Hosting", "reconcile")]),
    ("interference", &[("Run Interference Check", "interference"), ("Review Warnings", "warnings")]),
    ("templates", &[("View Templates", "templates"), ("Displace Elements", "displace")]),
    ("cut_profile", &[("Cut Profile", "cut_profile"), ("Linework", "linework")]),
    ("render", &[("Render", "render"), ("Render Gallery", "gallery")]),
    ("view3d", &[("Default 3D View", "view3d"), ("Camera", "camera"), ("Walkthrough", "walkthrough")]),
    ("callout", &[("Rectangle Callout", "callout"), ("Plan Region", "plan_region")]),
    ("plan_view", &[("Floor and Ceiling Plans", "plan_view"), ("Structural Plan", "struct_plan"), ("Plan Region", "plan_region"), ("Area Plan", "area_plan")]),
    ("new_elevation", &[("Elevation", "new_elevation"), ("Framing Elevation", "framing_elev")]),
    ("dup_view", &[("Duplicate", "dup_view"), ("Duplicate with Detailing", "dup_detail"), ("Duplicate as Dependent", "dependent")]),
    ("legend", &[("Legend", "legend"), ("Keynote Legend", "legend_keynotes")]),
    ("schedule", &[("Schedule/Quantities", "schedule"), ("Material Takeoff", "takeoff"), ("Sheet List", "sheet_list"), ("Graphical Column Schedule", "column_schedule"), ("Note Block", "note_block"), ("View List", "view_list")]),
    ("new_sheet", &[("Sheet", "new_sheet"), ("Sheet List", "sheet_list"), ("Title Block", "title_block"), ("Revisions", "revisions")]),
    ("activate_view", &[("Activate View", "activate_view"), ("Deactivate View", "deactivate_view")]),
    ("toggle_browser", &[("Project Browser", "toggle_browser"), ("Properties", "toggle_props"), ("System Browser", "system_browser"), ("Navigation Wheel", "nav_wheel"), ("Keyboard Shortcuts", "shortcuts"), ("Theme: Same as the System", "theme_system"), ("Theme: Light", "theme_light"), ("Theme: Dark", "theme_dark")]),
    ("mech_settings", &[("Mechanical Settings", "mech_settings"), ("Electrical Settings", "elec_settings"), ("Load Classifications", "load_class"), ("Demand Factors", "demand_factors")]),
    ("line_styles", &[("Line Styles", "line_styles"), ("Line Weights", "line_weights"), ("Line Patterns", "line_patterns"), ("Fill Patterns", "fill_patterns"), ("Material Assets", "material_assets"), ("Halftone / Underlay", "halftone"), ("Detail Level Table", "detail_table"), ("Arrowheads", "arrowheads"), ("Temporary Dimensions", "temp_dims"), ("Callout Tags", "callout_tags"), ("Elevation Tags", "elevation_tags"), ("Section Tags", "section_tags"), ("Assembly Code", "assembly_code"), ("Keynoting Settings", "keynotes"), ("Keynotes by Type", "keynote_types"), ("Browser Organization", "browser_org")]),
    ("external_tools", &[("External Tools", "external_tools"), ("Options", "options")]),
    ("paste", &[("Paste from Clipboard", "paste"), ("Aligned to Same Place", "paste_same"), ("Aligned to Selected Levels", "paste_levels"), ("Aligned to Selected Views", "paste_views")]),
    ("cut_geom", &[("Cut Geometry", "cut_geom"), ("Uncut Geometry", "uncut_geom")]),
    ("join_geom", &[("Join Geometry", "join_geom"), ("Unjoin Geometry", "unjoin_geom"), ("Switch Join Order", "switch_join")]),
    ("paint", &[("Paint", "paint"), ("Remove Paint", "unpaint")]),
    ("trim", &[("Trim/Extend to Corner", "trim"), ("Trim/Extend Single Element", "trim_one"), ("Trim/Extend Multiple Elements", "trim_many")]),
    ("split", &[("Split Element", "split"), ("Split with Gap", "split_gap")]),
    ("mirror", &[("Mirror - Draw Axis", "mirror"), ("Mirror - Pick Axis", "mirror_pick")]),
    ("measure", &[("Measure Between Two References", "measure"), ("Measure Along An Element", "measure_along")]),
    ("hide_elem", &[("Hide Elements", "hide_elem"), ("Hide Category", "hide_cat"), ("Hide by Filter", "filters"), ("Unhide All", "unhide_all")]),
    ("isolate", &[("Isolate Element", "isolate"), ("Hide Element for Now", "temp_hide"), ("Reset Temporary Hide/Isolate", "reset_hide")]),
    ("pin", &[("Pin", "pin"), ("Unpin", "unpin")]),
];

/// The list of related tools behind a button, if it has one.
pub fn drops(id: &str) -> Option<&'static [(&'static str, &'static str)]> {
    DROPS.iter().find(|d| d.0 == id).map(|d| d.1)
}

/// Every command reachable from the ribbon, with where it is: (tab, place, name shown, command).
/// The place is the panel, the list below a panel, or the list behind a button.
pub fn every() -> Vec<(&'static str, String, &'static str, &'static str)> {
    let mut out = vec![];
    for t in TABS {
        for p in t.panels {
            let pname = if p.name.is_empty() { "Panel" } else { p.name };
            for b in p.btns {
                out.push((t.name, pname.to_string(), b.label, b.id));
                if let Some(l) = drops(b.id) {
                    out.extend(l.iter().map(|(label, id)| (t.name, format!("{pname}, list of {}", b.label), *label, *id)));
                }
            }
            out.extend(p.down.iter().map(|(label, id)| (t.name, format!("{pname}, more"), *label, *id)));
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command the ribbon had in version 0.7.0 is still on it somewhere.
    #[test]
    fn nothing_lost() {
        let now: std::collections::HashSet<&str> = every().iter().map(|e| e.3).chain(KEYS.iter().map(|k| k.1)).collect();
        let before = include_str!("../tests/ribbon-0.7.0.txt");
        let lost: Vec<&str> = before.lines().map(str::trim).filter(|l| !l.is_empty() && !now.contains(l)).collect();
        assert!(lost.is_empty(), "no longer on the ribbon: {lost:?}");
    }
    /// A button shown by its picture alone has a picture of its own (not two letters in a box).
    #[test]
    fn every_button_has_a_picture() {
        // the arms of the two picture makers: ui::icon and icons::draw
        let ui = include_str!("ui.rs");
        let start = ui.find("pub fn icon(").expect("the picture maker");
        let first = &ui[start..start + ui[start..].find("\n}\n").expect("its end")];
        let more = include_str!("icons.rs");
        let more = &more[more.find("pub fn draw(").expect("the other picture maker")..];
        let drawn = |id: &str| {
            [first, more].iter().any(|body| body.lines().any(|l| l.trim_start().starts_with('"') && l.contains("=>") && l.split("=>").next().unwrap_or("").contains(&format!("\"{id}\""))))
        };
        for t in TABS {
            for b in t.panels.iter().flat_map(|p| p.btns) {
                assert!(drawn(b.id), "{} ({}) on the {} tab has no picture of its own", b.label, b.id, t.name);
            }
        }
    }
    /// Every tab starts with Select, and Modify is last (the program moves to it while a tool is in use).
    #[test]
    fn select_first_modify_last() {
        assert!(TABS.iter().all(|t| t.panels[0].name == "Select"));
        assert_eq!(TABS.last().map(|t| t.name), Some("Modify"));
    }
}
