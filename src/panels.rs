//! Settings kept as tables, the window that edits them, reports, filters, phases, the place
//! of the project, and the person's own options. Also where every added command starts.

use crate::app::*;
use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::units::*;
use eframe::egui;
use serde::{Deserialize, Serialize};

/// A settings table: its columns and the rows it starts with. A column whose name ends in
/// "?" holds Yes or No; one called "Colour" holds a colour.
pub struct Def {
    pub name: &'static str,
    pub cols: &'static [&'static str],
    pub rows: &'static [&'static [&'static str]],
    pub note: &'static str,
    /// the rows are fixed: only their values change
    pub fixed: bool,
    /// the value of the selected elements that a row can be given to
    pub gives: &'static str,
}
const fn t(name: &'static str, cols: &'static [&'static str], rows: &'static [&'static [&'static str]], note: &'static str) -> Def {
    Def { name, cols, rows, note, fixed: false, gives: "" }
}
const fn f(name: &'static str, cols: &'static [&'static str], rows: &'static [&'static [&'static str]], note: &'static str) -> Def {
    Def { name, cols, rows, note, fixed: true, gives: "" }
}
const fn g(name: &'static str, cols: &'static [&'static str], rows: &'static [&'static [&'static str]], note: &'static str, gives: &'static str) -> Def {
    Def { name, cols, rows, note, fixed: false, gives }
}
const SV: &[&str] = &["Setting", "Value"];

pub const DEFS: &[Def] = &[
    f("Object Styles", &["Category", "Pen", "Line Colour", "Fill Colour"], &[], "Pen 1 to 16 and colours for every view. Empty: as usual. Graphics set in a view count before these."),
    f("Line Weights", &["Pen", "Width (mm)"], &[&["1", "0.10"], &["2", "0.18"], &["3", "0.25"], &["4", "0.35"], &["5", "0.50"], &["6", "0.70"], &["7", "1.00"], &["8", "1.40"], &["9", "2.00"], &["10", "2.80"], &["11", "4.00"], &["12", "5.00"], &["13", "6.00"], &["14", "7.00"], &["15", "8.00"], &["16", "10.00"]], "How wide each pen prints."),
    g("Line Styles", &["Name", "Pen", "Colour", "Pattern"], &[&["Thin Lines", "1", "0,0,0", "Solid"], &["Medium Lines", "3", "0,0,0", "Solid"], &["Wide Lines", "6", "0,0,0", "Solid"], &["Hidden", "2", "0,0,0", "Dash"], &["Centre", "1", "0,0,0", "Centre"], &["Demolished", "2", "180,40,40", "Dash"], &["Overhead", "1", "0,0,0", "Overhead"]], "Select detail lines and use Give to Selection to change their style.", "Line Style"),
    t("Line Patterns", &["Name", "Dash, gap, dash, gap ... (mm)"], &[&["Solid", ""], &["Dash", "4 2"], &["Centre", "12 3 2 3"], &["Overhead", "6 3"], &["Dot", "0.5 1.5"], &["Dash dot dot", "8 2 1 2 1 2"]], "Lengths on paper. Line Styles use these."),
    g("Fill Patterns", &["Name", "Spacing (mm)", "Angle (°)", "Crossed?", "Colour"], &[&["Diagonal up", "2", "45", "No", "0,0,0"], &["Diagonal down", "2", "135", "No", "0,0,0"], &["Crosshatch", "2.5", "45", "Yes", "0,0,0"], &["Vertical", "2", "90", "No", "0,0,0"], &["Earth", "1.2", "30", "Yes", "110,80,50"], &["Grid", "5", "0", "Yes", "120,120,120"]], "Select filled regions and use Give to Selection.", "Fill Pattern"),
    t("Material Assets", &["Material", "Colour", "Density (kg/m³)", "Conductivity (W/m·K)", "Cost per m³", "Carbon (kgCO2e/m³)", "Surface Pattern", "Cut Pattern"], &[&["Concrete", "170,170,168", "2400", "1.75", "180", "300"], &["Reinforced concrete", "165,165,163", "2500", "2.0", "320", "370"], &["Brick", "178,92,70", "1800", "0.72", "420", "390"], &["Brick and block", "185,110,85", "1600", "0.6", "380", "300"], &["Concrete block", "175,175,172", "1400", "0.5", "220", "190"], &["Gypsum board on studs", "238,236,230", "300", "0.12", "260", "110"], &["Timber", "186,140,92", "500", "0.13", "650", "130"], &["Steel", "140,148,158", "7850", "50", "14000", "12200"], &["Glass", "150,200,230", "2500", "1.0", "3200", "3600"], &["Galvanised steel", "150,156,164", "7850", "50", "16000", "20000"], &["Copper", "184,115,60", "8960", "390", "75000", "36000"], &["Plaster", "240,238,232", "1200", "0.5", "300", "140"], &["Insulation", "245,225,120", "30", "0.035", "150", "60"]], "Used by painting, cost and carbon reports and heat calculations. The numbers are rounded textbook values: put in your own."),
    g("Railing Types", &["Type", "Top rail (mm)", "Rails below (mm)", "Balusters: size @ distance (from, to)", "Posts (mm)", "Left-over space"], &[&["Upright bars", "1000", "100", "16x16 @ 115 from 100", "40", "Spread to fit"], &["Glass panels", "1000", "", "1000x12 @ 600 from 80 to 920; end 600", "40", "Centre"], &["Level rails", "1000", "850 700 550 400 250 100", "40x40 @ 1200", "40", "Spread to fit"], &["Bars in threes", "1000", "100", "16x16 @ 120 from 100; 16x16 @ 120 from 100; 16x16 @ 120 from 100; end 240", "40", "Centre"]], "Rules for the rails and balusters of a railing type of the same name, or of the railings a row is given to. A baluster is its size along x across, its distance from the one before it, and the heights it stands between. Left-over space: Beginning, End, Centre or Spread to fit.", "Railing Rule"),
    f("Halftone / Underlay", SV, &[&["Halftone brightness (%)", "50"]], "How far toward white things set to halftone are drawn."),
    f("Callout Tags", SV, &[&["Head radius (mm)", "6"], &["Corner radius (mm)", "3"]], "Sizes on paper."),
    f("Elevation Tags", SV, &[&["Body radius (mm)", "6.35"]], "Sizes on paper."),
    f("Section Tags", SV, &[&["Head radius (mm)", "4"]], "Sizes on paper."),
    f("Temporary Dimensions", SV, &[&["Show for the selected element (Yes/No)", "Yes"], &["Measure walls from (Faces/Centres)", "Centres"], &["Text size (points)", "12"]], "The blue distances to the nearest walls when one element is selected in a plan."),
    t("Detail Level Table", &["Detail Level", "For scales larger than 1 :"], &[&["Fine", "10"], &["Medium", "50"], &["Coarse", "100000"]], "The detail level a new scale gives a view: 1:5 is Fine, 1:10 to 1:25 Medium, 1:50 and smaller Coarse."),
    g("Assembly Code", &["Code", "Description"], &[&["A10", "Foundations"], &["A20", "Basement Construction"], &["B10", "Superstructure"], &["B20", "Exterior Enclosure"], &["B30", "Roofing"], &["C10", "Interior Construction"], &["C20", "Stairs"], &["C30", "Interior Finishes"], &["D10", "Conveying"], &["D20", "Plumbing"], &["D30", "HVAC"], &["D40", "Fire Protection"], &["D50", "Electrical"], &["E10", "Equipment"], &["E20", "Furnishings"], &["G10", "Site Preparation"], &["G20", "Site Improvements"]], "Codes to sort building parts by. Give one to what is selected.", "Assembly Code"),
    t("Keynotes", &["Key", "Text"], &[&["03.1", "Cast concrete, see structural drawings"], &["04.1", "Facing brickwork"], &["04.2", "Concrete blockwork"], &["05.1", "Structural steel"], &["06.1", "Timber framing"], &["07.1", "Thermal insulation"], &["07.2", "Waterproof membrane"], &["08.1", "Glazed door"], &["08.2", "Double glazed window"], &["09.1", "Gypsum board, taped and painted"], &["09.2", "Ceramic tile"]], "The keys that keynotes show and the legend explains."),
    t("Keynotes by Type", &["Type or material", "Key"], &[&["Brick", "04.1"], &["Concrete", "03.1"], &["Steel", "05.1"], &["Timber", "06.1"]], "What an element's keynote is when it has none of its own."),
    t("Dimension Types", &["Type", "Text size (mm)", "Ends"], &[&["Diagonal 2.5 mm", "2.5", "Diagonal"], &["Arrow 2.5 mm", "2.5", "Arrow"], &["Dot 2.5 mm", "2.5", "Dot"]], "Ends: Diagonal, Arrow, Open arrow or Dot. Use Make Types to offer new ones in the type list."),
    f("Loaded Tags and Symbols", &["Category", "Tag text size (mm)"], &[&["Doors", "2.5"], &["Windows", "2.5"], &["Rooms", "2.5"], &["Walls", "2.5"], &["Everything else", "2.5"]], "The size of new tags."),
    t("Title Block", SV, &[&["Margin (mm)", "10"], &["Title strip width (mm)", "110"]], "The frame BIMCraft draws on sheets."),
    t("Revisions", &["Number", "Date", "Description", "Issued?"], &[], "Shown in the title strip of every sheet."),
    g("Worksets", &["Name", "Owner", "Visible?"], &[&["Shared Levels and Grids", "", "Yes"], &["Workset1", "", "Yes"]], "Groups of elements one person works on. Give one to the selection; switch off Visible to hide it everywhere.", "Workset"),
    f("Panel Schedule Templates", &["Column", "Show? (Yes/No)"], &[&["Panel", "Yes"], &["Circuit", "Yes"], &["What it feeds", "Yes"], &["Connected (W)", "Yes"], &["Demand (W)", "Yes"], &["Amps", "Yes"], &["Breaker (A)", "Yes"]], "Which columns panel schedules show (Analyze > Panel Schedules). The panel and circuit always show."),
    g("Design Options", &["Set", "Option", "Main?"], &[], "The main option of each set shows in every view unless the view asks for another (button below). Give an option to what is selected.", "Option"),
    t("Global Parameters", &["Name", "Value", "Formula"], &[], "Lengths in mm. A formula can use other names: \"Storey * 2 + 100\". Selected elements can follow one."),
    t("Project Parameters", &["Name", "Kind of value", "Category"], &[&["Department", "Text", "Rooms"], &["Occupants", "Number", "Rooms"], &["Finish", "Text", "Walls"]], "Extra values in the Properties panel. Category: a name from the Visibility list, or empty for everything."),
    t("Browser Organization", SV, &[&["Sort views by (Name/Level/Scale)", "Name"], &["Show only views on sheets (Yes/No)", "No"], &["Group views by (Discipline/All)", "Discipline"]], "How the Project Browser lists views."),
    t("Colour Schemes", &["Value", "Colour"], &[], "The colour a value gets in colour fills. Values not here get the next colour of a fixed row."),
    f("Site Settings", SV, &[&["Contour interval (mm)", "1000"]], "Every fifth contour is drawn heavier."),
    t("Load Cases", &["Case", "Nature", "Factor of own weight"], &[&["Dead", "Permanent", "1"], &["Live", "Variable", "0"], &["Snow", "Variable", "0"], &["Wind", "Variable", "0"], &["Earthquake", "Accidental", "0"]], "Loads name the case they belong to in their properties."),
    t("Load Combinations", &["Name", "Dead", "Live", "Snow", "Wind", "Earthquake"], &[&["Strength 1", "1.35", "1.5", "0.75", "0", "0"], &["Strength 2", "1.35", "1.05", "0.75", "1.5", "0"], &["Service", "1", "1", "0.5", "0", "0"]], "How much of each case counts."),
    f("Structural Settings", SV, &[&["Steel strength (N/mm²)", "235"], &["Steel stiffness (N/mm²)", "210000"], &["Largest deflection, span /", "300"], &["Join members closer than (mm)", "300"]], "Used by the member check and the analytical model."),
    f("Reinforcement Settings", SV, &[&["Bar strength (N/mm²)", "500"], &["Lap length, times the diameter", "50"], &["Stock length (mm)", "12000"], &["Bar weight (kg/m³)", "7850"]], "Used by the bar list."),
    f("Rebar Cover", &["Name", "Cover (mm)"], &[&["Rebar Cover 1", "25"], &["Foundations", "75"]], "The first row is used unless an element has its own."),
    f("Connection Settings", SV, &[&["Bolt size (mm)", "20"], &["Plate thickness (mm)", "12"]], "Usual sizes."),
    f("Mechanical Settings", SV, &[&["Air density (kg/m³)", "1.2"], &["Duct roughness (mm)", "0.09"], &["Duct friction (Pa/m)", "0.8"], &["Pipe roughness (mm)", "0.0015"], &["Water velocity, at most (m/s)", "1.5"], &["Duct velocity, at most (m/s)", "6"]], "Used for sizing and pressure loss."),
    f("Electrical Settings", SV, &[&["Voltage (V)", "230"], &["Breaker (A)", "16"], &["Circuit load, at most (%)", "80"], &["Ways in a panel", "24"]], "Used by panel schedules and circuit checks."),
    t("Load Classifications", &["Classification", "Category", "Load of each (W)"], &[&["Lighting", "Lighting Fixtures", "60"], &["Receptacles", "Electrical Fixtures", "180"], &["Motors", "Mechanical Equipment", "1500"], &["Heating", "Plumbing Fixtures", "0"]], "What a device counts for when it has no \"Load (W)\" of its own."),
    t("Demand Factors", &["Classification", "Counted (%)"], &[&["Lighting", "100"], &["Receptacles", "50"], &["Motors", "80"], &["Heating", "100"]], "How much of the connected load is used at the same time."),
    f("Energy Settings", SV, &[&["Winter outside (°C)", "-10"], &["Summer outside (°C)", "32"], &["Inside, heating (°C)", "21"], &["Inside, cooling (°C)", "24"], &["Outside air (changes an hour)", "0.5"], &["Wall U-value (W/m²K)", "0.35"], &["Roof U-value (W/m²K)", "0.25"], &["Floor U-value (W/m²K)", "0.3"], &["Window U-value (W/m²K)", "1.6"], &["Window solar share", "0.5"], &["Heating degree days", "3100"], &["Cooling degree days", "400"], &["Energy price per kWh", "0.25"], &["Carbon of energy (kg/kWh)", "0.3"]], "Used by the energy model and the heating and cooling loads."),
    t("Building and Space Types", &["Use", "People per 100 m²", "Lighting (W/m²)", "Equipment (W/m²)"], &[&["Office", "10", "9", "12"], &["Meeting", "40", "10", "8"], &["Classroom", "35", "10", "6"], &["Dwelling", "4", "5", "5"], &["Shop", "20", "14", "6"], &["Corridor", "0", "5", "0"], &["Storage", "1", "5", "0"]], "A space or room uses the row found in its name; otherwise the first."),
    f("Area and Volume Computations", SV, &[&["Room height (Level above/Own height)", "Level above"], &["Round areas to (m² or SF)", "0.01"]], "How rooms are measured."),
    t("Analysis Display Styles", &["Name", "Cells (mm)"], &[&["Coloured surface, fine", "300"], &["Coloured surface, coarse", "1000"]], "The first row is used by daylight, wind and the other coloured results."),
    t("Coordination Settings", &["Category", "Copy"], &[&["Levels", "Yes"], &["Grids", "Yes"], &["Walls", "No"], &["Columns", "Yes"], &["Floors", "No"]], "What Copy/Monitor starts with when it takes over things from a linked project."),
    t("Property Line Data", &["Distance (m)", "Bearing (° from north)"], &[&["30", "90"], &["20", "0"], &["30", "270"], &["20", "180"]], "The sides of the property one after another. Draw makes the lines."),
    t("Issues", &["Title", "Assigned to", "Status", "Element", "Note"], &[], "Kept in the project. Select an element first to note its number."),
    t("Sun Settings", SV, &[], ""),
];

/// The rows a table starts with.
pub fn usual(name: &str) -> Vec<Vec<String>> {
    if name == "Object Styles" {
        return ALL_KINDS.iter().map(|k| vec![k.label().to_string(), String::new(), String::new(), String::new()]).collect();
    }
    DEFS.iter().find(|d| d.name == name).map(|d| d.rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()).unwrap_or_default()
}

/// Commands that open a settings table.
pub const TABLE_CMDS: &[(&str, &str)] = &[
    ("object_styles", "Object Styles"), ("line_weights", "Line Weights"), ("line_styles", "Line Styles"), ("line_patterns", "Line Patterns"), ("fill_patterns", "Fill Patterns"),
    ("material_assets", "Material Assets"), ("rail_types", "Railing Types"), ("halftone", "Halftone / Underlay"), ("callout_tags", "Callout Tags"), ("elevation_tags", "Elevation Tags"), ("section_tags", "Section Tags"),
    ("temp_dims", "Temporary Dimensions"), ("detail_table", "Detail Level Table"), ("assembly_code", "Assembly Code"), ("keynotes", "Keynotes"), ("keynote_types", "Keynotes by Type"),
    ("dim_types", "Dimension Types"), ("arrowheads", "Dimension Types"), ("loaded_tags", "Loaded Tags and Symbols"), ("title_block", "Title Block"), ("revisions", "Revisions"),
    ("worksets", "Worksets"), ("design_options", "Design Options"), ("active_ws", "Worksets"), ("active_opt", "Design Options"), ("panel_templates", "Panel Schedule Templates"), ("global_params", "Global Parameters"), ("project_params", "Project Parameters"), ("browser_org", "Browser Organization"),
    ("color_schemes", "Colour Schemes"), ("site_settings", "Site Settings"), ("load_cases", "Load Cases"), ("load_combos", "Load Combinations"), ("struct_settings", "Structural Settings"),
    ("rebar_settings", "Reinforcement Settings"), ("cover_settings", "Rebar Cover"), ("conn_settings", "Connection Settings"), ("mech_settings", "Mechanical Settings"), ("elec_settings", "Electrical Settings"),
    ("load_class", "Load Classifications"), ("demand_factors", "Demand Factors"), ("energy_settings", "Energy Settings"), ("space_types", "Building and Space Types"), ("area_volume", "Area and Volume Computations"),
    ("display_styles", "Analysis Display Styles"), ("coord_settings", "Coordination Settings"), ("property_data", "Property Line Data"), ("issues", "Issues"),
];
/// Commands that open a window of their own here.
const WINDOWS: &[(&str, &str)] = &[
    ("filters", "Filters"), ("phases", "Phases"), ("location", "Location and Sun"), ("sun_settings", "Location and Sun"), ("coordinates", "Coordinates"), ("position", "Position"),
    ("options", "Options"), ("view_extras", "Extras of This View"), ("shared_params", "Shared Parameters"), ("set_plane", "Work Plane"),
];
/// Commands that place an added kind the usual way: kind and type.
const PLACES: &[(&str, Kind, &str)] = &[
    ("area", Kind::Area, ""), ("area_line", Kind::AreaLine, ""), ("space", Kind::Space, ""), ("space_sep", Kind::SpaceSep, ""), ("ana_member", Kind::AnaMember, "Analytical Member"),
    ("ana_link", Kind::AnaMember, "Analytical Link"), ("support", Kind::Support, ""), ("load_point", Kind::PointLoad, ""), ("load_line", Kind::LineLoad, ""), ("load_area", Kind::AreaLoad, ""),
    ("duct_placeholder", Kind::Duct, "Duct Placeholder"), ("pipe_placeholder", Kind::Pipe, "Pipe Placeholder"), ("plumbing_equipment", Kind::MechEquip, "Water Heater 300 L"),
];

/// A table of results with a title and some lines of words.
#[derive(Clone, Default, Debug)]
pub struct Report {
    pub title: String,
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub notes: Vec<String>,
    /// elements a row is about
    pub ids: Vec<Vec<Id>>,
}
impl Report {
    pub fn new(title: &str, head: &[&str]) -> Report {
        Report { title: title.into(), head: head.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }
    pub fn row(&mut self, cells: &[String]) {
        self.rows.push(cells.to_vec());
        self.ids.push(vec![]);
    }
    pub fn row_of(&mut self, ids: &[Id], cells: &[String]) {
        self.rows.push(cells.to_vec());
        self.ids.push(ids.to_vec());
    }
    pub fn note(&mut self, s: impl ToString) {
        self.notes.push(s.to_string());
    }
    /// As a web page of its own.
    pub fn html(&self) -> String {
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let row = |r: &Vec<String>, c: &str| format!("<tr>{}</tr>\n", r.iter().map(|x| format!("<{c}>{}</{c}>", esc(x))).collect::<String>());
        let mut s = format!("<!doctype html><meta charset=\"utf-8\"><title>{0}</title><style>body{{font:14px Segoe UI,sans-serif;margin:2em}}table{{border-collapse:collapse}}td,th{{border:1px solid #bbb;padding:4px 8px;text-align:left}}th{{background:#eee}}</style><h1>{0}</h1>\n", esc(&self.title));
        s += "<table>\n";
        s += &row(&self.head, "th");
        s.extend(self.rows.iter().map(|r| row(r, "td")));
        s += "</table>\n";
        s.extend(self.notes.iter().map(|n| format!("<p>{}</p>\n", esc(n))));
        s
    }
    pub fn csv(&self) -> String {
        let line = |r: &Vec<String>| r.iter().map(|c| if c.contains([',', '"', '\n']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() }).collect::<Vec<_>>().join(",") + "\r\n";
        std::iter::once(&self.head).chain(&self.rows).map(line).collect()
    }
}

/// What the person set for the program itself (not for one project).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    pub user: String,
    /// the window: as the system is set, light or dark
    pub theme: crate::ui::Look,
    /// the paper of the drawings; "System" here means: like the window
    pub paper: crate::ui::Look,
    /// (how versions before the themes kept a dark paper)
    #[serde(skip_serializing)]
    pub dark: bool,
    pub wheel_speed: f64,
    /// save a copy next to the project every so many minutes (0: never)
    pub backup_minutes: f64,
    /// programs started from the Add-Ins tab: name and command
    pub tools: Vec<(String, String)>,
    pub scripts_ok: bool,
    /// assistants may use the window, how far they may go, and when the person is asked
    pub assist: bool,
    pub assist_may: crate::agent::Allow,
    pub assist_ask: crate::agent::Ask,
    /// shared and cloud-drive folders the person added, and the one in use
    pub places: Vec<String>,
    pub place: String,
    /// the assistant inside the window: its service and model (never a key)
    pub chat: crate::chat::ChatOpts,
    /// shared projects and watched files this computer has worked with, and the marks of
    /// project scripts it has run: a project from someone else that names other places is
    /// not let reach them, and its scripts do not run by themselves, until the person says so
    pub known: Vec<String>,
    /// projects opened or saved last, the newest first
    pub recent: Vec<String>,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { user: "User".into(), theme: Default::default(), paper: Default::default(), dark: false, wheel_speed: 1.0, backup_minutes: 0.0, tools: vec![], scripts_ok: true, assist: false, assist_may: crate::agent::Allow::All, assist_ask: crate::agent::Ask::Always, places: vec![], place: String::new(), chat: Default::default(), known: vec![], recent: vec![] }
    }
}
/// The folder the program keeps its own files in.
pub fn own_folder() -> Option<std::path::PathBuf> {
    opts_path().and_then(|p| p.parent().map(|p| p.to_path_buf()))
}
fn opts_path() -> Option<std::path::PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library").join("Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(base.join("BIMCraft").join("options.json"))
}
impl Opts {
    pub fn load() -> Opts {
        opts_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| Opts::read(&s)).unwrap_or_default()
    }
    pub fn read(s: &str) -> Opts {
        let mut o: Opts = serde_json::from_str(s).unwrap_or_default();
        if std::mem::take(&mut o.dark) {
            o.paper = crate::ui::Look::Dark;
        }
        o
    }
    pub fn save(&self) {
        if let Some(p) = opts_path().filter(|_| !crate::buttons::quiet()) {
            let _ = p.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(p, serde_json::to_string_pretty(self).unwrap_or_default());
        }
    }
}

/// What the windows of the added tools remember.
#[derive(Default)]
pub struct KitState {
    pub opts: Opts,
    pub pic: Id,
    pub report: Report,
    pub filter: usize,
    pub row: usize,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub text: String,
    pub tiles: bool,
    /// the drawings of the views beside the one in use, and what they were made from
    pub tile_cache: ((u64, Id), std::collections::HashMap<Id, std::rc::Rc<Vec<crate::render::Prim>>>),
    pub wheel: bool,
    pub last_backup: f64,
    pub look: crate::look::LookState,
    pub links: crate::links::LinksState,
    pub extra: crate::extras::ExtraState,
    pub team: crate::team::TeamState,
    pub dim: crate::follow::DimEdit,
    pub family: crate::family_ui::FamilyState,
    pub assist: crate::assist::AssistState,
    pub cloud: crate::cloud::CloudState,
    pub chat: crate::chat::ChatState,
    pub sys: crate::sysmenu::SysMenu,
    /// the person has said what to do with the changes: the window may close
    pub leave: bool,
}

impl App {
    /// Runs an added command; false when it is not one of them.
    pub fn kit_cmd(&mut self, id: &str, ctx: &egui::Context) -> bool {
        if self.start_step(id) {
            return true;
        }
        if let Some((_, k, ty)) = PLACES.iter().find(|p| p.0 == id) {
            match id {
                "duct_placeholder" => self.need_type(Kind::Duct, ty, 400.0, 300.0, 0.0, "Galvanised steel"),
                "pipe_placeholder" => self.need_type(Kind::Pipe, ty, 50.0, 50.0, 0.0, "Copper"),
                "plumbing_equipment" => self.need_type(Kind::MechEquip, ty, 600.0, 1500.0, 600.0, "Steel"),
                _ => self.doc.ensure_types(*k),
            }
            if !ty.is_empty() {
                self.cur_type.insert(*k, ty.to_string());
            }
            self.set_tool(Tool::Place(*k));
            self.tool_cmd = id.to_string();
            return true;
        }
        if let Some((_, name)) = TABLE_CMDS.iter().find(|t| t.0 == id) {
            self.kit.row = 0;
            self.dlg = Dlg::Kit(name);
            return true;
        }
        if let Some((_, name)) = WINDOWS.iter().find(|t| t.0 == id) {
            self.kit.text.clear();
            (self.kit.a, self.kit.b, self.kit.c) = (0.0, 0.0, 0.0);
            self.dlg = Dlg::Kit(name);
            return true;
        }
        if let Some(r) = crate::reports::run(id, &self.doc, &self.sel, self.active) {
            self.show_report(r);
            return true;
        }
        if id == "families" {
            self.open_families(None);
            return true;
        }
        self.look_cmd(id, ctx) || self.links_cmd(id) || self.team_cmd(id) || self.cloud_cmd(id) || self.chat_cmd(id) || self.extra_cmd(id) || self.act_cmd(id)
    }
    pub fn show_report(&mut self, r: Report) {
        self.status = r.notes.first().cloned().unwrap_or_else(|| r.title.clone());
        self.kit.report = r;
        self.dlg = Dlg::Kit("Report");
    }
    /// Commands that do their work at once.
    fn act_cmd(&mut self, id: &str) -> bool {
        let v = self.av();
        match id {
            "area_tag" => {
                self.set_tool(Tool::Tag(Some(Kind::Area)));
                self.tool_cmd = id.into();
            }
            "space_tag" => {
                self.set_tool(Tool::Tag(Some(Kind::Space)));
                self.tool_cmd = id.into();
            }
            "show_plane" => {
                self.doc.kit.show_plane = !self.doc.kit.show_plane;
                self.status = if self.doc.kit.show_plane { "The work plane shows in 3D views.".into() } else { "The work plane is hidden.".into() };
            }
            "plane_viewer" => {
                // a plan of the level the work plane belongs to, named for it
                let (l, off) = if self.doc.kit.plane.0 == 0 { (v.level, 0.0) } else { self.doc.kit.plane };
                let name = format!("Work Plane {} {}", self.doc.level_name(l), fmt_len(off, self.doc.units));
                let found = self.doc.views.iter().find(|x| x.name == name).map(|x| x.id);
                let i = found.unwrap_or_else(|| {
                    self.push_undo();
                    let i = self.doc.new_id();
                    self.doc.views.push(View { id: i, name, level: l, scale: self.doc.default_scale(), ..Default::default() });
                    i
                });
                self.open_view(i);
            }
            "show_mass" => {
                self.doc.kit.hide_mass = !self.doc.kit.hide_mass;
                self.status = if self.doc.kit.hide_mass { "Masses are hidden.".into() } else { "Masses show.".into() };
            }
            "smooth_ground" => {
                self.doc.kit.smooth_ground = !self.doc.kit.smooth_ground;
                self.status = if self.doc.kit.smooth_ground { "The ground is drawn without its triangles.".into() } else { "The ground shows its triangles.".into() };
            }
            "dependent" => {
                self.push_undo();
                let n = 1 + self.doc.views.iter().filter(|x| x.kit.parent == v.id).count();
                let i = self.doc.new_id();
                let parent = if v.kit.parent != 0 { v.kit.parent } else { v.id };
                self.doc.views.push(View { id: i, name: format!("{} - Dependent {}", v.name, n), kit: ViewKit { parent, ..Default::default() }, placed: vec![], ..v.clone() });
                self.open_view(i);
                self.status = "This view follows its parent: notes and settings are shared. Give it a crop or a scope box of its own.".into();
            }
            "area_plan" => {
                self.push_undo();
                let name = format!("{} - Area Plan", self.doc.level_name(v.level));
                let i = self.doc.views.iter().find(|x| x.name == name).map(|x| x.id).unwrap_or_else(|| {
                    let i = self.doc.new_id();
                    let off = [Kind::Furniture, Kind::Plumbing, Kind::MechEquip, Kind::Light, Kind::ElecFixture, Kind::Duct, Kind::Pipe, Kind::CableTray, Kind::Conduit, Kind::Room, Kind::Topo];
                    let mut kit = ViewKit::default();
                    kit.fill = "Areas by Name".into();
                    self.doc.views.push(View { id: i, name, level: v.level, scale: self.doc.default_scale(), hidden_kinds: off.into_iter().collect(), kit, ..Default::default() });
                    i
                });
                // boundaries along the outside walls, once
                if !self.doc.elems.iter().any(|e| e.kind == Kind::AreaLine && e.level == v.level) {
                    let segs: Vec<(P2, P2, f64)> = self.doc.elems.iter().filter(|e| e.level == v.level && matches!(e.kind, Kind::Wall | Kind::CurtainWall) && e.pts.len() >= 2).map(|e| (e.pts[0], e.pts[1], 0.0)).collect();
                    let mut sides: Vec<(P2, P2, u8)> = vec![];
                    for f in enclosed(&segs) {
                        for k in 0..f.len() {
                            let (a, b) = (f[k], f[(k + 1) % f.len()]);
                            match sides.iter_mut().find(|s| (s.0.dist(a) < 0.1 && s.1.dist(b) < 0.1) || (s.0.dist(b) < 0.1 && s.1.dist(a) < 0.1)) {
                                Some(s) => s.2 += 1,
                                None => sides.push((a, b, 1)),
                            }
                        }
                    }
                    for (a, b, n) in sides {
                        if n == 1 {
                            self.put(Kind::AreaLine, None, v.level, vec![a, b], |_| {});
                        }
                    }
                }
                self.open_view(i);
                self.status = "Area plan with boundaries along the outside walls. Add inner boundaries, then click inside with Area.".into();
            }
            "framing_elev" => {
                let Some(w) = self.sel.first().and_then(|i| self.doc.get(*i)).filter(|e| e.kind.geo() == Geo::Line && e.pts.len() >= 2).cloned() else {
                    self.status = "Select a wall, beam or brace first.".into();
                    return true;
                };
                self.push_undo();
                let n = 1 + self.doc.views.iter().filter(|x| x.name.starts_with("Framing Elevation")).count();
                let d = (w.pts[1] - w.pts[0]).norm();
                let mark = self.put(Kind::SectionMark, None, w.level, vec![w.pts[0] - d * 2.0 - d.perp() * 1.5, w.pts[1] + d * 2.0 - d.perp() * 1.5], |e| e.d = 4.0);
                let i = self.doc.new_id();
                let off = ALL_KINDS.iter().copied().filter(|k| !k.is_anno() && !matches!(k, Kind::Beam | Kind::Brace | Kind::StructColumn | Kind::Column | Kind::Wall | Kind::Floor | Kind::Foundation | Kind::WallFooting | Kind::Steel | Kind::Rebar)).collect();
                self.doc.views.push(View { id: i, kind: ViewKind::Section, name: format!("Framing Elevation {}", n), src: Some(mark), scale: self.doc.default_scale() * 0.5, hidden_kinds: off, ..Default::default() });
                self.open_view(i);
            }
            "guide_grid" => {
                if v.kind != ViewKind::Sheet {
                    self.status = "Open a sheet first.".into();
                    return true;
                }
                if self.doc.kit.guide < 0.01 {
                    self.doc.kit.guide = mm(50.0);
                }
                if let Some(x) = self.doc.view_mut(v.id) {
                    x.kit.guide = !x.kit.guide;
                }
                self.status = "A light grid to line views up with; spacing under Extras of This View.".into();
            }
            "column_schedule" => self.column_schedule(),
            "note_block" => {
                self.push_undo();
                let i = self.doc.new_id();
                self.doc.views.push(View { id: i, kind: ViewKind::Schedule, name: "Note Block".into(), scale: 1.0, sched_kind: Some(Kind::Symbol), ..Default::default() });
                self.open_view(i);
            }
            "detail_group" => {
                let ids: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).map(|e| e.kind.is_anno()).unwrap_or(false)).collect();
                if ids.len() < 2 {
                    self.status = "Select two or more notes or lines first.".into();
                    return true;
                }
                self.push_undo();
                self.group_up(&ids);
                self.status = format!("Grouped {} notes and lines.", ids.len());
            }
            "assembly" => {
                let ids: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).map(|e| !e.kind.is_anno()).unwrap_or(false)).collect();
                if ids.is_empty() {
                    self.status = "Select the elements of the assembly first.".into();
                    return true;
                }
                self.push_undo();
                let n = 1 + self.doc.views.iter().filter(|x| x.name.starts_with("Assembly")).count();
                let name = format!("Assembly {}", n);
                for i in &ids {
                    if let Some(e) = self.doc.get_mut(*i) {
                        e.set_prop("Assembly", &name);
                    }
                }
                self.group_up(&ids);
                let others = self.doc.elems.iter().filter(|e| !ids.contains(&e.id) && !e.host.map(|h| ids.contains(&h)).unwrap_or(false)).map(|e| e.id).collect();
                let i = self.doc.new_id();
                self.doc.views.push(View { id: i, kind: ViewKind::ThreeD, name: name.clone(), style: 2, hidden_elems: others, ..Default::default() });
                self.open_view(i);
                self.status = format!("{} of {} element(s), with a 3D view of its own.", name, ids.len());
            }
            "reveal_obstacles" => {
                use Kind::*;
                self.sel = self.doc.elems.iter().filter(|e| e.level == v.level && !e.demolished && matches!(e.kind, Wall | CurtainWall | Column | StructColumn | Furniture | Plumbing | MechEquip | ElecEquip)).map(|e| e.id).collect();
                self.status = format!("{} things on this level stand in the way of people. They are selected.", self.sel.len());
            }
            "flow_arrows" => {
                if let Some(x) = self.doc.view_mut(v.id) {
                    x.kit.flow = !x.kit.flow;
                }
            }
            "check_spelling" => {
                let r = self.spelling();
                self.show_report(r);
            }
            "tab_views" => {
                self.kit.tiles = false;
                self.status = "One view at a time; the others are tabs above it.".into();
            }
            "switch_windows" => {
                let at = self.open.iter().position(|i| *i == self.active).unwrap_or(0);
                if let Some(next) = self.open.get((at + 1) % self.open.len().max(1)).copied().filter(|n| *n != self.active) {
                    self.open_view(next);
                } else {
                    self.status = "Only one view is open.".into();
                }
            }
            "tile_views" => {
                self.kit.tiles = !self.kit.tiles;
                self.status = if self.kit.tiles { "The other open views show beside this one; click one to work in it.".into() } else { "One view at a time.".into() };
            }
            "canvas_theme" => {
                use crate::ui::Look;
                self.kit.opts.paper = if crate::ui::dark_paper() { Look::Light } else { Look::Dark };
                self.status = format!("The drawings have a {} background now. Options can let them follow the window again.", self.kit.opts.paper.name().to_lowercase());
                if self.shot.is_none() {
                    self.kit.opts.save();
                }
            }
            "theme_system" | "theme_light" | "theme_dark" => {
                if let Some(l) = crate::ui::Look::ALL.iter().find(|l| l.2 == id) {
                    self.kit.opts.theme = l.0;
                    self.status = format!("Theme: {}.", l.1);
                }
                if self.shot.is_none() {
                    self.kit.opts.save();
                }
            }
            "nav_wheel" => self.kit.wheel = !self.kit.wheel,
            "gray_worksets" => {
                let me = self.kit.opts.user.clone();
                let mine: Vec<String> = self.doc.table("Worksets").iter().filter(|r| r[1].is_empty() || r[1] == me).map(|r| r[0].clone()).collect();
                let grey: Vec<Id> = self.doc.elems.iter().filter(|e| !e.prop("Workset").is_empty() && !mine.iter().any(|m| m == e.prop("Workset"))).map(|e| e.id).collect();
                self.push_undo();
                let n = grey.len();
                if let Some(x) = self.doc.view_mut(v.id) {
                    let on = x.looks.iter().any(|l| l.1.half && grey.contains(&l.0));
                    x.looks.retain(|l| !(l.1.half && grey.contains(&l.0)));
                    if !on {
                        x.looks.extend(grey.into_iter().map(|i| (i, Look { half: true, ..Default::default() })));
                    }
                }
                self.status = format!("{} element(s) belong to other people's worksets.", n);
            }
            "convert_sketch" => {
                // lines drawn in a plan that close a loop become a body
                let lines: Vec<(P2, P2, f64)> = self.sel.iter().filter_map(|i| self.doc.get(*i)).filter(|e| matches!(e.kind, Kind::ModelLine | Kind::DetailLine) && e.pts.len() >= 2).map(|e| (e.pts[0], e.pts[1], 0.0)).collect();
                let faces = enclosed(&lines);
                if faces.is_empty() {
                    self.status = "Select lines that close an outline first.".into();
                    return true;
                }
                self.push_undo();
                let ids: Vec<Id> = faces.into_iter().map(|f| self.put(Kind::InPlace, None, v.level, f, |_| {})).collect();
                self.status = format!("Made {} solid(s) from the lines; set the height in Properties.", ids.len());
                self.sel = ids;
            }
            "ana_auto" => self.analytical_model(),
            "rail_path" => self.start_step("stair_rails").then_some(()).unwrap_or(()),
            _ => return false,
        }
        true
    }
    /// Lines and panels for the structure: beams, braces and columns become members whose
    /// ends meet, floors and walls become panels.
    fn analytical_model(&mut self) {
        self.push_undo();
        let old: Vec<Id> = self.doc.elems.iter().filter(|e| matches!(e.kind, Kind::AnaMember | Kind::AnaPanel) && e.comments == "From the building").map(|e| e.id).collect();
        self.doc.remove(&old);
        let reach = mm(self.doc.setting_num("Structural Settings", "Join members closer than (mm)", 1, 300.0));
        let cols: Vec<P2> = self.doc.elems.iter().filter(|e| e.kind == Kind::StructColumn && !e.pts.is_empty()).map(|e| e.pts[0]).collect();
        let snap = |p: P2| cols.iter().copied().filter(|c| c.dist(p) < reach).min_by(|a, b| a.dist(p).total_cmp(&b.dist(p))).unwrap_or(p);
        let list: Vec<Element> = self.doc.elems.iter().filter(|e| e.structural || matches!(e.kind, Kind::Beam | Kind::Brace | Kind::StructColumn)).cloned().collect();
        let (mut m, mut p) = (0, 0);
        for e in list {
            let (z0, z1) = self.doc.z_range(&e);
            let base = self.doc.elev(e.level);
            let host = e.id;
            let own = |x: &mut Element| {
                x.comments = "From the building".into();
                x.set_prop("Of", host);
                x.set_prop("Section", &e.ty);
            };
            match e.kind {
                Kind::Beam if e.pts.len() >= 2 => {
                    self.put(Kind::AnaMember, Some("Analytical Member"), e.level, vec![snap(e.pts[0]), snap(e.pts[1])], |x| {
                        own(x);
                        x.off = z1 - base;
                        x.set_prop("Rise (mm)", e.prop("Rise (mm)"));
                    });
                    m += 1;
                }
                Kind::StructColumn | Kind::Column if !e.pts.is_empty() => {
                    self.put(Kind::AnaMember, Some("Analytical Member"), e.level, vec![e.pts[0], e.pts[0]], |x| {
                        own(x);
                        x.off = z0 - base;
                        x.set_prop("Rise (mm)", ((z1 - z0) / MM).round());
                    });
                    m += 1;
                }
                Kind::Brace if e.pts.len() >= 2 => {
                    self.put(Kind::AnaMember, Some("Analytical Member"), e.level, vec![snap(e.pts[0]), snap(e.pts[1])], |x| {
                        own(x);
                        x.off = z0 - base;
                        x.set_prop("Rise (mm)", ((z1 - z0) / MM).round());
                    });
                    m += 1;
                }
                Kind::Floor if e.pts.len() >= 3 => {
                    self.put(Kind::AnaPanel, None, e.level, e.pts.clone(), |x| {
                        own(x);
                        x.off = (z0 + z1) * 0.5 - base;
                    });
                    p += 1;
                }
                _ => {}
            }
        }
        self.status = format!("Made {} analytical member(s) and {} panel(s). Run it again after changes.", m, p);
    }
    /// A drafting view with every structural column drawn between the levels.
    fn column_schedule(&mut self) {
        let mut cols: Vec<Element> = self.doc.elems.iter().filter(|e| matches!(e.kind, Kind::StructColumn | Kind::Column) && !e.pts.is_empty() && !e.linked).cloned().collect();
        if cols.is_empty() {
            self.status = "The project has no columns.".into();
            return;
        }
        self.push_undo();
        let at = |d: &Doc, p: P2| -> String {
            let near = |vertical: bool| d.grids.iter().filter(|g| ((g.b - g.a).norm().x.abs() < 0.5) == vertical).min_by(|a, b| line_dist(p, a.a, a.b).total_cmp(&line_dist(p, b.a, b.b))).filter(|g| line_dist(p, g.a, g.b) < 2.0).map(|g| g.name.clone());
            match (near(true), near(false)) {
                (Some(a), Some(b)) => format!("{}-{}", a, b),
                (Some(a), None) | (None, Some(a)) => a,
                _ => "-".into(),
            }
        };
        let doc = self.doc.clone();
        cols.sort_by(|a, b| natural_cmp(&at(&doc, a.pts[0]), &at(&doc, b.pts[0])));
        let mut spots: Vec<(P2, Vec<Element>)> = vec![];
        for c in cols {
            match spots.iter_mut().find(|s| s.0.dist(c.pts[0]) < 0.5) {
                Some(s) => s.1.push(c),
                None => spots.push((c.pts[0], vec![c])),
            }
        }
        let n = 1 + self.doc.views.iter().filter(|x| x.name.starts_with("Graphical Column Schedule")).count();
        let id = self.doc.new_id();
        self.doc.views.push(View { id, kind: ViewKind::Drafting, name: format!("Graphical Column Schedule {}", n), scale: 100.0, ..Default::default() });
        let was = self.active;
        self.active = id;
        let wide = 8.0;
        let total = wide * spots.len() as f64;
        let levels = self.doc.levels.clone();
        let low = levels.iter().map(|l| l.elev).fold(f64::MAX, f64::min) - 4.0;
        for l in &levels {
            self.put(Kind::DetailLine, None, 0, vec![p2(-8.0, l.elev), p2(total, l.elev)], |e| e.flip = true);
            self.put(Kind::Text, None, 0, vec![p2(-8.0, l.elev + 1.0)], |e| e.text = format!("{}  {}", l.name, fmt_len(l.elev, doc.units)));
        }
        for (i, (p, list)) in spots.iter().enumerate() {
            let x = (i as f64 + 0.5) * wide;
            for c in list {
                let (z0, z1) = doc.z_range(c);
                let w = c.w.max(0.5) * 0.5;
                for (a, b) in [(p2(x - w, z0), p2(x - w, z1)), (p2(x + w, z0), p2(x + w, z1)), (p2(x - w, z0), p2(x + w, z0)), (p2(x - w, z1), p2(x + w, z1))] {
                    self.put(Kind::DetailLine, None, 0, vec![a, b], |e| e.w = 4.0);
                }
                self.put(Kind::Text, None, 0, vec![p2(x + w + 0.4, (z0 + z1) * 0.5)], |e| {
                    e.text = c.ty.clone();
                    e.rot = std::f64::consts::FRAC_PI_2;
                    e.h = mm(2.0);
                });
            }
            let name = at(&doc, *p);
            self.put(Kind::Text, None, 0, vec![p2(x - 1.0, low)], |e| e.text = name);
        }
        self.active = was;
        self.open_view(id);
        self.status = format!("{} column position(s) drawn between the levels.", spots.len());
    }
    /// Words in the notes that Windows' own word list does not know cannot be asked for here:
    /// words used once and close to a word used often are the likely slips.
    fn spelling(&self) -> Report {
        use std::collections::HashMap;
        let mut seen: HashMap<String, Vec<Id>> = HashMap::new();
        let mut add = |s: &str, id: Id| {
            for w in s.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() > 3) {
                seen.entry(w.to_lowercase()).or_default().push(id);
            }
        };
        for e in &self.doc.elems {
            if matches!(e.kind, Kind::Text | Kind::ModelText | Kind::Room | Kind::Space) {
                add(&e.text, e.id);
            }
        }
        let mut known: HashMap<String, usize> = WORDS.split_whitespace().map(|w| (w.to_string(), 3)).collect();
        for t in &self.doc.types {
            for w in t.name.split(|c: char| !c.is_alphabetic()) {
                known.insert(w.to_lowercase(), 3);
            }
        }
        for (w, ids) in &seen {
            if ids.len() >= 3 {
                known.insert(w.clone(), ids.len());
            }
        }
        let mut r = Report::new("Check Spelling", &["Word", "Perhaps", "Used"]);
        let mut list: Vec<(&String, &Vec<Id>)> = seen.iter().filter(|(w, _)| !known.contains_key(*w) && !known.contains_key(w.trim_end_matches('s'))).collect();
        list.sort();
        for (w, ids) in list {
            let best = known.keys().map(|k| (letters_apart(w, k), k)).filter(|x| x.0 <= 1 + w.chars().count() / 5).min();
            if let Some((_, k)) = best {
                r.row_of(ids, &[w.clone(), k.clone(), ids.len().to_string()]);
            }
        }
        r.note(format!("{} word(s) look like slips. The check knows common building words and the words your project uses often, not a whole dictionary.", r.rows.len()));
        r
    }
}
/// Common words of building drawings the spelling check starts from.
const WORDS: &str = "above access acoustic adjacent align aluminium aluminum anchor area balcony bathroom beam bearing bedroom below block board bottom boundary brick bridge building cabinet ceiling cement centre center chimney clear closet column concrete conduit construction contractor corner corridor cover curtain deck depth detail dimension dining distance door downpipe drain drawing drawings duct edge electrical elevation elevator entrance entry equipment exhaust existing exit exposed exterior fence finish finished fire first fixture flashing floor foundation frame framing garage garden general glass glazing grade gravel ground gypsum hall handrail hatch heating height install installation insulation interior joint kitchen landing laundry layout left level lighting line living lobby location manufacturer masonry material mechanical membrane metal minimum maximum mirror mounted note notes office opening outlet outside paint painted panel parking partition pattern paving pipe plan plans plaster plate plumbing plywood porch pressure provide railing ramp refer reference refrigerator reinforced reinforcement remove replace required right roof room safety scale schedule screen section sheet shelf shower siding sill site sketch slab slope specification sprinkler square stair stairs steel storage street structural structure supply support surface suspended switch telephone terrace tile timber toilet tread trim typical under unless utility valve vapour ventilation verify vertical wall walls washing water waterproof weather weld window windows wood working";
/// How many letters have to change to make one word the other.
pub fn letters_apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut last = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let keep = row[j];
            row[j] = (last + (a[i - 1] != b[j - 1]) as usize).min(row[j] + 1).min(row[j - 1] + 1);
            last = keep;
        }
    }
    row[b.len()]
}
fn line_dist(p: P2, a: P2, b: P2) -> f64 {
    (p - a).cross((b - a).norm()).abs()
}

/// Works out the global parameters: values in order, formulas from the names they use.
pub fn globals(doc: &Doc) -> std::collections::BTreeMap<String, f64> {
    let t = doc.table("Global Parameters");
    let mut m = std::collections::BTreeMap::new();
    for _ in 0..4 {
        for r in &t {
            let formula = r.get(2).map(|s| s.trim()).unwrap_or("");
            let x = if formula.is_empty() { r.get(1).and_then(|s| s.trim().parse().ok()) } else { crate::script::number(formula, &m) };
            if let Some(x) = x {
                m.insert(r[0].clone(), x);
            }
        }
    }
    m
}
impl Doc {
    /// Gives elements that follow a global parameter its present value.
    pub fn apply_globals(&mut self) -> usize {
        let m = globals(self);
        let mut n = 0;
        for e in &mut self.elems {
            for (field, what) in [("Width", 0), ("Height", 1), ("Offset", 2)] {
                let Some(x) = e.props.get(&format!("{} follows", field)).and_then(|g| m.get(g)) else { continue };
                let slot = match what {
                    0 => &mut e.w,
                    1 => &mut e.h,
                    _ => &mut e.off,
                };
                if (*slot - mm(*x)).abs() > 1e-9 {
                    *slot = mm(*x);
                    n += 1;
                }
                if what == 1 && matches!(e.kind, Kind::Wall | Kind::CurtainWall) {
                    e.top = None;
                }
            }
        }
        n
    }
}

fn color_cell(ui: &mut egui::Ui, s: &mut String) -> bool {
    let mut c = color_text(s).unwrap_or([255; 3]);
    ui.horizontal(|ui| {
        let mut ch = ui.color_edit_button_srgb(&mut c).changed();
        if ch {
            *s = format!("{},{},{}", c[0], c[1], c[2]);
        }
        if !s.is_empty() && ui.small_button("x").on_hover_text("As usual").clicked() {
            s.clear();
            ch = true;
        }
        ch
    })
    .inner
}

impl App {
    pub fn kit_dialog(&mut self, ui: &mut egui::Ui, which: &'static str, close: &mut bool) {
        let u = self.doc.units;
        if let Some(d) = DEFS.iter().find(|d| d.name == which) {
            return self.table_dialog(ui, d, close);
        }
        match which {
            "Families" => self.family_dialog(ui),
            "Report" => self.report_dialog(ui),
            "Filters" => self.filter_dialog(ui),
            "Phases" => {
                ui.label("Phases of work, earliest first. Views and elements choose theirs in Properties.");
                let mut gone = None;
                for (i, p) in self.doc.phases.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}", i + 1));
                        ui.add(egui::TextEdit::singleline(p).desired_width(220.0));
                        if ui.small_button("Delete").clicked() {
                            gone = Some(i);
                        }
                    });
                }
                if let Some(i) = gone {
                    self.doc.phases.remove(i);
                    let n = i as u8 + 1;
                    let fix = |p: &mut u8| *p = if *p == n { 0 } else if *p > n { *p - 1 } else { *p };
                    self.doc.elems.iter_mut().for_each(|e| {
                        fix(&mut e.phase);
                        fix(&mut e.gone);
                    });
                    self.doc.views.iter_mut().for_each(|v| fix(&mut v.phase));
                }
                ui.horizontal(|ui| {
                    if ui.button("Add").clicked() {
                        let n = self.doc.phases.len();
                        self.doc.phases.push(["Existing", "New Construction"].get(n).map(|s| s.to_string()).unwrap_or(format!("Phase {}", n + 1)));
                    }
                    for (i, p) in self.doc.phases.clone().iter().enumerate().take(6) {
                        if !self.sel.is_empty() && ui.button(format!("Selection: made in {}", p)).clicked() {
                            for s in self.sel.clone() {
                                if let Some(e) = self.doc.get_mut(s) {
                                    e.phase = i as u8 + 1;
                                }
                            }
                        }
                    }
                });
                if self.doc.phase_filters.is_empty() && ui.button("Add the usual phase filters").clicked() {
                    // (the five of the original's own starting project, as its Phasing window lists them)
                    self.doc.phase_filters = vec![("Show All".into(), [1, 2, 2, 2]), ("Show Complete".into(), [1, 1, 0, 0]), ("Show Demolition".into(), [0, 2, 2, 0]), ("Show New + Existing".into(), [1, 2, 0, 0]), ("Show Only Current Phase".into(), [1, 0, 0, 0])];
                }
            }
            "Location and Sun" => {
                let p = &mut self.doc.kit.place;
                egui::ComboBox::from_label("City").selected_text(p.name.clone()).show_ui(ui, |ui| {
                    for (name, lat, lon, zone) in CITIES {
                        if ui.selectable_label(p.name == *name, *name).clicked() {
                            (p.name, p.lat, p.lon, p.zone) = (name.to_string(), *lat, *lon, *zone);
                        }
                    }
                });
                let mut north = p.north.to_degrees();
                egui::Grid::new("place").num_columns(2).show(ui, |ui| {
                    for (l, x, lo, hi) in [("Latitude (° north)", &mut p.lat, -90.0, 90.0), ("Longitude (° east)", &mut p.lon, -180.0, 180.0), ("Hours ahead of Greenwich", &mut p.zone, -12.0, 14.0), ("True north turned by (°)", &mut north, -180.0, 180.0), ("Hour of the day", &mut p.hour, 0.0, 24.0)] {
                        ui.label(l);
                        ui.add(egui::DragValue::new(x).speed(0.1).range(lo..=hi));
                        ui.end_row();
                    }
                    ui.label("Month / Day");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut p.month).range(1..=12));
                        ui.add(egui::DragValue::new(&mut p.day).range(1..=31));
                    });
                    ui.end_row();
                });
                p.north = north.to_radians();
                let (alt, az) = crate::look::sun_at(p, p.hour);
                ui.label(if alt > 0.0 { format!("The sun stands {:.0}° high, {:.0}° from north.", alt.to_degrees(), az.to_degrees()) } else { "The sun is below the horizon.".into() });
            }
            "Coordinates" => {
                let s = &mut self.doc.kit.place.shared;
                ui.label("Shared coordinates of the project's zero point:");
                egui::Grid::new("coords").num_columns(2).show(ui, |ui| {
                    for (i, l) in ["East", "North", "Height"].iter().enumerate() {
                        ui.label(*l);
                        crate::ui::len_edit(ui, &mut s[i], u);
                        ui.end_row();
                    }
                });
                if let Some(p) = self.sel.first().and_then(|i| self.doc.get(*i)).and_then(|e| e.pts.first().copied()) {
                    let q = p.rot(-self.doc.kit.place.north);
                    let s = self.doc.kit.place.shared;
                    ui.label(format!("Selected element: E {}   N {}", fmt_len(q.x + s[0], u), fmt_len(q.y + s[1], u)));
                } else {
                    ui.label("Select an element to read its shared coordinates here.");
                }
                ui.horizontal(|ui| {
                    if ui.button("Acquire from a project...").clicked() {
                        self.acquire_place();
                    }
                    if ui.button("Publish to a project...").clicked() {
                        self.publish_place();
                    }
                });
            }
            "Position" => {
                ui.label("Moves the whole project, or turns north.");
                ui.horizontal(|ui| {
                    ui.label("Move east / north:");
                    crate::ui::len_edit(ui, &mut self.kit.a, u);
                    crate::ui::len_edit(ui, &mut self.kit.b, u);
                    if ui.button("Relocate").clicked() {
                        let d = p2(self.kit.a, self.kit.b);
                        self.whole_project(Xf::Move(d));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Angle (°):");
                    ui.add(egui::DragValue::new(&mut self.kit.c).speed(0.5));
                    if ui.button("Rotate True North").clicked() {
                        self.doc.kit.place.north += self.kit.c.to_radians();
                    }
                    if ui.button("Rotate Project North").clicked() {
                        // the building turns on the drawing; true north turns with it
                        let a = self.kit.c.to_radians();
                        self.whole_project(Xf::Rot(p2(0.0, 0.0), a));
                        self.doc.kit.place.north += a;
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Mirror Project left-right").clicked() {
                        self.whole_project(Xf::Mirror(p2(0.0, 0.0), p2(0.0, 1.0)));
                    }
                    if ui.button("Mirror Project up-down").clicked() {
                        self.whole_project(Xf::Mirror(p2(0.0, 0.0), p2(1.0, 0.0)));
                    }
                });
            }
            "Options" => {
                let mut o = self.kit.opts.clone();
                egui::Grid::new("opts").num_columns(2).show(ui, |ui| {
                    ui.label("User name (shown to your team)");
                    ui.text_edit_singleline(&mut o.user);
                    ui.end_row();
                    ui.label("Theme");
                    ui.horizontal(|ui| {
                        for (look, name, _) in crate::ui::Look::ALL {
                            ui.selectable_value(&mut o.theme, look, name);
                        }
                    });
                    ui.end_row();
                    ui.label("Background of the drawings");
                    ui.horizontal(|ui| {
                        for (look, name, _) in crate::ui::Look::ALL {
                            ui.selectable_value(&mut o.paper, look, if look == crate::ui::Look::System { "Same as the Window" } else { name });
                        }
                    });
                    ui.end_row();
                    ui.label("Wheel zoom speed");
                    ui.add(egui::DragValue::new(&mut o.wheel_speed).speed(0.05).range(0.2..=4.0));
                    ui.end_row();
                    ui.label("Back up every ... minutes (0: never)");
                    ui.add(egui::DragValue::new(&mut o.backup_minutes).speed(1.0).range(0.0..=240.0));
                    ui.end_row();
                });
                if o != self.kit.opts {
                    self.kit.opts = o;
                    if self.shot.is_none() {
                        self.kit.opts.save();
                    }
                }
            }
            "Shared Parameters" => {
                ui.label("A list of extra values that several projects share, kept in a text file: one name, its kind of value and its category on each line.");
                ui.horizontal(|ui| {
                    if ui.button("Load from file...").clicked() {
                        if let Some(s) = crate::buttons::FileDialog::new().add_filter("Text", &["txt", "csv"]).pick_file().and_then(|p| std::fs::read_to_string(p).ok()) {
                            let mut t = self.doc.table("Project Parameters");
                            for l in s.lines().filter(|l| !l.trim().is_empty()) {
                                let mut c: Vec<String> = l.split(['\t', ',', ';']).map(|x| x.trim().to_string()).collect();
                                c.resize(3, String::new());
                                if !t.iter().any(|r| r[0] == c[0]) {
                                    t.push(c);
                                }
                            }
                            self.doc.kit.tables.insert("Project Parameters".into(), t);
                        }
                    }
                    if ui.button("Save to file...").clicked() {
                        if let Some(p) = crate::buttons::FileDialog::new().add_filter("Text", &["txt"]).set_file_name("Shared Parameters.txt").save_file() {
                            let s: String = self.doc.table("Project Parameters").iter().map(|r| r.join("\t") + "\r\n").collect();
                            self.status = match std::fs::write(&p, s) {
                                Ok(_) => "Saved the list.".into(),
                                Err(e) => format!("Could not save it: {}", e),
                            };
                        }
                    }
                    if ui.button("Edit the list").clicked() {
                        self.dlg = Dlg::Kit("Project Parameters");
                    }
                });
            }
            "Work Plane" => {
                let here = self.av().level;
                let mut l = if self.doc.kit.plane.0 == 0 { here } else { self.doc.kit.plane.0 };
                let mut off = self.doc.kit.plane.1;
                ui.label("New building elements of this level start at the work plane.");
                egui::ComboBox::from_label("Level").selected_text(self.doc.level_name(l)).show_ui(ui, |ui| {
                    for x in &self.doc.levels {
                        ui.selectable_value(&mut l, x.id, &x.name);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Height above the level:");
                    crate::ui::len_edit(ui, &mut off, u);
                });
                // (only looking at it changes nothing)
                if l != here || off != 0.0 || self.doc.kit.plane.0 != 0 {
                    self.doc.kit.plane = (l, off);
                }
                ui.checkbox(&mut self.doc.kit.show_plane, "Show it in 3D views");
                if ui.button("Back to the level itself").clicked() {
                    self.doc.kit.plane = (0, 0.0);
                }
            }
            "Extras of This View" => {
                let v = self.av();
                let mut k = v.kit.clone();
                let boxes: Vec<(Id, String)> = self.doc.elems.iter().filter(|e| e.kind == Kind::ScopeBox).map(|e| (e.id, e.text.clone())).collect();
                egui::ComboBox::from_label("Cut to scope box").selected_text(boxes.iter().find(|b| b.0 == k.scope).map(|b| b.1.as_str()).unwrap_or("None")).show_ui(ui, |ui| {
                    ui.selectable_value(&mut k.scope, 0, "None");
                    for (i, n) in &boxes {
                        ui.selectable_value(&mut k.scope, *i, n);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Colour fill:");
                    ui.add(egui::TextEdit::singleline(&mut k.fill).hint_text("Rooms by Name"));
                });
                ui.checkbox(&mut k.flow, "Flow arrows on ducts and pipes");
                let options: Vec<String> = self.doc.table("Design Options").iter().map(|r| format!("{}: {}", r[0], r[1])).collect();
                egui::ComboBox::from_label("Design option").selected_text(if k.option.is_empty() { "Main options" } else { &k.option }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut k.option, String::new(), "Main options");
                    for o in &options {
                        ui.selectable_value(&mut k.option, o.clone(), o);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Guide grid spacing:");
                    crate::ui::len_edit(ui, &mut self.doc.kit.guide, u);
                });
                ui.horizontal(|ui| {
                    if ui.add_enabled(!k.linework.is_empty(), egui::Button::new("Reset changed lines")).clicked() {
                        k.linework.clear();
                    }
                    if ui.add_enabled(!k.displaced.is_empty(), egui::Button::new("Put displaced elements back")).clicked() {
                        k.displaced.clear();
                    }
                    if ui.add_enabled(!k.profiles.is_empty(), egui::Button::new("Reset cut profiles")).clicked() {
                        k.profiles.clear();
                    }
                });
                let f = self.doc.kit.findings.iter().filter(|f| f.view == v.id).count();
                if ui.add_enabled(f > 0, egui::Button::new("Remove the coloured results")).clicked() {
                    self.doc.kit.findings.retain(|f| f.view != v.id);
                }
                if k != v.kit {
                    if let Some(x) = self.doc.view_mut(v.id) {
                        x.kit = k;
                    }
                }
            }
            _ => {
                if !(self.look_dialog(ui, which, close) || self.links_dialog(ui, which, close) || self.team_dialog(ui, which, close) || self.cloud_dialog(ui, which, close) || self.extra_dialog(ui, which, close)) {
                    *close = true;
                }
            }
        }
    }
    /// Moves, turns or mirrors everything in the building.
    pub fn whole_project(&mut self, xf: Xf) {
        let ids: Vec<Id> = self.doc.elems.iter().filter(|e| !e.kind.is_anno() && e.kind.geo() != Geo::Hosted).map(|e| e.id).chain(self.doc.grids.iter().map(|g| g.id)).collect();
        let Some(v) = self.doc.views.iter().find(|v| v.kind == ViewKind::Plan).cloned() else { return };
        // pins hold elements against single changes, not against moving the project
        let pins: Vec<Id> = self.doc.elems.iter().filter(|e| e.pinned).map(|e| e.id).collect();
        self.doc.elems.iter_mut().for_each(|e| e.pinned = false);
        self.xform(&ids, xf, &v, false);
        // notes of plans go along
        let plans: Vec<Id> = self.doc.views.iter().filter(|v| v.kind.is_plan()).map(|v| v.id).collect();
        for p in plans {
            let notes: Vec<Id> = self.doc.elems.iter().filter(|e| e.kind.is_anno() && e.view == Some(p)).map(|e| e.id).collect();
            if let Some(v) = self.doc.view(p).cloned() {
                self.xform(&notes, xf, &v, false);
            }
        }
        for i in pins {
            if let Some(e) = self.doc.get_mut(i) {
                e.pinned = true;
            }
        }
        self.cams.clear();
        self.status = "Changed the whole project.".into();
    }
    fn table_dialog(&mut self, ui: &mut egui::Ui, d: &'static Def, _close: &mut bool) {
        if !d.note.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(d.note).color(crate::ui::grey_text())).wrap());
        }
        let own = self.doc.kit.tables.contains_key(d.name);
        let mut rows = self.doc.table(d.name);
        let mut changed = false;
        let mut gone = None;
        let mut give: Option<String> = None;
        let picked = self.sel.len();
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            egui::Grid::new(("table", d.name)).num_columns(d.cols.len() + 2).striped(true).show(ui, |ui| {
                for c in d.cols {
                    ui.strong(c.trim_end_matches('?'));
                }
                ui.end_row();
                for (i, r) in rows.iter_mut().enumerate() {
                    r.resize(d.cols.len(), String::new());
                    for (k, c) in d.cols.iter().enumerate() {
                        if d.fixed && k == 0 {
                            ui.label(&r[0]);
                        } else if c.ends_with('?') {
                            let mut on = r[k] == "Yes";
                            if ui.checkbox(&mut on, "").changed() {
                                r[k] = if on { "Yes" } else { "No" }.into();
                                changed = true;
                            }
                        } else if c.contains("Colour") {
                            changed |= color_cell(ui, &mut r[k]);
                        } else {
                            let w = if d.cols.len() == 2 && k == 1 { 240.0 } else { 120.0 };
                            // (the rules of railings are long: their columns keep a width of their own)
                            let wide = if d.name == crate::rails::TABLE { [130.0, 70.0, 120.0, 280.0, 60.0, 110.0].get(k).copied() } else { None };
                            changed |= match wide {
                                Some(w) => ui.add(egui::TextEdit::singleline(&mut r[k]).desired_width(w).min_size(egui::vec2(w, 0.0))).changed(),
                                None => ui.add(egui::TextEdit::singleline(&mut r[k]).desired_width(w)).changed(),
                            };
                        }
                    }
                    if !d.fixed && ui.small_button("Delete").clicked() {
                        gone = Some(i);
                    }
                    if !d.gives.is_empty() && picked > 0 && ui.small_button("Give to Selection").clicked() {
                        give = Some(if d.name == "Design Options" { format!("{}: {}", r[0], r[1]) } else { r[0].clone() });
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(i) = gone {
            rows.remove(i);
            changed = true;
        }
        ui.horizontal(|ui| {
            if !d.fixed && ui.button("Add").clicked() {
                let mut r: Vec<String> = d.cols.iter().map(|c| if c.ends_with('?') { "No".to_string() } else { String::new() }).collect();
                match d.name {
                    "Revisions" => r[0] = (rows.len() + 1).to_string(),
                    "Worksets" => (r[0], r[2]) = (format!("Workset{}", rows.len()), "Yes".into()),
                    "Design Options" => {
                        r[0] = rows.last().map(|x| x[0].clone()).unwrap_or("Option Set 1".into());
                        r[1] = format!("Option {}", rows.iter().filter(|x| x[0] == r[0]).count() + 1);
                        if rows.iter().all(|x| x[0] != r[0]) {
                            r[2] = "Yes".into();
                        }
                    }
                    "Issues" => (r[0], r[2], r[3]) = ("New issue".into(), "Open".into(), self.sel.first().map(|i| i.to_string()).unwrap_or_default()),
                    _ => r[0] = format!("New {}", rows.len() + 1),
                }
                rows.push(r);
                changed = true;
            }
            if own && ui.button("Back to usual").clicked() {
                self.doc.kit.tables.remove(d.name);
                changed = false;
            }
            match d.name {
                "Dimension Types" if ui.button("Make Types").clicked() => {
                    for r in &rows {
                        let h = r[1].trim().parse().unwrap_or(2.5);
                        self.doc.types.retain(|t| !(t.kind == Kind::Dim && t.name == r[0]));
                        self.need_type(Kind::Dim, &r[0], 0.0, h, 0.0, "");
                    }
                    for e in self.sel.clone() {
                        if let (Some(e), Some(r)) = (self.doc.get_mut(e).filter(|e| e.kind == Kind::Dim), rows.first()) {
                            e.ty = r[0].clone();
                        }
                    }
                    changed = true;
                }
                "Design Options" => {
                    let v = self.active;
                    let now = self.doc.view(v).map(|v| v.kit.option.clone()).unwrap_or_default();
                    let mut pick = now.clone();
                    egui::ComboBox::from_label("This view shows").selected_text(if pick.is_empty() { "the main options" } else { &pick }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pick, String::new(), "the main options");
                        for r in &rows {
                            let n = format!("{}: {}", r[0], r[1]);
                            ui.selectable_value(&mut pick, n.clone(), n);
                        }
                    });
                    if pick != now {
                        if let Some(v) = self.doc.view_mut(v) {
                            v.kit.option = pick;
                        }
                    }
                    if picked > 0 && ui.button("Selection: no option").clicked() {
                        give = Some(String::new());
                    }
                }
                "Property Line Data" if ui.button("Draw").clicked() => {
                    let l = self.av().level;
                    let mut at = p2(0.0, 0.0);
                    let start = at;
                    let mut ids = vec![];
                    for r in &rows {
                        let (Ok(len), Ok(b)) = (r[0].trim().parse::<f64>(), r[1].trim().parse::<f64>()) else { continue };
                        // a bearing runs with the clock from north
                        let to = at + p2(0.0, 1.0).rot(self.doc.kit.place.north - b.to_radians()) * (len / 0.3048);
                        ids.push(self.put(Kind::PropertyLine, None, l, vec![at, to], |_| {}));
                        at = to;
                    }
                    self.status = format!("Drew {} side(s). The last one ends {} from the start.", ids.len(), fmt_len(at.dist(start), self.doc.units));
                    self.sel = ids;
                }
                "Global Parameters" => {
                    let m = globals(&self.doc);
                    if !m.is_empty() {
                        ui.label(m.iter().map(|(k, v)| format!("{} = {}", k, v)).collect::<Vec<_>>().join(",  "));
                    }
                    let names: Vec<String> = rows.iter().map(|r| r[0].clone()).collect();
                    if picked > 0 && !names.is_empty() {
                        for (field, _) in [("Width", 0), ("Height", 1), ("Offset", 2)] {
                            ui.menu_button(format!("{} follows", field), |ui| {
                                crate::ui::roomy(ui);
                                for n in &names {
                                    if ui.button(n).clicked() {
                                        for i in self.sel.clone() {
                                            if let Some(e) = self.doc.get_mut(i) {
                                                e.set_prop(&format!("{} follows", field), n);
                                            }
                                        }
                                        changed = true;
                                        ui.close();
                                    }
                                }
                            });
                        }
                    }
                }
                "Issues" => {
                    if ui.button("Show element").clicked() {
                        self.sel = rows.iter().filter(|r| r[2] != "Closed").filter_map(|r| r[3].trim().parse::<Id>().ok()).filter(|i| self.exists(*i)).collect();
                    }
                }
                _ => {}
            }
        });
        if let Some(x) = give {
            for i in self.sel.clone() {
                if let Some(e) = self.doc.get_mut(i) {
                    e.set_prop(d.gives, &x);
                }
            }
            self.status = format!("Gave \"{}\" to {} element(s).", x, picked);
        }
        if changed {
            self.doc.kit.tables.insert(d.name.to_string(), rows);
            match d.name {
                "Global Parameters" => {
                    self.doc.apply_globals();
                }
                "Area and Volume Computations" => self.doc.area_step = self.doc.setting_num(d.name, "Round areas to (m² or SF)", 1, 0.0).max(0.0),
                _ => {}
            }
        }
    }
    fn report_dialog(&mut self, ui: &mut egui::Ui) {
        let r = std::mem::take(&mut self.kit.report);
        ui.heading(&r.title);
        for n in &r.notes {
            ui.add(egui::Label::new(n).wrap());
        }
        let mut show: Option<usize> = None;
        egui::ScrollArea::both().max_height(430.0).max_width(900.0).show(ui, |ui| {
            egui::Grid::new(("report", r.title.as_str())).striped(true).show(ui, |ui| {
                for h in &r.head {
                    ui.strong(h);
                }
                ui.end_row();
                for (i, row) in r.rows.iter().enumerate().take(2000) {
                    for (k, c) in row.iter().enumerate() {
                        if k == 0 && r.ids.get(i).map(|x| !x.is_empty()).unwrap_or(false) {
                            if ui.link(c).on_hover_text("Select it").clicked() {
                                show = Some(i);
                            }
                        } else {
                            ui.label(c);
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(i) = show {
            self.sel = r.ids[i].iter().copied().filter(|x| self.exists(*x)).collect();
        }
        ui.horizontal(|ui| {
            for (name, ext) in [("Save as table (CSV)...", "csv"), ("Save as page (HTML)...", "html")] {
                if ui.button(name).clicked() && self.shot.is_none() {
                    if let Some(p) = crate::buttons::FileDialog::new().set_file_name(format!("{}.{}", r.title.replace(['/', ':'], "-"), ext)).save_file() {
                        let text = if ext == "csv" { format!("\u{feff}{}", r.csv()) } else { r.html() };
                        self.status = match std::fs::write(&p, text) {
                            Ok(_) => format!("Saved {}", p.display()),
                            Err(e) => format!("Could not save it: {}", e),
                        };
                    }
                }
            }
        });
        self.kit.report = r;
    }
    fn filter_dialog(&mut self, ui: &mut egui::Ui) {
        let v = self.active;
        ui.horizontal(|ui| {
            if ui.button("New filter").clicked() {
                let n = self.doc.kit.filters.len() + 1;
                self.doc.kit.filters.push(Filter { name: format!("Filter {}", n), field: "Type".into(), test: "contains".into(), ..Default::default() });
                self.kit.filter = n - 1;
            }
            egui::ComboBox::from_id_salt("which_filter").selected_text(self.doc.kit.filters.get(self.kit.filter).map(|f| f.name.clone()).unwrap_or("-".into())).show_ui(ui, |ui| {
                for (i, f) in self.doc.kit.filters.iter().enumerate() {
                    ui.selectable_value(&mut self.kit.filter, i, &f.name);
                }
            });
        });
        let i = self.kit.filter;
        if let Some(mut f) = self.doc.kit.filters.get(i).cloned() {
            let was = f.name.clone();
            egui::Grid::new("filter").num_columns(2).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut f.name);
                ui.end_row();
                ui.label("Categories");
                ui.menu_button(if f.kinds.is_empty() { "All".to_string() } else { f.kinds.iter().map(|k| k.label()).collect::<Vec<_>>().join(", ") }, |ui| {
                    crate::ui::roomy(ui);
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for k in ALL_KINDS {
                            let mut on = f.kinds.contains(k);
                            if ui.checkbox(&mut on, k.label()).changed() {
                                if on { f.kinds.push(*k) } else { f.kinds.retain(|x| x != k) }
                            }
                        }
                    });
                });
                ui.end_row();
                ui.label("Rule");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("f_field").selected_text(f.field.clone()).show_ui(ui, |ui| {
                        let own = self.doc.table("Project Parameters").into_iter().map(|r| r[0].clone());
                        for n in ["Type", "Mark", "Name", "Comments", "Level", "Material", "Length (mm)", "Width", "Height", "Offset", "Area", "Volume", "Phase", "Structural", "Workset", "Family"].iter().map(|s| s.trim_end_matches(" (mm)").to_string()).chain(own) {
                            ui.selectable_value(&mut f.field, n.clone(), n);
                        }
                    });
                    egui::ComboBox::from_id_salt("f_test").selected_text(f.test.clone()).show_ui(ui, |ui| {
                        for n in ["equals", "contains", "does not equal", "is greater than", "is less than"] {
                            ui.selectable_value(&mut f.test, n.to_string(), n);
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut f.value).desired_width(120.0));
                });
                ui.end_row();
            });
            let hits: Vec<Id> = self.doc.elems.iter().filter(|e| self.doc.passes(&f, e)).map(|e| e.id).collect();
            ui.label(format!("Finds {} element(s). Lengths are in mm, areas in m².", hits.len()));
            if f.name != was {
                for x in &mut self.doc.views {
                    x.kit.filters.iter_mut().filter(|y| y.0 == was).for_each(|y| y.0 = f.name.clone());
                }
            }
            let mut used = self.doc.view(v).and_then(|x| x.kit.filters.iter().find(|y| y.0 == f.name).cloned());
            let mut on = used.is_some();
            ui.separator();
            if ui.checkbox(&mut on, "Use in this view").changed() {
                used = on.then(|| (f.name.clone(), Look { line: Some([200, 30, 30]), fill: Some([255, 200, 190]), ..Default::default() }, true));
            }
            if let Some((_, l, shown)) = &mut used {
                ui.horizontal(|ui| {
                    ui.checkbox(shown, "Visible");
                    let mut a = l.line.unwrap_or([0; 3]);
                    ui.label("Lines");
                    if ui.color_edit_button_srgb(&mut a).changed() {
                        l.line = Some(a);
                    }
                    let mut b = l.fill.unwrap_or([255; 3]);
                    ui.label("Fill");
                    if ui.color_edit_button_srgb(&mut b).changed() {
                        l.fill = Some(b);
                    }
                    ui.label("Pen");
                    ui.add(egui::DragValue::new(&mut l.pen).range(0..=16));
                    ui.checkbox(&mut l.half, "Halftone");
                });
            }
            if let Some(x) = self.doc.view_mut(v) {
                x.kit.filters.retain(|y| y.0 != f.name);
                x.kit.filters.extend(used);
            }
            let name = f.name.clone();
            self.doc.kit.filters[i] = f;
            ui.horizontal(|ui| {
                if ui.button("Select what it finds").clicked() {
                    self.sel = hits;
                }
                if ui.button("Delete filter").clicked() {
                    self.doc.kit.filters.remove(i);
                    self.doc.views.iter_mut().for_each(|x| x.kit.filters.retain(|y| y.0 != name));
                }
            });
        }
    }
}

/// Places to choose from: name, latitude, longitude, hours ahead of Greenwich (winter time).
const CITIES: &[(&str, f64, f64, f64)] = &[
    ("Amsterdam", 52.37, 4.9, 1.0), ("Athens", 37.98, 23.73, 2.0), ("Bangkok", 13.76, 100.5, 7.0), ("Beijing", 39.9, 116.41, 8.0), ("Berlin", 52.52, 13.4, 1.0), ("Boston, MA", 42.36, -71.06, -5.0),
    ("Buenos Aires", -34.6, -58.38, -3.0), ("Cairo", 30.04, 31.24, 2.0), ("Cape Town", -33.92, 18.42, 2.0), ("Chicago, IL", 41.88, -87.63, -6.0), ("Copenhagen", 55.68, 12.57, 1.0), ("Delhi", 28.61, 77.21, 5.5),
    ("Denver, CO", 39.74, -104.99, -7.0), ("Dubai", 25.2, 55.27, 4.0), ("Dublin", 53.35, -6.26, 0.0), ("Helsinki", 60.17, 24.94, 2.0), ("Hong Kong", 22.32, 114.17, 8.0), ("Istanbul", 41.01, 28.98, 3.0),
    ("Jakarta", -6.21, 106.85, 7.0), ("Johannesburg", -26.2, 28.05, 2.0), ("Lagos", 6.52, 3.38, 1.0), ("Lisbon", 38.72, -9.14, 0.0), ("London", 51.51, -0.13, 0.0), ("Los Angeles, CA", 34.05, -118.24, -8.0),
    ("Madrid", 40.42, -3.7, 1.0), ("Melbourne", -37.81, 144.96, 10.0), ("Mexico City", 19.43, -99.13, -6.0), ("Miami, FL", 25.76, -80.19, -5.0), ("Moscow", 55.76, 37.62, 3.0), ("Mumbai", 19.08, 72.88, 5.5),
    ("Nairobi", -1.29, 36.82, 3.0), ("New York, NY", 40.71, -74.01, -5.0), ("Oslo", 59.91, 10.75, 1.0), ("Paris", 48.86, 2.35, 1.0), ("Prague", 50.08, 14.44, 1.0), ("Rio de Janeiro", -22.91, -43.17, -3.0),
    ("Rome", 41.9, 12.5, 1.0), ("San Francisco, CA", 37.77, -122.42, -8.0), ("Santiago", -33.45, -70.67, -4.0), ("Seattle, WA", 47.61, -122.33, -8.0), ("Seoul", 37.57, 126.98, 9.0), ("Singapore", 1.35, 103.82, 8.0),
    ("Stockholm", 59.33, 18.07, 1.0), ("Sydney", -33.87, 151.21, 10.0), ("Tokyo", 35.68, 139.69, 9.0), ("Toronto", 43.65, -79.38, -5.0), ("Vancouver", 49.28, -123.12, -8.0), ("Vienna", 48.21, 16.37, 1.0),
    ("Warsaw", 52.23, 21.01, 1.0), ("Zurich", 47.38, 8.54, 1.0),
];
