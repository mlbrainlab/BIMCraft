//! The building model: levels, grids, elements, types, views, and the numbers derived from them.
use crate::geom::*;
use crate::units::*;
use crate::sched::{RowPart, SchedRow, SchedTable};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub type Id = u64;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Kind {
    Wall,
    CurtainWall,
    Door,
    Window,
    Floor,
    Roof,
    Ceiling,
    Column,
    StructColumn,
    Beam,
    Brace,
    Foundation,
    WallFooting,
    Stair,
    Ramp,
    Railing,
    Room,
    RoomSep,
    Furniture,
    Plumbing,
    MechEquip,
    AirTerminal,
    Sprinkler,
    Light,
    ElecFixture,
    ElecEquip,
    Duct,
    Pipe,
    CableTray,
    Conduit,
    Shaft,
    Topo,
    PropertyLine,
    SiteComp,
    /// Things with no category of their own here: generic models, curtain panels, mullions, wall trims.
    Generic,
    ModelLine,
    ModelText,
    RefPlane,
    SectionMark,
    Text,
    DetailLine,
    Dim,
    AngDim,
    SpotElev,
    Tag,
    Region,
    Mask,
    Cloud,
    Image,
    // ---- added by `kit.rs`: sweeps and edges, masses, reinforcement, steel parts, fittings ...
    Trim,
    Mass,
    InPlace,
    Rebar,
    RebarArea,
    Steel,
    Fitting,
    Space,
    SpaceSep,
    Area,
    AreaLine,
    PointLoad,
    LineLoad,
    AreaLoad,
    Support,
    AnaMember,
    AnaPanel,
    Decal,
    PointCloud,
    Part,
    Opening,
    GlassRoof,
    Matchline,
    ScopeBox,
    PlanRegion,
    // ---- and notes
    Wire,
    Symbol,
    DetailItem,
    RepeatDetail,
    Insulation,
    RadDim,
    LegendBox,
    ContourLabel,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Geo {
    Line,
    Poly,
    Point,
    Hosted,
    Dim,
    Tag,
}

pub const ALL_KINDS: &[Kind] = &[
    Kind::Wall, Kind::CurtainWall, Kind::Door, Kind::Window, Kind::Floor, Kind::Roof, Kind::Ceiling, Kind::Column,
    Kind::StructColumn, Kind::Beam, Kind::Brace, Kind::Foundation, Kind::WallFooting, Kind::Stair, Kind::Ramp,
    Kind::Railing, Kind::Room, Kind::RoomSep, Kind::Furniture, Kind::Plumbing, Kind::MechEquip, Kind::AirTerminal,
    Kind::Sprinkler, Kind::Light, Kind::ElecFixture, Kind::ElecEquip, Kind::Duct, Kind::Pipe, Kind::CableTray,
    Kind::Conduit, Kind::Shaft, Kind::Topo, Kind::PropertyLine, Kind::SiteComp, Kind::Generic, Kind::ModelLine, Kind::ModelText,
    Kind::RefPlane, Kind::SectionMark, Kind::Text, Kind::DetailLine, Kind::Dim, Kind::AngDim, Kind::SpotElev, Kind::Tag,
    Kind::Region, Kind::Mask, Kind::Cloud, Kind::Image,
    Kind::Trim, Kind::Mass, Kind::InPlace, Kind::Rebar, Kind::RebarArea, Kind::Steel, Kind::Fitting, Kind::Space, Kind::SpaceSep, Kind::Area, Kind::AreaLine,
    Kind::PointLoad, Kind::LineLoad, Kind::AreaLoad, Kind::Support, Kind::AnaMember, Kind::AnaPanel, Kind::Decal, Kind::PointCloud, Kind::Part, Kind::Opening,
    Kind::GlassRoof, Kind::Matchline, Kind::ScopeBox, Kind::PlanRegion, Kind::Wire, Kind::Symbol, Kind::DetailItem, Kind::RepeatDetail, Kind::Insulation,
    Kind::RadDim, Kind::LegendBox, Kind::ContourLabel,
];

impl Element {
    /// The colour of what a duct or pipe carries, when its Comments name a system.
    /// Supply, return and exhaust air follow the original's sample drawings; the rest are
    /// BIMCraft's own choice.
    pub fn system_color(&self) -> Option<[u8; 3]> {
        if !matches!(self.kind, Kind::Duct | Kind::Pipe) {
            return None;
        }
        Some(match self.comments.trim() {
            "Supply Air" => [0, 0, 255],
            "Return Air" => [255, 0, 255],
            "Exhaust Air" => [0, 190, 0],
            "Other Air" => [0, 160, 160],
            "Hydronic Supply" => [0, 110, 220],
            "Hydronic Return" => [220, 90, 0],
            "Domestic Cold Water" => [0, 90, 255],
            "Domestic Hot Water" => [230, 30, 30],
            "Recirculation" => [230, 120, 120],
            "Sanitary" => [0, 140, 60],
            "Vent" => [150, 110, 200],
            "Storm" => [90, 60, 160],
            "Condensate Drain" => [0, 170, 170],
            "Fire Protection" => [255, 60, 0],
            _ => return None,
        })
    }
    pub fn color(&self) -> [u8; 3] {
        self.system_color().unwrap_or_else(|| self.kind.color())
    }
}
impl Kind {
    pub fn geo(self) -> Geo {
        use Kind::*;
        match self {
            Wall | CurtainWall | Beam | Brace | WallFooting | Stair | Ramp | Railing | RoomSep | Duct | Pipe | CableTray
            | Conduit | PropertyLine | ModelLine | RefPlane | SectionMark | DetailLine => Geo::Line,
            Trim | Rebar | SpaceSep | AreaLine | LineLoad | AnaMember | Matchline | Wire | RepeatDetail | Insulation | ContourLabel => Geo::Line,
            Floor | Roof | Ceiling | Shaft | Topo | Region | Mask | Cloud => Geo::Poly,
            Mass | InPlace | RebarArea | AreaLoad | AnaPanel | Opening | GlassRoof | Part | ScopeBox | PlanRegion => Geo::Poly,
            Door | Window => Geo::Hosted,
            Dim | AngDim | RadDim => Geo::Dim,
            Tag => Geo::Tag,
            _ => Geo::Point,
        }
    }
    pub fn label(self) -> &'static str {
        use Kind::*;
        match self {
            Wall => "Walls",
            CurtainWall => "Curtain Walls",
            Door => "Doors",
            Window => "Windows",
            Floor => "Floors",
            Roof => "Roofs",
            Ceiling => "Ceilings",
            Column => "Columns",
            StructColumn => "Structural Columns",
            Beam => "Structural Framing",
            Brace => "Braces",
            Foundation => "Structural Foundations",
            WallFooting => "Wall Foundations",
            Stair => "Stairs",
            Ramp => "Ramps",
            Railing => "Railings",
            Room => "Rooms",
            RoomSep => "Room Separation Lines",
            Furniture => "Furniture",
            Plumbing => "Plumbing Fixtures",
            MechEquip => "Mechanical Equipment",
            AirTerminal => "Air Terminals",
            Sprinkler => "Sprinklers",
            Light => "Lighting Fixtures",
            ElecFixture => "Electrical Fixtures",
            ElecEquip => "Electrical Equipment",
            Duct => "Ducts",
            Pipe => "Pipes",
            CableTray => "Cable Trays",
            Conduit => "Conduits",
            Shaft => "Shaft Openings",
            Topo => "Ground (Toposolid)",
            PropertyLine => "Property Lines",
            SiteComp => "Site Components",
            Generic => "Generic Models",
            ModelLine => "Model Lines",
            ModelText => "Model Text",
            RefPlane => "Reference Planes",
            SectionMark => "Sections",
            Text => "Text Notes",
            DetailLine => "Detail Lines",
            Dim => "Dimensions",
            AngDim => "Angular Dimensions",
            SpotElev => "Spot Elevations",
            Tag => "Tags",
            Region => "Filled Regions",
            Mask => "Masking Regions",
            Cloud => "Revision Clouds",
            Image => "Images",
            Trim => "Sweeps and Edges",
            Mass => "Mass",
            InPlace => "In-Place Models",
            Rebar => "Structural Rebar",
            RebarArea => "Area, Path and Fabric Reinforcement",
            Steel => "Steel Connections",
            Fitting => "Fittings and Accessories",
            Space => "Spaces",
            SpaceSep => "Space Separation Lines",
            Area => "Areas",
            AreaLine => "Area Boundaries",
            PointLoad => "Point Loads",
            LineLoad => "Line Loads",
            AreaLoad => "Area Loads",
            Support => "Boundary Conditions",
            AnaMember => "Analytical Members",
            AnaPanel => "Analytical Panels",
            Decal => "Decals and Split Faces",
            PointCloud => "Point Clouds",
            Part => "Parts",
            Opening => "Openings",
            GlassRoof => "Curtain Systems",
            Matchline => "Matchline",
            ScopeBox => "Scope Boxes",
            PlanRegion => "Plan Regions",
            Wire => "Wires",
            Symbol => "Generic Annotations",
            DetailItem => "Detail Components",
            RepeatDetail => "Repeating Details",
            Insulation => "Insulation",
            RadDim => "Radial and Arc Dimensions",
            LegendBox => "Legends and Keys",
            ContourLabel => "Contour Labels",
        }
    }
    /// Belongs to one drawing only (notes, dimensions, tags).
    pub fn is_anno(self) -> bool {
        use Kind::*;
        matches!(self, Text | DetailLine | Dim | AngDim | SpotElev | Tag | Region | Mask | Cloud | Image)
            || matches!(self, Wire | Symbol | DetailItem | RepeatDetail | Insulation | RadDim | LegendBox | ContourLabel)
    }
    pub fn color(self) -> [u8; 3] {
        use Kind::*;
        match self {
            Wall => [226, 222, 212],
            CurtainWall | Window => [150, 200, 230],
            Door => [150, 110, 70],
            Floor => [200, 200, 196],
            Roof => [170, 96, 80],
            Ceiling => [235, 235, 235],
            Column | StructColumn | Foundation | WallFooting => [170, 170, 172],
            Beam | Brace => [120, 130, 150],
            Stair | Ramp => [205, 190, 160],
            Railing => [90, 90, 96],
            Furniture => [190, 150, 105],
            Plumbing => [240, 240, 245],
            MechEquip | AirTerminal => [120, 170, 200],
            Duct => [110, 160, 215],
            Pipe | Sprinkler => [70, 170, 120],
            CableTray | Conduit | ElecEquip | ElecFixture => [215, 170, 70],
            Light => [250, 240, 170],
            Topo => [150, 180, 120],
            SiteComp => [90, 150, 80],
            Generic => [200, 200, 204],
            Trim => [214, 202, 180],
            Mass => [190, 205, 220],
            InPlace | Part => [205, 195, 175],
            Rebar | RebarArea => [150, 80, 60],
            Steel => [130, 138, 150],
            Fitting => [125, 165, 205],
            PointLoad => [210, 60, 50],
            LineLoad => [225, 120, 30],
            AreaLoad => [150, 80, 190],
            Support => [60, 140, 90],
            AnaMember => [230, 120, 30],
            AnaPanel => [120, 180, 120],
            GlassRoof => [150, 200, 230],
            _ => [200, 200, 200],
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub id: Id,
    pub kind: Kind,
    /// its number in the original's file it came with (0: made here)
    #[serde(skip_serializing_if = "is_zero_i64")]
    pub file_id: i64,
    pub ty: String,
    pub level: Id,
    /// The drawing that owns a note, dimension or tag.
    pub view: Option<Id>,
    pub pts: Vec<P2>,
    pub host: Option<Id>,
    /// Width (wall thickness, door width, stair width, duct width ...).
    pub w: f64,
    /// Height (wall height, door height, beam depth, slab thickness, text height ...).
    pub h: f64,
    /// Depth (column depth, window sill, tread depth, wall top offset ...).
    pub d: f64,
    /// Offset from the level.
    pub off: f64,
    pub slope: f64,
    pub rot: f64,
    /// Top constraint level.
    pub top: Option<Id>,
    pub flip: bool,
    pub flip2: bool,
    pub text: String,
    pub mark: String,
    pub comments: String,
    /// The family a door or window from one of the original's files belongs to (also
    /// shown as its comment).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub family: String,
    /// A room's own outline as it came with a file (empty: found from the walls around it).
    /// It counts for as long as the room's point lies inside it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<P2>,
    /// Islands inside that outline (columns and the like): not part of the room's area.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<P2>>,
    /// Words that came with a file for this element or its type, each under the number the
    /// file gives that kind of value (finishes, materials, fire ratings, type marks ...).
    /// Schedules from the file show them in the columns that name those numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<(i64, String)>,
    /// The original's category number of a placed family that came with a file (planting,
    /// parking, casework ...); 0 for none.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub cat: i64,
    /// The phase of work the element was made in (place in the project's list, from 1; 0 none).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub phase: u8,
    /// The phase of work the element was taken down in (0: it stands).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub gone: u8,
    /// How much wider and higher the hole of a door or window is than the size its family
    /// states (the frame around it): `w` and `h` are the hole's.
    #[serde(default, skip_serializing_if = "no_frame")]
    pub frame: [f64; 2],
    /// For a part of a stair from a file: the stair's step counts and rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Box<StairFacts>>,
    /// For a railing from a file: what its type says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<Box<RailFacts>>,
    pub pinned: bool,
    pub structural: bool,
    pub room_bounding: bool,
    pub demolished: bool,
    /// Text: 0 hangs from its top left corner, 1 from the middle of its top, 2 from its top right.
    pub align: u8,
    /// Shown from another file (a linked model): drawn grey, behind everything else.
    pub linked: bool,
    /// The true shape brought in from an original file, when there is one: which shape, and
    /// how it sits on the element (see `Doc::shape_faces`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<ShapeUse>,
    /// The group it belongs to (0 for none): the elements of a group are chosen together.
    #[serde(skip_serializing_if = "is_zero_id")]
    pub group: Id,
    /// A curtain wall whose panels and mullions are things of their own (brought in from an
    /// original file): the wall itself draws none.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bare: bool,
    /// Its own values by name: those a tool gave it and the project's own parameters.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, String>,
    /// What programs and assistants stored on it, by the kind of data (see `DocKit::schemas`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub data: BTreeMap<String, serde_json::Value>,
    /// Pieces taken out of it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<crate::kit::Cut>,
    /// Points with heights above its level (ground).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub p3: Vec<[f64; 3]>,
    /// For a dimension: what each of its measured points belongs to (see `follow.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub links: Option<Box<crate::follow::Links>>,
}
impl Default for Element {
    fn default() -> Self {
        Element {
            id: 0, kind: Kind::Wall, file_id: 0, ty: String::new(), level: 0, view: None, pts: vec![], host: None, w: 0.0, h: 0.0, cat: 0, phase: 0, gone: 0, frame: [0.0; 2], steps: None, rail: None, outline: vec![], holes: vec![], params: vec![],
            d: 0.0, off: 0.0, slope: 0.0, rot: 0.0, top: None, flip: false, flip2: false, text: String::new(),
            mark: String::new(), comments: String::new(), family: String::new(), pinned: false, structural: false, room_bounding: true,
            demolished: false, align: 0, linked: false, shape: None, group: 0, bare: false, props: BTreeMap::new(), data: BTreeMap::new(), cuts: vec![], p3: vec![], links: None,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ElemType {
    pub kind: Kind,
    pub name: String,
    pub w: f64,
    pub h: f64,
    pub d: f64,
    pub material: String,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Level {
    pub id: Id,
    pub name: String,
    /// its number in the original's file it came with (0: made here)
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub file_id: i64,
    pub elev: f64,
    /// Words that came with it from a file (its type, scope box ...), each under the number
    /// the file gives that kind of value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<(i64, String)>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub id: Id,
    pub name: String,
    /// its number in the original's file it came with (0: made here)
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub file_id: i64,
    pub a: P2,
    pub b: P2,
    /// A point the line passes through between its ends when it is an arc (none: straight).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mid: Option<P2>,
    /// Words that came with it from a file, as for a level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<(i64, String)>,
}
/// A curved grid line is drawn as straight pieces of at most this much of a turn each
/// (BIMCraft's own choice: 3 degrees looks round on paper at any usual scale).
pub const GRID_STEP: f64 = std::f64::consts::PI / 60.0;
impl Grid {
    /// The line as points: its two ends, or the points along its arc.
    pub fn path(&self) -> Vec<P2> {
        match self.mid {
            Some(m) => arc_through(self.a, m, self.b, GRID_STEP),
            None => vec![self.a, self.b],
        }
    }
    pub fn length(&self) -> f64 {
        self.path().windows(2).map(|w| w[0].dist(w[1])).sum()
    }
    /// The radius of a curved grid line.
    pub fn radius(&self) -> Option<f64> {
        circle_centre(self.a, self.mid?, self.b).map(|o| o.dist(self.a))
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ViewKind {
    Plan,
    Ceiling,
    Elevation,
    Section,
    ThreeD,
    Drafting,
    Legend,
    Schedule,
    Sheet,
}
impl ViewKind {
    /// The name of one drawing of a group ("Floor Plan", "Schedule").
    pub fn one(self) -> &'static str {
        match self {
            ViewKind::Schedule => "Schedule",
            k => k.group().trim_end_matches('s'),
        }
    }
    pub fn group(self) -> &'static str {
        match self {
            ViewKind::Plan => "Floor Plans",
            ViewKind::Ceiling => "Ceiling Plans",
            ViewKind::Elevation => "Elevations",
            ViewKind::Section => "Sections",
            ViewKind::ThreeD => "3D Views",
            ViewKind::Drafting => "Drafting Views",
            ViewKind::Legend => "Legends",
            ViewKind::Schedule => "Schedules/Quantities",
            ViewKind::Sheet => "Sheets",
        }
    }
    pub fn is_plan(self) -> bool {
        matches!(self, ViewKind::Plan | ViewKind::Ceiling)
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Placed {
    /// The point of the placed view (in its own drawing) that sits at `pos`; the middle of the
    /// drawing when not set.
    #[serde(default)]
    pub anchor: Option<P2>,
    /// Where the title under the view sits on the paper; below the drawing when not set.
    #[serde(default)]
    pub label: Option<P2>,
    pub id: Id,
    pub view: Id,
    pub pos: P2,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub id: Id,
    pub kind: ViewKind,
    /// its number in the original's file it came with (0: made here)
    #[serde(skip_serializing_if = "is_zero_i64")]
    pub file_id: i64,
    pub name: String,
    pub level: Id,
    /// Looking direction (radians) for elevations.
    pub dir: f64,
    /// Section mark element that owns a section drawing.
    pub src: Option<Id>,
    /// 100 means 1 : 100.
    pub scale: f64,
    /// 0 coarse, 1 medium, 2 fine.
    pub detail: u8,
    /// How high above its level a plan is cut (feet); the usual `PLAN_CUT` when not set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut: Option<f64>,
    /// The rest of a floor plan's view range, as heights above its level (feet): the top of
    /// what it shows, its bottom, and how far below that it still looks (its view depth); a
    /// limit of `UNLIMITED` is none. When not set, it shows everything of its own level and
    /// what else reaches up to `PLAN_TOP`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 3]>,
    /// 0 wireframe, 1 hidden line, 2 shaded, 3 consistent colours, 4 realistic (shaded, with
    /// the pictures of materials on their surfaces).
    pub style: u8,
    pub hidden_kinds: BTreeSet<Kind>,
    pub hidden_elems: BTreeSet<Id>,
    pub sched_kind: Option<Kind>,
    pub takeoff: bool,
    pub placed: Vec<Placed>,
    pub sheet_no: String,
    pub yaw: f64,
    /// Paper size of a sheet (width, height in feet); the usual size for the units when not set.
    pub paper: Option<(f64, f64)>,
    /// The box a drawing is cut to (two opposite corners in the drawing itself).
    pub crop: Option<(P2, P2)>,
    /// A sheet whose title block came with the file: BIMCraft does not draw its own.
    pub bare: bool,
    /// A schedule that lists the sheets.
    pub sheet_list: bool,
    pub pitch: f64,
    /// The columns of a schedule that came with a file; BIMCraft's own columns when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sched_cols: Vec<SchedCol>,
    /// What such a schedule lists when it is not elements of one kind: "sheets", "levels",
    /// "grids", "views", or "category" for the placed families of one category.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sched_of: String,
    /// That category, by the original's number (-1: every category).
    #[serde(skip_serializing_if = "is_zero_i64")]
    pub sched_cat: i64,
    /// The area scheme whose areas a schedule lists.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sched_scheme: String,
    /// A row for each material an element is made of, rather than one for the element.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sched_by_material: bool,
    /// A sheet that is kept out of lists of sheets.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unlisted: bool,
    /// A view through a camera: it has no scale to write in lists of views.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_scale: bool,
    /// The columns its rows are sorted by, the most important first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sched_sort: Vec<usize>,
    /// For each sorted column, what marks a new group (added up): 1 sorted downwards,
    /// 2 a heading row, 4 a total row, 16 an empty row between groups, 32 the group's
    /// name and 64 its count in the total row.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sched_group: Vec<u8>,
    /// Elements that agree in all the sorted columns share a row.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sched_fold: bool,
    /// A last row for the whole schedule: its title ("" for none) and whether it counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sched_total: Option<(String, bool)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sched_filters: Vec<SchedFilter>,
    /// Rows of titles above the column headings ("Door" over mark and size, "Frame" over
    /// its columns): one string for each shown column, empty where there is no title.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sched_heads: Vec<Vec<String>>,
    /// The phase filter the view uses: its name and how things of each standing show (new,
    /// existing, demolished, temporary: 0 not at all, 1 as they are, 2 drawn differently).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_filter: Option<(String, [u8; 4])>,
    /// Words that came with a view from a file (its kind, discipline, title on a sheet), each
    /// under the number the file gives that kind of value; lists of views show them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<(i64, String)>,
    /// The phase of work the view shows (place in the project's list, from 1; 0 shows all):
    /// elements made in a later phase are not part of it.
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub phase: u8,
    /// Graphics set for single elements, and for whole categories, in this view.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<(Id, Look)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kind_looks: Vec<(Kind, Look)>,
    /// camera, filters, scope box and the like (see `kit.rs`)
    #[serde(skip_serializing_if = "plain_kit")]
    pub kit: crate::kit::ViewKit,
}
fn plain_kit(k: &crate::kit::ViewKit) -> bool {
    *k == crate::kit::ViewKit::default()
}
/// How an element or a category is drawn in one view, where that differs from usual.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub line: Option<[u8; 3]>,
    pub fill: Option<[u8; 3]>,
    /// pen number; 0 leaves it as it is
    pub pen: u8,
    /// halfway to white
    pub half: bool,
}
/// What the text of a tag says when the tag shows its element's material.
pub const MATERIAL_TAG: &str = "<material>";
fn is_zero_id(n: &Id) -> bool {
    *n == 0
}
fn is_zero_i64(n: &i64) -> bool {
    *n == 0
}
fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}
fn is_zero_u8(n: &u8) -> bool {
    *n == 0
}
fn no_frame(f: &[f64; 2]) -> bool {
    *f == [0.0; 2]
}
fn is_zero_f64(n: &f64) -> bool {
    *n == 0.0
}
impl View {
    /// How an element stands in the phase of work this view shows: 0 new (made in it), 1
    /// existing (made earlier), 2 demolished (made earlier, taken down in it), 3 temporary
    /// (made and taken down in it); nothing when it is not there at all (made later, or
    /// taken down earlier).
    pub fn phase_status(&self, e: &Element) -> Option<usize> {
        if self.phase == 0 {
            // (a view without a phase shows the finished project)
            return if e.gone != 0 { None } else { Some(0) };
        }
        if e.kind == Kind::Room {
            // (a room belongs to one phase only: the next phase has rooms of its own)
            return if e.phase == 0 || e.phase == self.phase { Some(0) } else { None };
        }
        if e.phase > self.phase || (e.gone != 0 && e.gone < self.phase) {
            None
        } else if e.gone == self.phase {
            Some(if e.phase == self.phase { 3 } else { 2 })
        } else if e.phase == 0 || e.phase == self.phase {
            Some(0)
        } else {
            Some(1)
        }
    }
    /// How this view shows things of each standing (new, existing, demolished, temporary):
    /// 0 not at all, 1 as they are, 2 drawn differently. Without a phase filter everything
    /// shows as it is.
    pub fn phase_shows(&self) -> [u8; 4] {
        self.phase_filter.as_ref().map(|f| f.1).unwrap_or([1, 1, 1, 1])
    }
    /// True when an element belongs to what this view shows by its phase of work.
    pub fn in_phase(&self, e: &Element) -> bool {
        self.phase_status(e).map(|s| self.phase_shows()[s] != 0).unwrap_or(false)
    }
    /// The different look an element gets in this view because of its standing: 1 existing
    /// (grey), 2 demolished (dashed), 3 temporary (dashed, blue); 0 for none.
    pub fn phase_look(&self, e: &Element) -> u8 {
        match self.phase_status(e) {
            Some(s) if s > 0 && self.phase_shows()[s] == 2 => s as u8,
            _ => 0,
        }
    }
}
/// A placed group, for the schedules that list groups.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupInfo {
    pub ty: String,
    pub level: Id,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<(i64, String)>,
}

/// An area of an area plan, or a space (the heating and cooling twin of a room), that came
/// with a file: kept for the schedules that list them.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct AreaInfo {
    /// The area scheme it belongs to; empty for a space.
    pub scheme: String,
    pub level: Id,
    pub number: String,
    pub name: String,
    pub area: f64,
    /// The length of its edge.
    pub around: f64,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub phase: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<(i64, String)>,
}

/// The original's category number of curtain wall panels.
pub const PANELS: i64 = -2000170;

/// The name of a category of placed families, by the original's number for it.
pub fn category_name(cat: i64) -> &'static str {
    match cat {
        -2000080 => "Furniture",
        -2001100 => "Furniture Systems",
        -2001000 => "Casework",
        -2001350 => "Specialty Equipment",
        -2001043 => "Food Service Equipment",
        -2001370 => "Entourage",
        -2000100 => "Columns",
        -2001330 => "Structural Columns",
        -2000151 => "Generic Models",
        -2000170 => "Curtain Panels",
        -2000171 => "Curtain Wall Mullions",
        -2001160 => "Plumbing Fixtures",
        -2001120 => "Lighting Fixtures",
        -2001140 => "Mechanical Equipment",
        -2008013 => "Air Terminals",
        -2001040 => "Electrical Equipment",
        -2001060 => "Electrical Fixtures",
        -2008099 => "Sprinklers",
        -2001360 => "Planting",
        -2001260 => "Site",
        -2001180 => "Parking",
        -2000023 => "Doors",
        -2000014 => "Windows",
        _ => "",
    }
}
/// A filter of a schedule that came with a file: only rows whose words in a column
/// compare this way are listed.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SchedFilter {
    pub col: usize,
    /// "equal", "not equal", "contains", "not contains", "begins", "not begins", "ends", "not ends"
    pub how: String,
    pub text: String,
}
impl SchedFilter {
    /// (capitals do not count: estimated)
    pub fn passes(&self, words: &str) -> bool {
        let (w, t) = (words.to_lowercase(), self.text.to_lowercase());
        match self.how.as_str() {
            "equal" => w == t,
            "not equal" => w != t,
            "contains" => w.contains(&t),
            "not contains" => !w.contains(&t),
            "begins" => w.starts_with(&t),
            "not begins" => !w.starts_with(&t),
            "ends" => w.ends_with(&t),
            "not ends" => !w.ends_with(&t),
            _ => true,
        }
    }
}
/// A column of a schedule that came with a file: its heading, and which value it shows
/// (empty when BIMCraft does not keep that value: the column stays blank).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SchedCol {
    pub head: String,
    pub what: String,
    /// How a worked-out column gets its values from the other columns (`what` is "formula").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<Formula>,
    /// What such a column measures: "whole", "length", "area", "volume" or "number".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub measure: String,
    /// Kept out of sight (still used for sorting and filters).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Its numbers are added up in total rows and in shared rows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub total: bool,
}
/// The sum a worked-out schedule column stands for.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Formula {
    Number(f64),
    /// the value of another column of the same row, by its place
    Column(usize),
    /// '+', '-', '*' or '/'
    Sum(char, Box<Formula>, Box<Formula>),
    Round(Box<Formula>),
    RoundUp(Box<Formula>),
    RoundDown(Box<Formula>),
}
impl Formula {
    /// The value in a row; `column` gives the number in another column (`None` when it holds
    /// something that is not a number). Nothing when it cannot be worked out, such as a
    /// division by zero.
    pub fn value(&self, column: &dyn Fn(usize) -> Option<f64>) -> Option<f64> {
        let x = match self {
            Formula::Number(x) => *x,
            Formula::Column(c) => column(*c)?,
            Formula::Sum(op, a, b) => {
                let (a, b) = (a.value(column)?, b.value(column)?);
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    _ if b == 0.0 => return None,
                    _ => a / b,
                }
            }
            Formula::Round(a) => a.value(column)?.round(),
            // (a whole number a hair off stays that number)
            Formula::RoundUp(a) => (a.value(column)? - 1e-9).ceil(),
            Formula::RoundDown(a) => (a.value(column)? + 1e-9).floor(),
        };
        Some(x).filter(|x| x.is_finite())
    }
}

/// The number written in a schedule cell, in feet, square feet or cubic feet where it has a
/// unit. An empty cell counts as 0, as in the original; words are no number.
pub fn cell_number(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return Some(0.0);
    }
    if t.contains('\'') || t.ends_with('"') {
        return parse_len(t, UnitSys::Imperial);
    }
    let (number, unit) = t.split_once(' ').unwrap_or((t, ""));
    let x: f64 = number.parse().ok()?;
    match unit {
        "" | "SF" | "CF" | "W" => Some(x),
        "mm" => Some(mm(x)),
        "m²" => Some(x / 0.09290304),
        "m³" => Some(x / 0.028316846592),
        _ => None,
    }
}

impl Default for View {
    fn default() -> Self {
        View {
            id: 0, kind: ViewKind::Plan, file_id: 0, name: String::new(), level: 0, dir: 0.0, src: None, scale: 100.0, detail: 0, cut: None, range: None, phase: 0,
            style: 1, hidden_kinds: BTreeSet::new(), hidden_elems: BTreeSet::new(), sched_kind: None, takeoff: false,
            kit: Default::default(),
            placed: vec![], sheet_no: String::new(), yaw: 0.9, paper: None, crop: None, bare: false, sheet_list: false, pitch: 0.6,
            sched_cols: vec![], sched_of: String::new(), sched_cat: 0, sched_scheme: String::new(), sched_by_material: false, unlisted: false, no_scale: false, sched_sort: vec![], sched_group: vec![], sched_fold: false, sched_total: None, sched_filters: vec![], sched_heads: vec![], words: vec![], phase_filter: None, looks: vec![], kind_looks: vec![],
        }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ProjectInfo {
    pub name: String,
    pub number: String,
    pub client: String,
    pub address: String,
    pub author: String,
    pub status: String,
    pub issue_date: String,
}
/// Which of the original's files a project came from: what it is called (without its folder),
/// its size, and the name the project was given then.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FromFile {
    pub file: String,
    pub size: u64,
    pub name: String,
}
impl FromFile {
    pub fn none(&self) -> bool {
        self.file.is_empty()
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Snaps {
    pub on: bool,
    pub length: bool,
    pub angle: bool,
    pub endpoints: bool,
    pub midpoints: bool,
    pub nearest: bool,
    pub intersections: bool,
    /// Length steps in feet, largest first.
    pub len_steps: Vec<f64>,
    /// Angle steps in radians, largest first.
    pub ang_steps: Vec<f64>,
}
impl Snaps {
    /// Default steps read from the original (see MECHANICS.md): 1000/100/20/5 mm or 4'/6"/1"/1/4"; 90/45/15/5/1 degrees.
    pub fn for_units(u: UnitSys) -> Snaps {
        let len_steps = match u {
            UnitSys::Metric => vec![mm(1000.0), mm(100.0), mm(20.0), mm(5.0)],
            UnitSys::Imperial => vec![4.0, 0.5, 1.0 / 12.0, 1.0 / 48.0],
        };
        let ang_steps = [90.0f64, 45.0, 15.0, 5.0, 1.0].iter().map(|d| d.to_radians()).collect();
        Snaps { on: true, length: true, angle: true, endpoints: true, midpoints: true, nearest: true, intersections: true, len_steps, ang_steps }
    }
}
impl Default for Snaps {
    fn default() -> Self {
        Snaps::for_units(UnitSys::Metric)
    }
}

/// A picture kept inside the project: a PNG file written as text (base 64).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Picture {
    pub id: Id,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub png: String,
}
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// Bytes as base 64 text.
pub fn to_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}
/// Base 64 text back to bytes; signs that are not part of it are skipped.
pub fn from_base64(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in text.bytes() {
        let Some(v) = B64.iter().position(|x| *x == b) else { continue };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub next_id: Id,
    pub units: UnitSys,
    pub levels: Vec<Level>,
    pub grids: Vec<Grid>,
    pub elems: Vec<Element>,
    pub types: Vec<ElemType>,
    pub views: Vec<View>,
    pub info: ProjectInfo,
    /// The original's file the project was opened from, if it was.
    #[serde(default, skip_serializing_if = "FromFile::none")]
    pub from_file: FromFile,
    pub snaps: Snaps,
    /// Pictures placed in drawings and on sheets.
    #[serde(default)]
    pub pictures: Vec<Picture>,
    /// The project's phases of work, earliest first ("Existing", "New Construction" ...).
    /// Elements and views name one by its place in this list, counted from 1; 0 is "none":
    /// such an element shows in every view, and such a view shows every element.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<String>,
    /// The phase filters views can use: name, and how new, existing, demolished and
    /// temporary things show (0 not at all, 1 as they are, 2 drawn differently).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phase_filters: Vec<(String, [u8; 4])>,
    /// The step areas are rounded to when written, in the unit shown (1 for whole square
    /// feet or metres, 0.01 for two decimals; 0: two decimals). It comes with a file.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub area_step: f64,
    /// Areas of area plans and spaces that came with a file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<AreaInfo>,
    /// Placed groups that came with a file (listed in schedules; what they hold stands in the
    /// project on its own).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupInfo>,
    /// The layers of the types that came with a file: kind and name of the type, then the
    /// material and width of each layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<(Kind, String, Vec<(String, f64)>)>,
    /// Chosen elements kept under a name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sel_sets: Vec<(String, Vec<Id>)>,
    /// Looks of views kept under a name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<View>,
    /// The view the project opens on (0: the first plan).
    #[serde(default, skip_serializing_if = "is_zero_id")]
    pub start_view: Id,
    /// The colours of the materials that came with a file, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paints: BTreeMap<String, [u8; 3]>,
    /// The fill patterns that came with a file, and which of them each material has.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub patterns: BTreeMap<String, crate::pattern::Pattern>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mat_looks: BTreeMap<String, crate::pattern::MatLook>,
    /// The pictures materials show on their surfaces in the realistic style.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mat_pics: BTreeMap<String, crate::pattern::MatPic>,
    /// settings kept as tables, filters, findings, links ... (see `kit.rs`)
    #[serde(default)]
    pub kit: crate::kit::DocKit,
    /// True shapes brought in from original files, by number; elements point at them.
    #[serde(default)]
    pub shapes: ShapeStore,
    /// The true shape that goes with a type (under `type_key`): what is placed with that
    /// type shows it. From family files, and from the placed families of project files.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub type_shapes: BTreeMap<String, ShapeUse>,
}
/// The name a type's shape is kept under.
pub fn type_key(kind: Kind, name: &str) -> String {
    format!("{kind:?}|{name}")
}

/// One face of a true shape: its corners in order (anticlockwise seen from outside) and the
/// outline segments to draw (none given: every side). Lengths in feet.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct ShapeFace {
    pub pts: Vec<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<[[f32; 3]; 2]>>,
    /// see-through, like glass
    #[serde(default)]
    pub glass: bool,
    /// the colour of its own material
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<[u8; 3]>,
    /// the short number of that material's name (`pattern::key`; 0: none)
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub mat: u32,
    /// sides where a rounded surface goes on, with the way the next piece looks: drawn only
    /// where the surface turns away from the eye
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub soft: Vec<([[f32; 3]; 2], [f32; 3])>,
    /// where each corner lies on its material's picture, in picture widths and heights (none:
    /// the picture is laid on as BIMCraft lays it)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uv: Vec<[f32; 2]>,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct ShapeDef {
    pub faces: Vec<ShapeFace>,
    /// its own symbol in plans, in the order it is drawn
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<PlanMark>,
    /// the shape is drawn under that symbol
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub both: bool,
    /// more of that symbol: what each plan cuts through at its own height (a door or window's
    /// frame and trim)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<ShapeCut>,
}
/// Part of a door or window's plan symbol that comes from its shape: where a plan's cut goes
/// through some of its faces, at that plan's own height.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct ShapeCut {
    /// a door's frame (`rvt_family::frame_plan`), or else what stands out of the faces of the
    /// wall the shape was made in, such as trim and a sill (`rvt_family::trim_plan`)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub frame: bool,
    /// those faces of the wall, across y
    #[serde(default)]
    pub host: [f64; 2],
    /// the shape's faces it cuts, by their place in its list (none: all of them)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<u32>,
    /// the detail levels its lines show at (as `PlanMark::levels`)
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub levels: u8,
}
/// How high above its level a plan is cut when it does not say (feet): the original's usual
/// 4'-0".
pub const PLAN_CUT: f64 = 4.0;
/// The top of a plan's view range above its level when it does not say (feet): 7'-6"
/// (estimated: the usual default).
pub const PLAN_TOP: f64 = 7.5;
/// How high above its level a ceiling plan is cut when it does not say (feet): 7'-6", as
/// the sample projects' ceiling plans mostly are.
pub const CEILING_CUT: f64 = 7.5;
/// A plane of a view range with no limit stands this far (feet) from its level.
pub const UNLIMITED: f64 = 1.0e4;

/// One line or area of a plan symbol, in feet from the component's own point.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct PlanMark {
    pub pts: Vec<[f64; 2]>,
    pub closed: bool,
    pub pen: u8,
    pub dash: bool,
    pub fill: Option<[u8; 3]>,
    /// the detail levels it shows at: 1 coarse, 2 medium, 4 fine, together; none, all of them
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub levels: u8,
}
impl PlanMark {
    /// Whether it shows at a view's detail level (0 coarse, 1 medium, 2 fine).
    pub fn shows_at(&self, detail: u8) -> bool {
        self.levels == 0 || self.levels & (1 << detail.min(2)) != 0
    }
}
/// How an element uses a shape: which one, and the shape's x, y and z directions and zero
/// point measured from the element's own place (its point, turned by its angle).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ShapeUse {
    pub def: u64,
    pub m: [f64; 12],
    /// how far the shape reaches above the element's lowest height (0: not kept)
    #[serde(default)]
    pub top: f64,
    /// made by one of the project's own families rather than brought by a file
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub family: bool,
    /// a door or window from a family file: where the faces of the wall it was made in stand,
    /// across the wall (its trim lies on them; in another wall it moves to that wall's faces)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<[f32; 2]>,
    /// a door or window from a family file: half the width and the height of its opening, in
    /// the shape's own measure (what stands in front of the opening stays with the leaf or sash)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole: Option<[f32; 2]>,
}
/// The shapes of a project. Shared rather than copied, so that keeping a copy of the
/// project for undo stays cheap however many shapes there are.
#[derive(Clone, Debug, Default)]
pub struct ShapeStore(pub std::sync::Arc<BTreeMap<u64, ShapeDef>>);
impl PartialEq for ShapeStore {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}
impl Serialize for ShapeStore {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(s)
    }
}
impl<'de> Deserialize<'de> for ShapeStore {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        BTreeMap::<u64, ShapeDef>::deserialize(d).map(|m| ShapeStore(std::sync::Arc::new(m)))
    }
}

/// A face of a true shape placed in the model: corners, outline segments, see-through, and the
/// colour of its own material.
pub type PlacedFace = (Vec<[f64; 3]>, Option<Vec<([f64; 3], [f64; 3])>>, bool, Option<[u8; 3]>, u32, Option<PictureMap>);
/// Where a point of a flat face lies on its picture: for across and up, the numbers that
/// multiply x, y and z, and the one added.
pub type PictureMap = [[f64; 4]; 2];
/// The picture map of a flat face from its corners and where they lie on the picture: taken
/// from three corners far apart (none when the corners lie on one line).
pub fn picture_map(pts: &[[f64; 3]], uv: &[[f32; 2]]) -> Option<PictureMap> {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let p0 = *pts.first()?;
    let i1 = (0..pts.len()).max_by(|a, b| dot(sub(pts[*a], p0), sub(pts[*a], p0)).total_cmp(&dot(sub(pts[*b], p0), sub(pts[*b], p0))))?;
    let e1 = sub(pts[i1], p0);
    let area = |i: usize| {
        let e = sub(pts[i], p0);
        let c = [e1[1] * e[2] - e1[2] * e[1], e1[2] * e[0] - e1[0] * e[2], e1[0] * e[1] - e1[1] * e[0]];
        dot(c, c)
    };
    let i2 = (0..pts.len()).max_by(|a, b| area(*a).total_cmp(&area(*b)))?;
    let e2 = sub(pts[i2], p0);
    let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
    let det = g11 * g22 - g12 * g12;
    if !(det > 1e-12 * g11 * g22) {
        return None;
    }
    let (h11, h12, h22) = (g22 / det, -g12 / det, g11 / det);
    let mut out = [[0.0; 4]; 2];
    for (k, row) in out.iter_mut().enumerate() {
        let (u0, d1, d2) = (uv[0][k] as f64, uv[i1][k] as f64 - uv[0][k] as f64, uv[i2][k] as f64 - uv[0][k] as f64);
        let (c1, c2) = (d1 * h11 + d2 * h12, d1 * h12 + d2 * h22);
        let a = [c1 * e1[0] + c2 * e2[0], c1 * e1[1] + c2 * e2[1], c1 * e1[2] + c2 * e2[2]];
        *row = [a[0], a[1], a[2], u0 - dot(a, p0)];
    }
    out.iter().flatten().all(|x| x.is_finite()).then_some(out)
}

/// Across a door or window's wall: its trim moves to the faces of the wall it stands in, and
/// the rest keeps its depth, in the middle of the wall (`Doc::opening_fit`). `around`: the face
/// or line belongs to what stands around the opening (`around_opening`).
pub fn across_wall(fit: Option<([f32; 2], f64)>, around: bool, y: f64) -> f64 {
    let ([lo, hi], half) = match fit {
        Some(f) => (f.0.map(|v| v as f64), f.1),
        None => return y,
    };
    match y {
        y if y <= lo && around => y - lo - half,
        y if y >= hi && around => y - hi + half,
        y => y - (lo + hi) * 0.5,
    }
}
/// Whether a face or line of a door or window's shape, about its middle point `x` along the
/// wall and `z` up, stands around the opening (frame, trim, sill) rather than in front of it
/// (a leaf, a sash, a handle). Decided for a whole face, so that it stays in one piece.
pub fn around_opening(hole: Option<[f32; 2]>, x: f64, z: f64) -> bool {
    hole.map_or(true, |[hw, h]| x.abs() > hw as f64 - 0.01 || z > h as f64 - 0.01 || z < 0.01)
}

impl Doc {
    /// The plan symbol of an element's family where the element stands, and whether the shape
    /// is drawn under it; nothing when the family has none.
    pub fn plan_marks(&self, e: &Element) -> Option<(Vec<PlanMark>, bool)> {
        self.plan_marks_at(e, None)
    }
    /// The same, for a plan cut at the height `cut` (none: the usual height above the
    /// element's level): what its shape gives where the cut goes through it, such as a door's
    /// frame, is cut there.
    pub fn plan_marks_at(&self, e: &Element, cut: Option<f64>) -> Option<(Vec<PlanMark>, bool)> {
        let u = e.shape.as_ref()?;
        // (a family of the project's own, or one a family file brought: a door or window's)
        let def = if u.family { self.kit.family_shapes.0.get(&u.def) } else { self.shapes.0.get(&u.def).filter(|_| matches!(e.kind, Kind::Door | Kind::Window)) };
        let def = def.filter(|d| !d.plan.is_empty() || !d.cuts.is_empty())?;
        let (o, angle) = self.shape_frame(e)?;
        let (m, fit) = if u.family { (u.m, None) } else { self.opening_fit(e, u) };
        let m = &m;
        let local = self.cut_in_shape(e, cut.unwrap_or(self.elev(e.level) + PLAN_CUT));
        let mut cuts: Vec<PlanMark> = vec![];
        for c in def.cuts.iter().filter(|_| local.is_some()) {
            let faces: Vec<&ShapeFace> = if c.faces.is_empty() { def.faces.iter().collect() } else { c.faces.iter().filter_map(|i| def.faces.get(*i as usize)).collect() };
            // (a cut above or below them all goes through them halfway up: a stand-in for how
            // they look from above, as the original draws what lies below its cut; their ends
            // and tops, such as a door's head, would cross the opening)
            let zs = || faces.iter().flat_map(|f| f.pts.iter()).map(|p| p[2]);
            let (lo, hi) = (zs().fold(f32::MAX, f32::min), zs().fold(f32::MIN, f32::max));
            if lo > hi {
                continue;
            }
            let local = local.filter(|z| *z > lo && *z < hi).unwrap_or((lo + hi) * 0.5);
            let lines = if c.frame { crate::rvt_family::frame_plan(&faces, local) } else { crate::rvt_family::trim_plan(&faces, c.host, local) };
            cuts.extend(lines.into_iter().map(|l| PlanMark { pts: l.iter().map(|p| [p[0] as f64, p[1] as f64]).collect(), closed: false, pen: 1, dash: false, fill: None, levels: c.levels }));
        }
        let at = |p: &[f64; 2], around: bool| {
            let p = [p[0], across_wall(fit, around, p[1])];
            let q = p2(m[0] * p[0] + m[3] * p[1] + m[9], m[1] * p[0] + m[4] * p[1] + m[10]).rot(angle);
            [o[0] + q.x, o[1] + q.y]
        };
        // (a line of a door or window's plan that lies outside the faces of the wall its family
        // was made in, such as trim or a sill, moves to the faces of this one; one reaching well
        // out of the wall is a door's leaf or its swing, and stays with the leaf)
        let around = |k: &PlanMark| !fit.is_some_and(|(f, _)| k.pts.iter().any(|p| p[1] > f[1] as f64 + 0.5 || p[1] < f[0] as f64 - 0.5));
        Some((def.plan.iter().chain(cuts.iter()).map(|k| PlanMark { pts: k.pts.iter().map(|p| at(p, around(k))).collect(), ..k.clone() }).collect(), def.both))
    }
    /// The height `cut` (feet) in an element's shape's own directions, measured as its 3D
    /// shape is placed (from the element's base, such as a window's sill); none when the shape
    /// does not stand upright.
    pub fn cut_in_shape(&self, e: &Element, cut: f64) -> Option<f32> {
        let u = e.shape.as_ref()?;
        let (o, _) = self.shape_frame(e)?;
        let (m, _) = if u.family { (u.m, None) } else { self.opening_fit(e, u) };
        (m[8].abs() > 1e-9 && m[2].abs() < 1e-6 && m[5].abs() < 1e-6).then(|| ((cut - o[2] - m[11]) / m[8]) as f32)
    }
    /// How a door or window's shape stands: its directions, mirrored when the door or window is
    /// turned to its other hand or its other side, and where the faces of the wall the shape was
    /// made in stood with half the width of the wall it stands in (other things: as they are).
    pub fn opening_fit(&self, e: &Element, u: &ShapeUse) -> ([f64; 12], Option<([f32; 2], f64)>) {
        let mut m = u.m;
        if !matches!(e.kind, Kind::Door | Kind::Window) {
            return (m, None);
        }
        for (on, k) in [(e.flip, 0), (e.flip2, 3)] {
            if on {
                m[k] = -m[k];
                m[k + 1] = -m[k + 1];
                m[k + 2] = -m[k + 2];
            }
        }
        (m, u.wall.zip(self.hosted_frame(e).map(|f| f.3)).filter(|(f, _)| f[0] < f[1]))
    }
    /// An element's own place: its point (at its lowest height) and the angle of its x direction.
    pub fn shape_frame(&self, e: &Element) -> Option<([f64; 3], f64)> {
        let z = self.z_range(e).0;
        if e.kind.geo() == Geo::Hosted {
            let (c, d, _, _) = self.hosted_frame(e)?;
            return Some(([c.x, c.y, z], d.angle()));
        }
        let p = e.pts.first()?;
        Some(([p.x, p.y, z], if e.kind.geo() == Geo::Point { e.rot } else { 0.0 }))
    }
    /// For each face of a component made here: where its rounded surface turns away from an
    /// eye looking along `f` (a face is seen when it looks back by more than `least`).
    pub fn round_edges(&self, e: &Element, f: [f64; 3], least: f64) -> Vec<Vec<([f64; 3], [f64; 3])>> {
        let Some(u) = e.shape.as_ref().filter(|u| u.family) else { return vec![] };
        let (Some(def), Some((o, angle))) = (self.kit.family_shapes.0.get(&u.def), self.shape_frame(e)) else { return vec![] };
        if def.faces.iter().all(|x| x.soft.is_empty()) {
            return vec![];
        }
        let (s, c) = angle.sin_cos();
        let m = &u.m;
        let way = |p: [f64; 3]| {
            let l = [m[0] * p[0] + m[3] * p[1] + m[6] * p[2], m[1] * p[0] + m[4] * p[1] + m[7] * p[2], m[2] * p[0] + m[5] * p[1] + m[8] * p[2]];
            [c * l[0] - s * l[1], s * l[0] + c * l[1], l[2]]
        };
        let at = |p: &[f32; 3]| {
            let q = way(p.map(|x| x as f64));
            let w = [c * m[9] - s * m[10], s * m[9] + c * m[10], m[11]];
            [o[0] + q[0] + w[0], o[1] + q[1] + w[1], o[2] + q[2] + w[2]]
        };
        let seen = |n: [f64; 3]| {
            let n = way(n);
            -(n[0] * f[0] + n[1] * f[1] + n[2] * f[2]) > least
        };
        def.faces
            .iter()
            .map(|x| {
                let mut n = [0.0f64; 3];
                for i in 1..x.pts.len().saturating_sub(1) {
                    let d = |j: usize, k: usize| (x.pts[j][k] - x.pts[0][k]) as f64;
                    for k in 0..3 {
                        let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                        n[k] += d(i, a) * d(i + 1, b) - d(i, b) * d(i + 1, a);
                    }
                }
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
                if !seen(n.map(|v| v / l)) {
                    return vec![];
                }
                x.soft.iter().filter(|s| !seen(s.1.map(|v| v as f64))).map(|s| (at(&s.0[0]), at(&s.0[1]))).collect()
            })
            .collect()
    }
    /// The faces of an element's true shape where the element now stands. None when the
    /// element has no true shape.
    pub fn shape_faces(&self, e: &Element) -> Option<Vec<PlacedFace>> {
        let u = e.shape.as_ref()?;
        let def = if u.family { &self.kit.family_shapes } else { &self.shapes }.0.get(&u.def)?;
        let (o, angle) = self.shape_frame(e)?;
        let (s, c) = angle.sin_cos();
        let (m, fit) = self.opening_fit(e, u);
        let m = &m;
        let at = |p: &[f32; 3], around: bool| -> [f64; 3] {
            let (px, py, pz) = (p[0] as f64, across_wall(fit, around, p[1] as f64), p[2] as f64);
            let l = [m[0] * px + m[3] * py + m[6] * pz + m[9], m[1] * px + m[4] * py + m[7] * pz + m[10], m[2] * px + m[5] * py + m[8] * pz + m[11]];
            [o[0] + c * l[0] - s * l[1], o[1] + s * l[0] + c * l[1], o[2] + l[2]]
        };
        // a mirrored placement turns every face inside out: put them back
        let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[3] * (m[1] * m[8] - m[2] * m[7]) + m[6] * (m[1] * m[5] - m[2] * m[4]);
        Some(
            def.faces
                .iter()
                .map(|f| {
                    let n = f.pts.len().max(1) as f64;
                    let mid = |k: usize| f.pts.iter().map(|p| p[k] as f64).sum::<f64>() / n;
                    let around = around_opening(u.hole, mid(0), mid(2));
                    let at = |p: &[f32; 3]| at(p, around);
                    let pts: Vec<[f64; 3]> = f.pts.iter().map(at).collect();
                    let uv = if f.uv.len() == pts.len() { picture_map(&pts, &f.uv) } else { None };
                    let mut pts = pts;
                    if det < 0.0 {
                        pts.reverse();
                    }
                    (pts, f.lines.as_ref().map(|l| l.iter().map(|s| (at(&s[0]), at(&s[1]))).collect()), f.glass, f.paint, f.mat, uv)
                })
                .collect(),
        )
    }
}

/// What a file says about the stair an element is a part of, and about the part itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StairFacts {
    /// the whole stair's number in the file: parts with the same number make one stair
    pub stair: i64,
    pub ty: String,
    pub base: String,
    pub top: String,
    pub height: f64,
    pub risers: u32,
    pub riser: f64,
    pub tread: f64,
    /// what the type asks: riser at most, tread at least, width of a run at least
    pub max_riser: f64,
    pub min_tread: f64,
    pub min_width: f64,
    /// the comfort rule: risers and treads counted, least and most
    pub rule: [f64; 4],
    /// this part, when it is a run: its risers and its width
    pub run_risers: u32,
    pub run_width: f64,
}

/// What a file says about the type of a railing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RailFacts {
    pub ty: String,
    pub height: f64,
    /// heights of the rails below the top one
    pub rails: Vec<f64>,
}

pub struct StairCalc {
    pub n: usize,
    pub riser: f64,
    pub tread: f64,
    pub run: f64,
    pub height: f64,
}

/// Ramp limits read from the original: slope 1:12, longest run 30 ft / 10 m.
pub const RAMP_MAX_SLOPE: f64 = 1.0 / 12.0;
/// Orders two cell texts the way a person reads them: runs of digits count as numbers
/// ("A2" before "A10"), everything else letter by letter without regard to capitals.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            let run = |s: &[char], from: usize| -> (usize, String) {
                let mut k = from;
                while k < s.len() && s[k].is_ascii_digit() {
                    k += 1;
                }
                (k, s[from..k].iter().collect::<String>().trim_start_matches('0').to_string())
            };
            let ((ni, da), (nj, db)) = (run(&x, i), run(&y, j));
            let o = da.len().cmp(&db.len()).then_with(|| da.cmp(&db));
            if o != Ordering::Equal {
                return o;
            }
            i = ni;
            j = nj;
        } else {
            let o = x[i].to_lowercase().cmp(y[j].to_lowercase());
            if o != Ordering::Equal {
                return o;
            }
            i += 1;
            j += 1;
        }
    }
    (x.len() - i).cmp(&(y.len() - j))
}

pub fn ramp_max_len(u: UnitSys) -> f64 {
    match u {
        UnitSys::Metric => mm(10000.0),
        UnitSys::Imperial => 30.0,
    }
}

fn default_types() -> Vec<ElemType> {
    use Kind::*;
    let t = |kind: Kind, name: &str, w: f64, h: f64, d: f64, material: &str| ElemType { kind, name: name.into(), w: mm(w), h: mm(h), d: mm(d), material: material.into() };
    vec![
        t(Wall, "Generic Wall 200 mm", 200.0, 8000.0, 0.0, "Concrete block"),
        t(Wall, "Exterior Wall 300 mm", 300.0, 8000.0, 0.0, "Brick and block"),
        t(Wall, "Interior Partition 100 mm", 100.0, 8000.0, 0.0, "Gypsum board on studs"),
        t(Wall, "Structural Wall 250 mm", 250.0, 8000.0, 0.0, "Reinforced concrete"),
        t(CurtainWall, "Glazed Curtain Wall", 50.0, 8000.0, 1500.0, "Glass"),
        t(CurtainWall, "Storefront", 50.0, 3000.0, 1200.0, "Glass"),
        t(CurtainWall, "Curtain Wall 4 Panels", 50.0, 8000.0, 0.0, "Glass"),
        t(Door, "Single Door 900 x 2100", 900.0, 2100.0, 0.0, "Wood"),
        t(Door, "Single Door 800 x 2100", 800.0, 2100.0, 0.0, "Wood"),
        t(Door, "Double Door 1800 x 2100", 1800.0, 2100.0, 0.0, "Wood"),
        t(Window, "Fixed Window 1200 x 1500", 1200.0, 1500.0, 900.0, "Glass"),
        t(Window, "Fixed Window 600 x 600", 600.0, 600.0, 1500.0, "Glass"),
        t(Window, "Wide Window 1800 x 1500", 1800.0, 1500.0, 900.0, "Glass"),
        t(Floor, "Generic Floor 150 mm", 0.0, 150.0, 0.0, "Concrete"),
        t(Floor, "Generic Floor 300 mm", 0.0, 300.0, 0.0, "Concrete"),
        t(Floor, "Foundation Slab 300 mm", 0.0, 300.0, 0.0, "Reinforced concrete"),
        t(Roof, "Generic Roof 400 mm", 0.0, 400.0, 0.0, "Roof tiles on timber"),
        t(Roof, "Generic Roof 125 mm", 0.0, 125.0, 0.0, "Metal deck"),
        t(Roof, "Sloped Glazing 100 mm", 0.0, 100.0, 0.0, "Glass"),
        t(Ceiling, "Grid Ceiling 600 x 600", 0.0, 50.0, 2600.0, "Mineral tile"),
        t(Ceiling, "Plain Ceiling", 0.0, 30.0, 2600.0, "Gypsum board"),
        t(Column, "Rectangular Column 450 x 450", 450.0, 0.0, 450.0, "Plaster"),
        t(Column, "Rectangular Column 300 x 300", 300.0, 0.0, 300.0, "Plaster"),
        t(StructColumn, "Concrete Column 450 x 450", 450.0, 0.0, 450.0, "Reinforced concrete"),
        t(StructColumn, "Steel Column 254 x 254", 254.0, 0.0, 254.0, "Steel"),
        t(Beam, "Steel Beam 200 x 400", 200.0, 400.0, 0.0, "Steel"),
        t(Beam, "Concrete Beam 300 x 600", 300.0, 600.0, 0.0, "Reinforced concrete"),
        t(Brace, "Steel Brace 150 x 150", 150.0, 150.0, 0.0, "Steel"),
        t(Foundation, "Footing 1200 x 1200 x 450", 1200.0, 450.0, 1200.0, "Reinforced concrete"),
        t(Foundation, "Footing 1800 x 1800 x 600", 1800.0, 600.0, 1800.0, "Reinforced concrete"),
        t(WallFooting, "Strip Footing 900 x 300", 900.0, 300.0, 0.0, "Reinforced concrete"),
        // riser, tread and width limits as the original's default metric template sets them
        t(Stair, "Assembled stair", 1000.0, 190.0, 250.0, "Steel and wood"),
        t(Stair, "Cast-in-place stair", 1000.0, 180.0, 280.0, "Concrete"),
        t(Stair, "Precast stair", 1000.0, 180.0, 280.0, "Precast concrete"),
        t(Ramp, "Ramp 1", 1000.0, 150.0, 0.0, "Concrete"),
        t(Railing, "Railing 900 mm", 50.0, 900.0, 140.0, "Steel"),
        t(Railing, "Guardrail 1100 mm", 50.0, 1100.0, 140.0, "Steel"),
        t(Furniture, "Desk 1500 x 750", 1500.0, 750.0, 750.0, "Wood"),
        t(Furniture, "Chair 500 x 500", 500.0, 450.0, 500.0, "Fabric"),
        t(Furniture, "Bed 1500 x 2000", 1500.0, 500.0, 2000.0, "Fabric"),
        t(Furniture, "Sofa 2000 x 900", 2000.0, 800.0, 900.0, "Fabric"),
        t(Furniture, "Table 1800 x 900", 1800.0, 750.0, 900.0, "Wood"),
        t(Furniture, "Wardrobe 1200 x 600", 1200.0, 2000.0, 600.0, "Wood"),
        t(Plumbing, "Toilet 400 x 700", 400.0, 400.0, 700.0, "Porcelain"),
        t(Plumbing, "Sink 600 x 450", 600.0, 850.0, 450.0, "Porcelain"),
        t(Plumbing, "Bathtub 1700 x 750", 1700.0, 550.0, 750.0, "Acrylic"),
        t(Plumbing, "Shower 900 x 900", 900.0, 100.0, 900.0, "Acrylic"),
        t(MechEquip, "Air Handling Unit 2000 x 1200", 2000.0, 1500.0, 1200.0, "Steel"),
        t(MechEquip, "Boiler 800 x 800", 800.0, 1600.0, 800.0, "Steel"),
        t(AirTerminal, "Supply Diffuser 600 x 600", 600.0, 100.0, 600.0, "Aluminium"),
        t(Sprinkler, "Pendent Sprinkler", 100.0, 100.0, 100.0, "Brass"),
        t(Light, "Ceiling Light 600 x 600", 600.0, 80.0, 600.0, "Aluminium"),
        t(Light, "Downlight 200", 200.0, 100.0, 200.0, "Aluminium"),
        t(ElecFixture, "Duplex Receptacle", 120.0, 120.0, 60.0, "Plastic"),
        t(ElecEquip, "Panelboard 600 x 150", 600.0, 1200.0, 150.0, "Steel"),
        t(Duct, "Rectangular Duct 400 x 300", 400.0, 300.0, 0.0, "Galvanized steel"),
        t(Duct, "Rectangular Duct 600 x 400", 600.0, 400.0, 0.0, "Galvanized steel"),
        t(Pipe, "Pipe 100 mm", 100.0, 100.0, 0.0, "Copper"),
        t(Pipe, "Pipe 50 mm", 50.0, 50.0, 0.0, "Copper"),
        t(CableTray, "Cable Tray 300 x 100", 300.0, 100.0, 0.0, "Steel"),
        t(Conduit, "Conduit 25 mm", 25.0, 25.0, 0.0, "Steel"),
        t(Topo, "Ground 1000 mm", 0.0, 1000.0, 0.0, "Earth"),
        t(SiteComp, "Tree 4 m", 3000.0, 4000.0, 3000.0, "Vegetation"),
        t(SiteComp, "Parking Space 2500 x 5000", 2500.0, 20.0, 5000.0, "Paint"),
        t(Text, "2.5 mm Text", 0.0, 2.5, 0.0, ""),
        t(Text, "3.5 mm Text", 0.0, 3.5, 0.0, ""),
        t(Text, "5 mm Text", 0.0, 5.0, 0.0, ""),
        t(ModelText, "Model Text 600 mm", 0.0, 600.0, 150.0, "Steel"),
        t(Dim, "Linear 2.5 mm", 0.0, 2.5, 0.0, ""),
        t(AngDim, "Angular 2.5 mm", 0.0, 2.5, 0.0, ""),
        t(Tag, "Tag 2.5 mm", 0.0, 2.5, 0.0, ""),
        t(SpotElev, "Spot Elevation 2.5 mm", 0.0, 2.5, 0.0, ""),
        t(Region, "Solid Grey", 0.0, 0.0, 0.0, ""),
        t(Region, "Diagonal Hatch", 0.0, 0.0, 0.0, ""),
    ]
}

impl ElemType {
    fn to_feet(&mut self) {
        self.name = name_in_feet(&self.name);
        for x in [&mut self.w, &mut self.h, &mut self.d] {
            *x = inches_for(*x / MM) / 12.0;
        }
    }
}
impl Doc {
    pub fn new(units: UnitSys) -> Doc {
        let mut d = Doc {
            kit: Default::default(),
            next_id: 1, units, levels: vec![], grids: vec![], elems: vec![], types: default_types(), views: vec![], phases: vec![], phase_filters: vec![], area_step: 0.0, areas: vec![], groups: vec![], paints: BTreeMap::new(), patterns: BTreeMap::new(), mat_looks: BTreeMap::new(), mat_pics: BTreeMap::new(), layers: vec![],
            info: ProjectInfo { name: "Project Name".into(), number: "0001".into(), client: "Owner".into(), address: "Enter address here".into(), author: "Author".into(), status: "Project Status".into(), issue_date: "Issue Date".into() },
            from_file: Default::default(),
            snaps: Snaps::for_units(units),
            pictures: vec![],
            shapes: ShapeStore::default(),
            type_shapes: Default::default(),
            sel_sets: vec![],
            templates: vec![],
            start_view: 0,
        };
        if units == UnitSys::Imperial {
            // imperial defaults read from the original (see MECHANICS.md); the other types get
            // the customary sizes next to their metric ones
            for t in &mut d.types {
                if !matches!((t.kind, t.name.as_str()), (Kind::Railing, "Railing 900 mm") | (Kind::Ramp | Kind::Stair, _) | (Kind::Roof, "Sloped Glazing 100 mm")) {
                    t.to_feet();
                    continue;
                }
                match (t.kind, t.name.as_str()) {
                    (Kind::Railing, "Railing 900 mm") => {
                        t.name = "Railing 3'".into();
                        t.h = 3.0;
                        t.d = 5.5 / 12.0;
                    }
                    (Kind::Ramp, _) => t.h = 0.25,
                    // the original's default imperial template: 7" risers, 36" wide; 11" treads on the
                    // assembled stair and 12" on the concrete ones
                    (Kind::Stair, n) => {
                        t.w = 3.0;
                        t.h = 7.0 / 12.0;
                        t.d = if n == "Assembled stair" { 11.0 / 12.0 } else { 1.0 };
                    }
                    (Kind::Roof, "Sloped Glazing 100 mm") => {
                        t.name = "Sloped Glazing 4\"".into();
                        t.h = 4.0 / 12.0;
                    }
                    _ => {}
                }
            }
        }
        let h2 = if units == UnitSys::Metric { mm(4000.0) } else { 10.0 };
        d.add_level("Level 1", 0.0, true);
        d.add_level("Level 2", h2, true);
        for (name, deg) in [("North", 270.0f64), ("East", 180.0), ("South", 90.0), ("West", 0.0)] {
            let id = d.new_id();
            d.views.push(View { id, kind: ViewKind::Elevation, name: name.into(), dir: deg.to_radians(), scale: d.default_scale(), ..Default::default() });
        }
        let id = d.new_id();
        d.views.push(View { id, kind: ViewKind::ThreeD, name: "{3D}".into(), scale: d.default_scale(), style: 2, ..Default::default() });
        d
    }
    /// A new project that takes its levels (name, height in feet) from somewhere else, such as
    /// one of the original program's files. Falls back to the usual two levels when given none.
    pub fn with_levels(units: UnitSys, levels: &[(String, f64)]) -> Doc {
        let mut d = Doc::new(units);
        let usable: Vec<&(String, f64)> = levels.iter().filter(|l| !l.0.trim().is_empty() && l.1.is_finite() && l.1.abs() < 100_000.0).collect();
        if usable.is_empty() {
            return d;
        }
        let old: Vec<Id> = d.levels.iter().map(|l| l.id).collect();
        d.views.retain(|v| !(matches!(v.kind, ViewKind::Plan | ViewKind::Ceiling) && old.contains(&v.level)));
        d.levels.clear();
        for (name, elev) in usable {
            if !d.levels.iter().any(|l| l.name == *name) {
                d.add_level(name, *elev, true);
            }
        }
        d
    }
    /// Default drawing scale read from the original: 1:100 metric, 1/8" = 1'-0" (1:96) imperial.
    pub fn default_scale(&self) -> f64 {
        match self.units {
            UnitSys::Metric => 100.0,
            UnitSys::Imperial => 96.0,
        }
    }
    pub fn new_id(&mut self) -> Id {
        let i = self.next_id;
        self.next_id += 1;
        i
    }
    pub fn add_level(&mut self, name: &str, elev: f64, with_views: bool) -> Id {
        let id = self.new_id();
        self.levels.push(Level { id, name: name.into(), file_id: 0, elev, words: vec![] });
        self.levels.sort_by(|a, b| a.elev.partial_cmp(&b.elev).unwrap());
        if with_views {
            for kind in [ViewKind::Plan, ViewKind::Ceiling] {
                let vid = self.new_id();
                self.views.push(View { id: vid, kind, name: name.into(), level: id, scale: self.default_scale(), ..Default::default() });
            }
        }
        id
    }
    pub fn level(&self, id: Id) -> Option<&Level> {
        self.levels.iter().find(|l| l.id == id)
    }
    pub fn elev(&self, id: Id) -> f64 {
        self.level(id).map(|l| l.elev).unwrap_or(0.0)
    }
    pub fn level_name(&self, id: Id) -> String {
        self.level(id).map(|l| l.name.clone()).unwrap_or_else(|| "-".into())
    }
    pub fn level_above(&self, id: Id) -> Option<&Level> {
        let e = self.elev(id);
        self.levels.iter().filter(|l| l.elev > e + 1e-6).min_by(|a, b| a.elev.partial_cmp(&b.elev).unwrap())
    }
    pub fn get(&self, id: Id) -> Option<&Element> {
        self.elems.iter().find(|e| e.id == id)
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.elems.iter_mut().find(|e| e.id == id)
    }
    pub fn view(&self, id: Id) -> Option<&View> {
        self.views.iter().find(|v| v.id == id)
    }
    pub fn view_mut(&mut self, id: Id) -> Option<&mut View> {
        self.views.iter_mut().find(|v| v.id == id)
    }
    pub fn types_of(&self, k: Kind) -> Vec<&ElemType> {
        self.types.iter().filter(|t| t.kind == k).collect()
    }
    pub fn find_type(&self, k: Kind, name: &str) -> Option<&ElemType> {
        let named = |n: &str| self.types.iter().find(|t| t.kind == k && t.name == n);
        // (the usual types have other names in a project of feet and inches)
        named(name).or_else(|| if self.units == UnitSys::Imperial && name.bytes().any(|b| b.is_ascii_digit()) { named(&name_in_feet(name)) } else { None })
    }
    /// Adds a type, its sizes in millimetres; in a project of feet and inches it gets the
    /// customary size next to them.
    pub fn add_type(&mut self, kind: Kind, name: &str, w: f64, h: f64, d: f64, material: &str) {
        let mut t = ElemType { kind, name: name.to_string(), w: mm(w), h: mm(h), d: mm(d), material: material.to_string() };
        if self.units == UnitSys::Imperial {
            t.to_feet();
        }
        self.types.push(t);
    }
    /// Builds a new element of a kind with its type's sizes applied.
    pub fn make(&mut self, kind: Kind, level: Id, ty: Option<&str>) -> Element {
        let id = self.new_id();
        if !self.types.iter().any(|t| t.kind == kind) {
            // (projects saved before these kinds existed get their usual types when first used)
            for (k, name, w, h, d, material) in crate::kit::KIT_TYPES.iter().filter(|t| t.0 == kind) {
                self.add_type(*k, name, *w, *h, *d, material);
            }
        }
        let mut e = Element { id, kind, level, ..Default::default() };
        let t = ty.and_then(|n| self.find_type(kind, n)).or_else(|| self.types.iter().find(|t| t.kind == kind)).cloned();
        if let Some(t) = t {
            e.ty = t.name.clone();
            e.w = t.w;
            e.h = t.h;
            e.d = t.d;
            if !self.type_shapes.is_empty() && (kind.geo() == Geo::Point || matches!(kind, Kind::Door | Kind::Window)) {
                e.shape = self.type_shapes.get(&type_key(kind, &e.ty)).cloned();
            }
        }
        match kind {
            Kind::Wall | Kind::CurtainWall => {
                e.top = self.level_above(level).map(|l| l.id);
                e.d = 0.0;
                e.structural = e.ty.contains("Structural");
            }
            Kind::Column | Kind::StructColumn | Kind::Stair | Kind::Ramp | Kind::Brace => {
                e.top = self.level_above(level).map(|l| l.id);
                e.structural = matches!(kind, Kind::StructColumn | Kind::Brace);
            }
            Kind::Ceiling => {
                e.off = e.d;
                e.d = 0.0;
            }
            Kind::Roof => e.slope = 30f64.to_radians(),
            Kind::Door | Kind::Window => {
                e.mark = format!("{}", self.elems.iter().filter(|x| x.kind == kind).count() + 1);
                if kind == Kind::Door {
                    e.d = 0.0;
                }
            }
            Kind::Room => {
                e.text = "Room".into();
                e.mark = format!("{}", self.elems.iter().filter(|x| x.kind == Kind::Room).count() + 1);
            }
            Kind::Duct | Kind::Pipe | Kind::CableTray | Kind::Conduit | Kind::AirTerminal | Kind::Light | Kind::Sprinkler => e.off = mm(2700.0),
            Kind::Beam | Kind::Foundation | Kind::WallFooting | Kind::Topo => e.structural = kind != Kind::Topo,
            Kind::ElecFixture => e.off = mm(300.0),
            Kind::Text => e.text = "Text".into(),
            Kind::ModelText => e.text = "Model Text".into(),
            Kind::SectionMark => e.d = 30.0,
            Kind::Fitting => e.off = mm(2700.0),
            // (a load to start from: the size and the case it belongs to are changed in Properties)
            Kind::PointLoad | Kind::LineLoad | Kind::AreaLoad => {
                let (name, size) = match kind {
                    Kind::PointLoad => ("Force Z (kN)", -10.0),
                    Kind::LineLoad => ("Force Z (kN/m)", -5.0),
                    _ => ("Force Z (kN/m²)", -2.0),
                };
                e.set_prop(name, size);
                e.set_prop("Load Case", "Live");
            }
            Kind::Space | Kind::Area => {
                e.text = if kind == Kind::Space { "Space".into() } else { self.table("Area Types").first().map(|r| r[0].clone()).unwrap_or_else(|| "Area".into()) };
                e.mark = format!("{}", self.elems.iter().filter(|x| x.kind == kind).count() + 1);
            }
            _ => {}
        }
        // things that stand on the work plane
        if self.kit.plane.0 == level && matches!(kind, Kind::Furniture | Kind::Beam | Kind::Mass | Kind::InPlace | Kind::MechEquip | Kind::Generic | Kind::ModelText | Kind::ModelLine | Kind::Steel) {
            e.off += self.kit.plane.1;
        }
        e
    }
    pub fn set_type(&mut self, id: Id, name: &str) {
        let Some(e) = self.get(id) else { return };
        let Some(t) = self.find_type(e.kind, name).cloned() else { return };
        // the shape that goes with the type changes with it (a shape of the element's own stays)
        let (was, now) = (self.type_shapes.get(&type_key(e.kind, &e.ty)).cloned(), self.type_shapes.get(&type_key(e.kind, &t.name)).cloned());
        let e = self.get_mut(id).unwrap();
        if (e.kind.geo() == Geo::Point || matches!(e.kind, Kind::Door | Kind::Window)) && (now.is_some() || (was.is_some() && e.shape == was)) && !e.shape.as_ref().is_some_and(|s| s.family) {
            e.shape = now;
        }
        e.ty = t.name;
        match e.kind {
            Kind::Wall | Kind::CurtainWall => e.w = t.w,
            Kind::Door | Kind::Window => {
                e.w = t.w;
                e.h = t.h;
            }
            Kind::Ceiling => e.h = t.h,
            _ => {
                e.w = t.w;
                e.h = t.h;
                e.d = t.d;
            }
        }
    }
    /// Removes elements along with whatever they carry (hosted doors, tags, section drawings).
    pub fn remove(&mut self, ids: &[Id]) {
        let mut all: HashSet<Id> = ids.iter().copied().collect();
        loop {
            let more: Vec<Id> = self.elems.iter().filter(|e| e.host.map(|h| all.contains(&h)).unwrap_or(false) && !all.contains(&e.id)).map(|e| e.id).collect();
            if more.is_empty() {
                break;
            }
            all.extend(more);
        }
        self.elems.retain(|e| !all.contains(&e.id));
        self.grids.retain(|g| !all.contains(&g.id));
        if self.levels.len() > 1 {
            let before: Vec<Id> = self.levels.iter().map(|l| l.id).collect();
            self.levels.retain(|l| !all.contains(&l.id));
            if self.levels.is_empty() {
                // never leave the project without a level
                self.levels.push(Level { id: before[0], name: "Level 1".into(), file_id: 0, elev: 0.0, words: vec![] });
            }
        }
        let gone: Vec<Id> = self.views.iter().filter(|v| v.src.map(|s| all.contains(&s)).unwrap_or(false)).map(|v| v.id).collect();
        self.views.retain(|v| !gone.contains(&v.id));
        for v in &mut self.views {
            v.placed.retain(|p| !all.contains(&p.id) && !gone.contains(&p.view));
        }
    }
    pub fn remove_view(&mut self, id: Id) {
        let src = self.view(id).and_then(|v| v.src);
        self.views.retain(|v| v.id != id);
        for v in &mut self.views {
            v.placed.retain(|p| p.view != id);
        }
        self.elems.retain(|e| e.view != Some(id) && Some(e.id) != src);
    }

    // ---------- derived numbers ----------
    /// The top of a door or window above the level its wall stands on.
    pub fn head_height(&self, e: &Element) -> f64 {
        let level = e.host.and_then(|h| self.get(h)).map(|h| h.level).unwrap_or(e.level);
        self.z_range(e).1 - self.elev(level)
    }
    pub fn z_range(&self, e: &Element) -> (f64, f64) {
        let base = self.elev(e.level) + e.off;
        // a stair or railing brought in with its true shape is as high as that shape
        if let (Some(u), Kind::Stair | Kind::Railing) = (&e.shape, e.kind) {
            if u.top > 1e-6 {
                return (base, base + u.top);
            }
        }
        let up = |fallback: f64| -> f64 {
            let z = match e.top.and_then(|t| self.level(t)) {
                Some(l) => l.elev,
                None => base + fallback,
            };
            if z > base + 1e-6 { z } else { base + fallback }
        };
        use Kind::*;
        match e.kind {
            Wall | CurtainWall => {
                let z1 = match e.top.and_then(|t| self.level(t)) {
                    Some(l) if l.elev + e.d > base + 1e-6 => l.elev + e.d,
                    _ => base + e.h.max(0.5),
                };
                (base, z1)
            }
            Column | StructColumn | Brace | Stair => (base, up(10.0)),
            // default ramp height read from the original: 3 ft
            Ramp => (base, up(3.0)),
            Floor | Topo | Foundation | WallFooting | Beam => (base - e.h, base),
            Roof | Ceiling => (base, base + e.h),
            Door => (base, base + e.h),
            Window => (base + e.d, base + e.d + e.h),
            Duct | Pipe | CableTray | Conduit => (base - e.h * 0.5, base + e.h * 0.5),
            Railing => (base, base + e.h),
            Matchline | ScopeBox => (-1.0e4, 1.0e4),
            Fitting => (base - e.h * 0.5, base + e.h * 0.5),
            Rebar | RebarArea => (base, base + e.w.max(0.01)),
            _ => (base, base + e.h),
        }
    }
    /// Number of panels along a curtain wall: by the type's grid spacing, or the
    /// original's default "fixed number" rule of 4 when the type has no spacing.
    pub fn curtain_divisions(&self, e: &Element, len: f64) -> usize {
        let sp = self.find_type(e.kind, &e.ty).map(|t| t.d).unwrap_or(0.0);
        if sp <= 1e-6 {
            4
        } else {
            (len / sp).round().max(1.0) as usize
        }
    }
    pub fn stair_calc(&self, e: &Element) -> StairCalc {
        let (z0, z1) = self.z_range(e);
        let height = (z1 - z0).max(0.1);
        let max_r = if e.h > 1e-6 { e.h } else { mm(180.0) };
        let n = ((height / max_r) - 1e-9).ceil().max(1.0) as usize;
        let tread = if e.d > 1e-6 { e.d } else { mm(280.0) };
        StairCalc { n, riser: height / n as f64, tread, run: (n.max(1) - 1) as f64 * tread, height }
    }
    /// Start, end and centre of a door or window along its wall.
    pub fn hosted_frame(&self, e: &Element) -> Option<(P2, P2, P2, f64)> {
        let w = self.get(e.host?)?;
        if w.pts.len() < 2 {
            return None;
        }
        let d = (w.pts[1] - w.pts[0]).norm();
        let t = e.pts.first().map(|p| p.x).unwrap_or(0.0);
        let c = w.pts[0] + d * t;
        Some((c, d, d.perp(), w.w * 0.5))
    }
    pub fn length(&self, e: &Element) -> f64 {
        match e.kind.geo() {
            Geo::Line if e.pts.len() >= 2 => {
                if e.kind == Kind::Stair && e.shape.is_none() {
                    if e.pts.len() > 2 { self.stair_plan(e).length() } else { self.stair_calc(e).run }
                } else {
                    e.pts[0].dist(e.pts[1])
                }
            }
            Geo::Poly => poly_perimeter(&e.pts),
            _ => 0.0,
        }
    }
    pub fn area(&self, e: &Element) -> f64 {
        use Kind::*;
        match e.kind {
            Wall | CurtainWall => {
                let (z0, z1) = self.z_range(e);
                let gross = self.length(e) * (z1 - z0);
                let holes: f64 = self.elems.iter().filter(|x| x.host == Some(e.id) && matches!(x.kind, Door | Window)).map(|x| x.w * x.h).sum();
                (gross - holes).max(0.0)
            }
            Topo if e.p3.len() >= 3 => {
                let side = |t: &[[f64; 3]; 3]| {
                    let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
                    ((u[1] * v[2] - u[2] * v[1]).powi(2) + (u[2] * v[0] - u[0] * v[2]).powi(2) + (u[0] * v[1] - u[1] * v[0]).powi(2)).sqrt() * 0.5
                };
                self.ground_mesh(e).iter().map(side).sum()
            }
            Floor | Ceiling => (poly_area(&e.pts).abs() - self.cut_area(e)).max(0.0),
            Topo | Region | Mask | Shaft => poly_area(&e.pts).abs(),
            Mass | InPlace | RebarArea | AreaLoad | AnaPanel | Opening | GlassRoof | Part => poly_area(&e.pts).abs(),
            Roof => {
                let flat = poly_area(&e.pts).abs();
                let open = (1.0 - self.cut_area(e) / flat.max(1e-9)).max(0.0);
                open * crate::roof::sloped_area(e).unwrap_or(flat / e.slope.cos().max(0.2))
            }
            Room | Space | Area => self.room_size(e).map(|s| s.0).unwrap_or(0.0),
            _ if e.cat == PANELS => ((e.w - e.frame[0]) * (e.h - e.frame[1])).max(0.0),
            _ => 0.0,
        }
    }
    pub fn volume(&self, e: &Element) -> f64 {
        use Kind::*;
        let (z0, z1) = self.z_range(e);
        match e.kind {
            Wall | CurtainWall => self.area(e) * e.w,
            Floor | Ceiling | Topo | Roof => self.area(e) * e.h,
            Column | StructColumn => e.w * e.d * (z1 - z0),
            Foundation => e.w * e.d * e.h,
            Beam | Brace | WallFooting | Duct | Pipe | CableTray | Conduit => self.length(e) * e.w * e.h,
            Room | Space => self.area(e) * self.level_above(e.level).map(|l| l.elev - self.elev(e.level)).unwrap_or(mm(2400.0)),
            Mass | InPlace | Part => crate::render::shape_geometry(self, e).0.iter().map(|s| poly_area(&s.poly).abs() * (s.z1 - s.z0)).sum(),
            Trim => self.length(e) * e.w * e.h,
            Rebar => self.length(e) * std::f64::consts::FRAC_PI_4 * e.w * e.w * e.num("Number", 1.0),
            _ => 0.0,
        }
    }

    // ---------- rooms ----------
    /// Closed regions bounded by walls and room separation lines on a level, measured at the wall faces.
    pub fn level_faces(&self, level: Id) -> Vec<Vec<P2>> {
        let segs: Vec<(P2, P2, f64)> = self
            .elems
            .iter()
            .filter(|e| e.level == level && e.room_bounding && !e.demolished && matches!(e.kind, Kind::Wall | Kind::CurtainWall | Kind::RoomSep) && e.pts.len() >= 2 && e.pts[0].dist(e.pts[1]) > 1e-6)
            .map(|e| (e.pts[0], e.pts[1], if e.kind == Kind::RoomSep { 0.0 } else { e.w * 0.5 }))
            .collect();
        enclosed(&segs)
    }
    /// An area in words, rounded the way the project says (two decimals when it says nothing).
    pub fn area_text(&self, sqft: f64) -> String {
        if self.area_step > 0.0 {
            fmt_area_step(sqft, self.units, self.area_step)
        } else {
            fmt_area(sqft, self.units)
        }
    }

    /// A room's area and the length of its boundary (None: not enclosed). A room that came
    /// with its own outline has its islands taken off the area and added to the boundary.
    pub fn room_size(&self, room: &Element) -> Option<(f64, f64)> {
        let p = self.room_poly(room)?;
        let (mut area, mut around) = (poly_area(&p).abs(), poly_perimeter(&p));
        if room.outline.len() >= 3 && p == room.outline {
            for h in &room.holes {
                area -= poly_area(h).abs();
                around += poly_perimeter(h);
            }
        }
        Some((area.max(0.0), around))
    }

    pub fn room_poly(&self, room: &Element) -> Option<Vec<P2>> {
        let p = *room.pts.first()?;
        if room.outline.len() >= 3 && pt_in_poly(p, &room.outline) {
            return Some(room.outline.clone());
        }
        let faces = if room.kind == Kind::Room { self.level_faces(room.level) } else { enclosed(&self.bound_segs(room.kind, room.level)) };
        faces.into_iter().filter(|f| pt_in_poly(p, f)).min_by(|a, b| poly_area(a).abs().partial_cmp(&poly_area(b).abs()).unwrap())
    }

    // ---------- text shown by notes ----------
    pub fn tag_text(&self, tag: &Element) -> String {
        let Some(h) = tag.host.and_then(|h| self.get(h)) else { return "?".into() };
        if tag.text == MATERIAL_TAG {
            return self.materials_of(h).join("\n");
        }
        if tag.text.starts_with('<') {
            return crate::views::special_tag(self, tag, h);
        }
        match h.kind {
            Kind::Room | Kind::Space | Kind::Area => {
                let area = self.area(h);
                let a = if area > 0.0 { self.area_text(area) } else { "Not Enclosed".into() };
                format!("{}\n{}\n{}", h.text, h.mark, a)
            }
            Kind::Door | Kind::Window => h.mark.clone(),
            _ => {
                if h.mark.is_empty() {
                    h.ty.clone()
                } else {
                    h.mark.clone()
                }
            }
        }
    }
    pub fn dim_value(&self, e: &Element) -> f64 {
        if e.pts.len() < 3 {
            return 0.0;
        }
        let (a, b) = (e.pts[0], e.pts[1]);
        if e.kind == Kind::RadDim && e.ty.contains("Diameter") {
            return a.dist(b) * 2.0;
        }
        if e.flip {
            let (ax, _) = dim_axis(e);
            ((b - a).dot(ax)).abs()
        } else {
            a.dist(b)
        }
    }

    /// The colour an element is shown in: that of what a duct carries, else that of the
    /// outermost layer of its type (the first one that has a width and names a material whose
    /// colour came with a file), else that of its kind.
    pub fn color_of(&self, e: &Element) -> [u8; 3] {
        if let Some(c) = e.props.get("Colour").and_then(|c| crate::kit::color_text(c)) {
            return c;
        }
        if self.paints.is_empty() || e.linked || e.system_color().is_some() {
            return e.color();
        }
        let layers = self.layers.iter().find(|l| l.0 == e.kind && l.1 == e.ty);
        layers
            .and_then(|l| l.2.iter().filter(|x| x.1 > 1e-4).find_map(|x| self.paints.get(&x.0)))
            .copied()
            .unwrap_or_else(|| e.color())
    }

    // ---------- schedules ----------
    /// The materials an element is made of, each once: those of its type's layers, or the
    /// one its type names.
    pub fn materials_of(&self, e: &Element) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        if let Some(l) = self.layers.iter().find(|l| l.0 == e.kind && l.1 == e.ty) {
            for (name, _) in l.2.iter().filter(|x| !x.0.is_empty()) {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
        } else if let Some(t) = self.find_type(e.kind, &e.ty).filter(|t| !t.material.is_empty()) {
            out.push(t.material.clone());
        }
        out
    }

    /// A worked-out number written by what it measures.
    pub fn measured(&self, x: f64, measure: &str) -> String {
        match measure {
            "whole" => format!("{}", x.round() as i64),
            "length" => fmt_len(x, self.units),
            "area" => self.area_text(x),
            "volume" => fmt_vol(x, self.units),
            _ => format!("{}", (x * 100.0).round() / 100.0),
        }
    }

    /// A schedule that came with a file: its own columns, filled with the values BIMCraft
    /// keeps (the other columns stay blank), one row for each thing it lists.
    fn table_by_columns(&self, v: &View) -> SchedTable {
        let u = self.units;
        // every cell: its words, and its number when it is one that can be added up
        type Cell = (String, Option<f64>);
        // a row: its cells, and the things it stands for
        type Row = (Vec<Cell>, Vec<Id>);
        let one = |w: &str| if w == "count" { Some(1.0) } else { None };
        // a value kept under its number as it came with a file ("#-1001210")
        let kept = |w: &str, words: &[(i64, String)]| w.strip_prefix('#').and_then(|n| n.parse::<i64>().ok()).and_then(|n| words.iter().find(|p| p.0 == n)).map(|p| p.1.clone()).unwrap_or_default();
        let row = |id: Id, words: &dyn Fn(&str) -> String, number: &dyn Fn(&str) -> Option<f64>| -> Row { (v.sched_cols.iter().map(|c| (words(c.what.as_str()), number(c.what.as_str()))).collect(), vec![id]) };
        let mut rows: Vec<Row> = match v.sched_of.as_str() {
            "sheets" => self.views.iter().filter(|s| s.kind == ViewKind::Sheet && !s.unlisted).map(|s| row(s.id, &|w| match w {
                "number" => s.sheet_no.clone(),
                "name" => s.name.clone(),
                "count" => "1".into(),
                _ => kept(w, &s.words),
            }, &one)).collect(),
            "levels" => self.levels.iter().map(|l| row(l.id, &|w| match w {
                "name" => l.name.clone(),
                "elevation" => fmt_len(l.elev, u),
                "count" => "1".into(),
                _ => kept(w, &l.words),
            }, &|w| if w == "elevation" { Some(l.elev) } else { one(w) })).collect(),
            of @ ("areas" | "spaces") => self.areas.iter().enumerate().filter(|(_, a)| if of == "areas" { !a.scheme.is_empty() && (v.sched_scheme.is_empty() || a.scheme == v.sched_scheme) } else { a.scheme.is_empty() && (v.phase == 0 || a.phase == 0 || a.phase == v.phase) }).map(|(i, a)| row(i as Id, &|w| match w {
                "number" => a.number.clone(),
                "name" => a.name.clone(),
                "level" => self.level_name(a.level),
                "area" => if a.area > 0.0 { self.area_text(a.area) } else { "Not Enclosed".into() },
                "perimeter" => if a.area > 0.0 { fmt_len(a.around, u) } else { String::new() },
                "count" => "1".into(),
                _ => kept(w, &a.words),
            }, &|w| match w {
                "area" if a.area > 0.0 => Some(a.area),
                "perimeter" if a.area > 0.0 => Some(a.around),
                _ => one(w),
            })).collect(),
            "groups" => self.groups.iter().enumerate().map(|(i, g)| row(i as Id, &|w| match w {
                "type" => g.ty.clone(),
                "family" => "Model Group".into(),
                "family and type" => format!("Model Group: {}", g.ty),
                "level" => self.level_name(g.level),
                "count" => "1".into(),
                _ => kept(w, &g.words),
            }, &one)).collect(),
            "grids" => self.grids.iter().map(|g| row(g.id, &|w| match w {
                "name" => g.name.clone(),
                "length" => fmt_len(g.a.dist(g.b), u),
                "count" => "1".into(),
                _ => kept(w, &g.words),
            }, &|w| if w == "length" { Some(g.a.dist(g.b)) } else { one(w) })).collect(),
            "views" => self.views.iter().filter(|x| !matches!(x.kind, ViewKind::Sheet | ViewKind::Schedule | ViewKind::Legend)).map(|x| row(x.id, &|w| match w {
                "name" => x.name.clone(),
                // (the sheet a view sits on, its scale as "1 : n" has it, its phase and detail)
                "sheet number" => self.views.iter().find(|s| s.kind == ViewKind::Sheet && s.placed.iter().any(|p| p.view == x.id)).map(|s| s.sheet_no.clone()).unwrap_or_default(),
                "sheet name" => self.views.iter().find(|s| s.kind == ViewKind::Sheet && s.placed.iter().any(|p| p.view == x.id)).map(|s| s.name.clone()).unwrap_or_default(),
                "scale" if x.no_scale => String::new(),
                "scale" => if (x.scale - x.scale.round()).abs() < 1e-6 { format!("{}", x.scale.round() as i64) } else { format!("{:.2}", x.scale) },
                "phase" => if x.phase == 0 { String::new() } else { self.phases.get(x.phase as usize - 1).cloned().unwrap_or_default() },
                "detail" => ["Coarse", "Medium", "Fine"].get(x.detail as usize).unwrap_or(&"").to_string(),
                "level" => if matches!(x.kind, ViewKind::Plan | ViewKind::Ceiling) { self.level_name(x.level) } else { String::new() },
                "count" => "1".into(),
                _ => kept(w, &x.words),
            }, &one)).collect(),
            _ => {
                let listed: Vec<&Element> = match v.sched_kind {
                    // (the original lists curtain walls among the walls)
                    // (a stair from a file is listed as one, below)
                    Some(Kind::Stair) if v.file_id == 0 => self.elems.iter().filter(|e| e.kind == Kind::Stair && e.steps.is_none() && e.shape.is_none() && v.in_phase(e)).collect(),
                    Some(k) => self.elems.iter().filter(|e| (e.kind == k || (k == Kind::Wall && e.kind == Kind::CurtainWall)) && v.in_phase(e)).collect(),
                    None if v.sched_cat == -1 => self.elems.iter().filter(|e| e.cat != 0 && v.in_phase(e)).collect(),
                    None if v.sched_cat != 0 => {
                        // (one placed in BIMCraft belongs with those of the same type)
                        let types: std::collections::HashSet<(Kind, &str)> = self.elems.iter().filter(|e| e.cat == v.sched_cat).map(|e| (e.kind, e.ty.as_str())).collect();
                        self.elems.iter().filter(|e| (e.cat == v.sched_cat || (e.cat == 0 && !e.linked && types.contains(&(e.kind, e.ty.as_str())))) && v.in_phase(e)).collect()
                    }
                    None => vec![],
                };
                let listed: Vec<(&Element, String)> = if v.sched_by_material {
                    listed.into_iter().flat_map(|e| self.materials_of(e).into_iter().map(move |m| (e, m))).collect()
                } else {
                    listed.into_iter().map(|e| (e, String::new())).collect()
                };
                let mut rows: Vec<Row> = listed.iter().map(|(e, material)| row(e.id, &|w| match w {
                    "count" => "1".into(),
                    "material" => material.clone(),
                    "category" => category_name(e.cat).to_string(),
                    "top elevation" => fmt_len(self.z_range(e).1, u),
                    // (a door or window keeps its family apart; other placed families are
                    // named "family : type")
                    "type" => match e.ty.split_once(" : ") {
                        Some((_, t)) if e.family.is_empty() && matches!(e.kind.geo(), Geo::Point) => t.to_string(),
                        _ => e.ty.clone(),
                    },
                    // (the original's two families of walls)
                    "family" if e.kind == Kind::Wall => "Basic Wall".to_string(),
                    "family" if e.kind == Kind::CurtainWall => "Curtain Wall".to_string(),
                    "family" if e.kind == Kind::Floor => "Floor".to_string(),
                    "family" if e.kind == Kind::Roof => "Basic Roof".to_string(),
                    "family" if e.kind == Kind::Ceiling => "Compound Ceiling".to_string(),
                    "family" => match e.ty.split_once(" : ") {
                        Some((f, _)) if e.family.is_empty() && matches!(e.kind.geo(), Geo::Point) => f.to_string(),
                        _ => e.family.clone(),
                    },
                    // (written the original's way: "family: type")
                    "family and type" => match e.kind {
                        Kind::Wall => format!("Basic Wall: {}", e.ty),
                        Kind::CurtainWall => format!("Curtain Wall: {}", e.ty),
                        Kind::Floor => format!("Floor: {}", e.ty),
                        Kind::Roof => format!("Basic Roof: {}", e.ty),
                        Kind::Ceiling => format!("Compound Ceiling: {}", e.ty),
                        _ if !e.family.is_empty() => format!("{}: {}", e.family, e.ty),
                        _ => e.ty.replacen(" : ", ": ", 1),
                    },
                    "comments" if !e.family.is_empty() && e.comments == e.family => String::new(),
                    "level" => match e.host.and_then(|h| self.get(h)) {
                        Some(h) => self.level_name(h.level),
                        None => self.level_name(e.level),
                    },
                    "mark" => e.mark.clone(),
                    "comments" => e.comments.clone(),
                    "width" => fmt_len(e.w - e.frame[0], u),
                    "height" => match e.kind {
                        Kind::Door | Kind::Window => fmt_len(e.h - e.frame[1], u),
                        _ if e.cat == PANELS => fmt_len(e.h - e.frame[1], u),
                        _ => {
                            let (z0, z1) = self.z_range(e);
                            fmt_len(z1 - z0, u)
                        }
                    },
                    "head height" => fmt_len(self.head_height(e), u),
                    "length" => fmt_len(self.length(e), u),
                    "number" if e.kind == Kind::Room => e.mark.clone(),
                    "name" if e.kind == Kind::Room => e.text.clone(),
                    "area" if e.kind == Kind::Room => self.room_size(e).map(|s| self.area_text(s.0)).unwrap_or("Not Enclosed".into()),
                    "perimeter" if e.kind == Kind::Room => self.room_size(e).map(|s| fmt_len(s.1, u)).unwrap_or_default(),
                    "area" => self.area_text(self.area(e)),
                    "perimeter" if e.kind.geo() == Geo::Poly => fmt_len(poly_perimeter(&e.pts), u),
                    _ => self.own_value(e, w).map(|x| x.0).unwrap_or_else(|| kept(w, &e.params)),
                }, &|w| match w {
                    "top elevation" => Some(self.z_range(e).1),
                    "width" => Some(e.w - e.frame[0]),
                    "height" => match e.kind {
                        Kind::Door | Kind::Window => Some(e.h - e.frame[1]),
                        _ if e.cat == PANELS => Some(e.h - e.frame[1]),
                        _ => {
                            let (z0, z1) = self.z_range(e);
                            Some(z1 - z0)
                        }
                    },
                    "head height" => Some(self.head_height(e)),
                    "length" => Some(self.length(e)),
                    "area" if e.kind == Kind::Room => self.room_size(e).map(|s| s.0),
                    "perimeter" if e.kind == Kind::Room => self.room_size(e).map(|s| s.1),
                    "area" => Some(self.area(e)),
                    "perimeter" if e.kind.geo() == Geo::Poly => Some(poly_perimeter(&e.pts)),
                    _ => one(w).or_else(|| self.own_value(e, w).and_then(|x| x.1)),
                })).collect();
                if v.sched_kind == Some(Kind::Stair) && v.file_id == 0 {
                    for (s, width, parts) in self.file_stairs() {
                        let (words, _) = row(0, &|w| match w {
                            "count" => "1".into(),
                            "type" => s.ty.clone(),
                            "level" => s.base.clone(),
                            "risers" => format!("{}", s.risers),
                            "riser height" => fmt_len(s.riser, u),
                            "tread depth" => fmt_len(s.tread, u),
                            "width" => fmt_len(width, u),
                            _ => String::new(),
                        }, &|w| match w {
                            "risers" => Some(s.risers as f64),
                            "riser height" => Some(s.riser),
                            "tread depth" => Some(s.tread),
                            "width" => Some(width),
                            _ => one(w),
                        });
                        rows.push((words, parts));
                    }
                }
                rows
            }
        };
        let cols = &v.sched_cols;
        // worked-out columns, from the values of the others
        // (a number in the file's own words is read back from them)
        for at in 0..cols.len() {
            let Some(formula) = &cols[at].formula else { continue };
            for (r, _) in &mut rows {
                let x = formula.value(&|c| r.get(c).and_then(|cell| cell.1.or_else(|| cell_number(&cell.0))));
                r[at] = (x.map(|x| self.measured(x, &cols[at].measure)).unwrap_or_default(), x);
            }
        }
        let shown: Vec<usize> = (0..cols.len()).filter(|i| !cols[*i].hidden).collect();
        let head: Vec<String> = shown.iter().map(|i| cols[*i].head.clone()).collect();
        // the schedule's filters, on the columns BIMCraft has values for
        rows.retain(|(r, _)| v.sched_filters.iter().all(|f| r.get(f.col).map(|c| self.filter_passes(f, &cols[f.col], c)).unwrap_or(true)));
        // sorted the way the schedule names (numbers as numbers, also inside words), or by
        // all columns from the left when it names none and lists every element
        let by: Vec<(usize, bool)> = if v.sched_sort.is_empty() && !v.sched_fold {
            (0..cols.len()).map(|c| (c, false)).collect()
        } else {
            v.sched_sort.iter().enumerate().map(|(i, c)| (*c, v.sched_group.get(i).map(|g| g & 1 != 0).unwrap_or(false))).collect()
        };
        // (levels go by their height, as in the original, not by their name)
        let height = |name: &str| self.levels.iter().find(|l| l.name == name).map(|l| l.elev);
        let order = |c: usize, a: &Cell, b: &Cell| {
            let (x, y) = if cols[c].what == "level" { (height(&a.0), height(&b.0)) } else { (a.1, b.1) };
            match (x, y) {
                (Some(x), Some(y)) if (x - y).abs() > 1e-9 => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
                _ => natural_cmp(&a.0, &b.0),
            }
        };
        rows.sort_by(|(a, _), (b, _)| {
            for (c, downwards) in &by {
                let (Some(x), Some(y)) = (a.get(*c), b.get(*c)) else { continue };
                let o = order(*c, x, y);
                if o != std::cmp::Ordering::Equal {
                    return if *downwards { o.reverse() } else { o };
                }
            }
            std::cmp::Ordering::Equal
        });
        let number_words = |c: usize, x: f64| self.measured(x, cols[c].measures());
        // the same in all the sorted columns?
        // (compared by the words the sorted columns had before any adding up)
        type Line = (Vec<Cell>, f64, Vec<String>, Vec<Id>);
        let key = |r: &Vec<Cell>| -> Vec<String> { v.sched_sort.iter().map(|c| r.get(*c).map(|x| x.0.clone()).unwrap_or_default()).collect() };
        let same = |a: &Vec<String>, b: &Vec<String>, upto: usize| a.iter().zip(b).take(upto).all(|(x, y)| x == y);
        // a schedule that does not list every element: elements that agree in all the sorted
        // columns share a row; counts and columns that are totalled add up, other cells show
        // their common words or that they vary
        let mut lines: Vec<Line> = vec![];
        for (r, ids) in rows {
            let k = key(&r);
            match lines.last_mut() {
                Some((kept, n, of, all)) if v.sched_fold && same(of, &k, v.sched_sort.len()) => {
                    *n += 1.0;
                    all.extend(ids);
                    for (c, cell) in r.into_iter().enumerate() {
                        let adds = cols[c].what == "count" || cols[c].total;
                        match (kept[c].1, cell.1) {
                            (Some(a), Some(b)) if adds => kept[c] = (number_words(c, a + b), Some(a + b)),
                            _ if kept[c].0 != cell.0 => kept[c] = ("<varies>".to_string(), None),
                            _ => {}
                        }
                    }
                }
                _ => lines.push((r, 1.0, k, ids)),
            }
        }
        // a row of totals over some lines: words in the first cell, sums under the totalled columns
        let totals = |words: String, of: &[Line]| -> SchedRow {
            let mut out: Vec<String> = shown
                .iter()
                .map(|c| {
                    let sum: Vec<f64> = of.iter().filter_map(|l| l.0[*c].1).collect();
                    if cols[*c].total && !sum.is_empty() {
                        number_words(*c, sum.iter().sum())
                    } else {
                        String::new()
                    }
                })
                .collect();
            if !words.is_empty() && !out.is_empty() {
                out[0] = words;
            }
            SchedRow { cells: out, ids: vec![], part: RowPart::Total }
        };
        let group = |level: usize| v.sched_group.get(level).copied().unwrap_or(0);
        let mut out: Vec<SchedRow> = vec![];
        // where the group at each level of sorting began
        let mut began: Vec<usize> = vec![0; v.sched_sort.len()];
        let close = |level: usize, from: usize, to: usize, out: &mut Vec<SchedRow>| {
            let g = group(level);
            if g & 4 == 0 {
                return;
            }
            let of = &lines[from..to];
            let (name, count) = (of[0].2[level].clone(), of.iter().map(|l| l.1).sum::<f64>());
            let words = match (g & 32 != 0, g & 64 != 0) {
                (true, true) => format!("{}: {}", name, count as i64),
                (true, false) => name,
                (false, true) => format!("{}", count as i64),
                _ => String::new(),
            };
            out.push(totals(words, of));
        };
        for i in 0..lines.len() {
            // the first level of sorting at which this line starts a new group
            let changed = if i == 0 { Some(0) } else { (0..v.sched_sort.len()).find(|l| !same(&lines[i - 1].2, &lines[i].2, l + 1)) };
            if let Some(ch) = changed.filter(|_| !v.sched_sort.is_empty()) {
                if i > 0 {
                    for level in (ch..v.sched_sort.len()).rev() {
                        close(level, began[level], i, &mut out);
                    }
                    // an empty row between two groups that stand side by side
                    if group(ch) & 16 != 0 {
                        out.push(SchedRow { cells: vec![String::new(); shown.len()], ids: vec![], part: RowPart::Blank });
                    }
                }
                for level in ch..v.sched_sort.len() {
                    began[level] = i;
                    if group(level) & 2 != 0 {
                        let mut heading = vec![String::new(); shown.len()];
                        if let Some(first) = heading.first_mut() {
                            *first = lines[i].2[level].clone();
                        }
                        out.push(SchedRow { cells: heading, ids: vec![], part: RowPart::Heading });
                    }
                }
            }
            out.push(SchedRow { cells: shown.iter().map(|c| lines[i].0[*c].0.clone()).collect(), ids: lines[i].3.clone(), part: RowPart::Row });
        }
        if !lines.is_empty() {
            for level in (0..v.sched_sort.len()).rev() {
                close(level, began[level], lines.len(), &mut out);
            }
        }
        if let Some((title, counts)) = &v.sched_total {
            let count = lines.iter().map(|l| l.1).sum::<f64>() as i64;
            let words = match (title.is_empty(), *counts) {
                (false, true) => format!("{}: {}", title, count),
                (false, false) => title.clone(),
                (true, true) => format!("{}", count),
                _ => String::new(),
            };
            out.push(totals(words, &lines));
        }
        SchedTable { head, cols: shown, rows: out }
    }

    /// The table a schedule shows: its headings and its rows.
    pub fn schedule(&self, v: &View) -> (Vec<String>, Vec<Vec<String>>) {
        let t = self.sched_table(v);
        (t.head, t.rows.into_iter().map(|r| r.cells).collect())
    }
    /// The same table with what each row stands for, so that it can be changed there.
    pub fn sched_table(&self, v: &View) -> SchedTable {
        let u = self.units;
        if !v.takeoff {
            if !v.sched_cols.is_empty() {
                return self.table_by_columns(v);
            }
            let mut v = v.clone();
            self.give_columns(&mut v);
            return if v.sched_cols.is_empty() { SchedTable::default() } else { self.table_by_columns(&v) };
        }
        let mut map: BTreeMap<(String, String), (f64, f64, usize)> = BTreeMap::new();
        for e in &self.elems {
            if e.kind.is_anno() || self.volume(e) <= 0.0 || e.kind == Kind::Room {
                continue;
            }
            let mat = self.find_type(e.kind, &e.ty).map(|t| t.material.clone()).unwrap_or_default();
            let ent = map.entry((mat, e.kind.label().to_string())).or_insert((0.0, 0.0, 0));
            ent.0 += self.volume(e);
            ent.1 += self.area(e);
            ent.2 += 1;
        }
        let rows = map.into_iter().map(|((m, c), (vol, ar, n))| SchedRow { cells: vec![m, c, format!("{}", n), self.area_text(ar), fmt_vol(vol, u)], ids: vec![], part: RowPart::Row }).collect();
        SchedTable { head: ["Material", "Category", "Count", "Area", "Volume"].iter().map(|s| s.to_string()).collect(), cols: vec![], rows }
    }

    /// The stairs that came with a file, one line each: what the file says, the width of the
    /// narrowest run and the elements that make up the stair.
    pub fn file_stairs(&self) -> Vec<(StairFacts, f64, Vec<Id>)> {
        let mut all: BTreeMap<i64, (StairFacts, f64, Vec<Id>)> = BTreeMap::new();
        for e in self.elems.iter().filter(|e| e.kind == Kind::Stair && !e.linked) {
            let Some(s) = &e.steps else { continue };
            let one = all.entry(s.stair).or_insert_with(|| ((**s).clone(), 0.0, vec![]));
            if s.run_width > 1e-6 && (one.1 <= 1e-6 || s.run_width < one.1) {
                one.1 = s.run_width;
            }
            one.2.push(e.id);
        }
        all.into_values().collect()
    }

    // ---------- checks ----------
    pub fn warnings(&self) -> Vec<(String, Vec<Id>)> {
        let mut out = vec![];
        // stairs from a file are held to the rules of their own types
        for (s, width, ids) in self.file_stairs() {
            let hair = 1e-4;
            let mut say = |t: &str| out.push((t.to_string(), ids.clone()));
            if s.max_riser > 0.0 && s.riser > s.max_riser + hair {
                say("Stair riser is higher than the maximum riser height of its type.");
            }
            if s.min_tread > 0.0 && s.tread > 0.0 && s.tread < s.min_tread - hair {
                say("Stair tread is shallower than the minimum tread depth of its type.");
            }
            if s.min_width > 0.0 && width > 0.0 && width < s.min_width - hair {
                say("Stair run is narrower than the minimum run width of its type.");
            }
        }
        for e in &self.elems {
            match e.kind {
                Kind::Room if self.room_poly(e).is_none() => out.push((format!("Room {} \"{}\" is not in a properly enclosed region.", e.mark, e.text), vec![e.id])),
                Kind::Door | Kind::Window => {
                    if let Some(w) = e.host.and_then(|h| self.get(h)) {
                        let len = self.length(w);
                        let t = e.pts.first().map(|p| p.x).unwrap_or(0.0);
                        if t - e.w * 0.5 < -1e-6 || t + e.w * 0.5 > len + 1e-6 {
                            out.push((format!("{} {} extends past the end of its wall.", if e.kind == Kind::Door { "Door" } else { "Window" }, e.mark), vec![e.id]));
                        }
                    }
                }
                Kind::Ramp if e.pts.len() >= 2 => {
                    let (z0, z1) = self.z_range(e);
                    let len = e.pts[0].dist(e.pts[1]);
                    if len > 1e-6 && (z1 - z0) / len > RAMP_MAX_SLOPE + 1e-9 {
                        out.push((format!("Ramp is steeper than 1 : 12 (it rises {} over {}).", fmt_len(z1 - z0, self.units), fmt_len(len, self.units)), vec![e.id]));
                    }
                    if len > ramp_max_len(self.units) + 1e-9 {
                        out.push((format!("Ramp run is longer than the maximum incline length of {}.", fmt_len(ramp_max_len(self.units), self.units)), vec![e.id]));
                    }
                }
                Kind::Stair if e.pts.len() >= 2 && e.shape.is_none() => {
                    let c = self.stair_calc(e);
                    if c.riser > e.h + 1e-6 && e.h > 0.0 {
                        out.push(("Stair riser is higher than the maximum riser height of its type.".into(), vec![e.id]));
                    }
                }
                _ => {}
            }
        }
        let walls: Vec<&Element> = self.elems.iter().filter(|e| e.kind == Kind::Wall && e.pts.len() >= 2).collect();
        for i in 0..walls.len() {
            for j in i + 1..walls.len() {
                let (a, b) = (walls[i], walls[j]);
                if a.level == b.level && ((a.pts[0].dist(b.pts[0]) < 1e-3 && a.pts[1].dist(b.pts[1]) < 1e-3) || (a.pts[0].dist(b.pts[1]) < 1e-3 && a.pts[1].dist(b.pts[0]) < 1e-3)) {
                    out.push(("There are identical walls in the same place.".into(), vec![a.id, b.id]));
                }
            }
        }
        for k in [Kind::Door, Kind::Window, Kind::Room] {
            let mut seen: HashMap<&str, Id> = HashMap::new();
            for e in self.elems.iter().filter(|e| e.kind == k && !e.mark.is_empty()) {
                if let Some(o) = seen.insert(e.mark.as_str(), e.id) {
                    out.push((format!("Two {} have the same number \"{}\".", k.label().to_lowercase(), e.mark), vec![o, e.id]));
                }
            }
        }
        out
    }

    /// A small house so every drawing has something in it.
    pub fn sample() -> Doc {
        let mut d = Doc::new(UnitSys::Metric);
        d.info.name = "Sample House".into();
        let l1 = d.levels[0].id;
        let l2 = d.levels[1].id;
        d.levels[1].elev = mm(3000.0);
        let m = |x: f64, y: f64| p2(mm(x), mm(y));
        let wall = |d: &mut Doc, a: P2, b: P2, ty: &str| -> Id {
            let mut e = d.make(Kind::Wall, l1, Some(ty));
            e.pts = vec![a, b];
            let id = e.id;
            d.elems.push(e);
            id
        };
        let ext = "Exterior Wall 300 mm";
        let s = wall(&mut d, m(0.0, 0.0), m(12000.0, 0.0), ext);
        let ea = wall(&mut d, m(12000.0, 0.0), m(12000.0, 8000.0), ext);
        let n = wall(&mut d, m(12000.0, 8000.0), m(0.0, 8000.0), ext);
        let w = wall(&mut d, m(0.0, 8000.0), m(0.0, 0.0), ext);
        let p1 = wall(&mut d, m(7000.0, 0.0), m(7000.0, 8000.0), "Interior Partition 100 mm");
        let p2w = wall(&mut d, m(7000.0, 4500.0), m(12000.0, 4500.0), "Interior Partition 100 mm");
        let hosted = |d: &mut Doc, kind: Kind, host: Id, t: f64, ty: &str, flip2: bool| {
            let mut e = d.make(kind, l1, Some(ty));
            e.host = Some(host);
            e.pts = vec![p2(mm(t), 0.0)];
            e.flip2 = flip2;
            d.elems.push(e);
        };
        hosted(&mut d, Kind::Door, s, 3000.0, "Single Door 900 x 2100", true);
        hosted(&mut d, Kind::Door, p1, 2200.0, "Single Door 800 x 2100", false);
        hosted(&mut d, Kind::Door, p1, 6300.0, "Single Door 800 x 2100", true);
        hosted(&mut d, Kind::Window, s, 9500.0, "Wide Window 1800 x 1500", false);
        hosted(&mut d, Kind::Window, s, 5500.0, "Fixed Window 1200 x 1500", false);
        hosted(&mut d, Kind::Window, n, 2500.0, "Fixed Window 1200 x 1500", false);
        hosted(&mut d, Kind::Window, n, 8500.0, "Wide Window 1800 x 1500", false);
        hosted(&mut d, Kind::Window, ea, 2200.0, "Fixed Window 1200 x 1500", false);
        hosted(&mut d, Kind::Window, ea, 6300.0, "Fixed Window 1200 x 1500", false);
        hosted(&mut d, Kind::Window, w, 4000.0, "Wide Window 1800 x 1500", false);
        let _ = p2w;
        let mut fl = d.make(Kind::Floor, l1, None);
        fl.pts = vec![m(0.0, 0.0), m(12000.0, 0.0), m(12000.0, 8000.0), m(0.0, 8000.0)];
        d.elems.push(fl);
        let mut topo = d.make(Kind::Topo, l1, None);
        topo.pts = vec![m(-6000.0, -5000.0), m(18000.0, -5000.0), m(18000.0, 13000.0), m(-6000.0, 13000.0)];
        topo.off = mm(-150.0);
        d.elems.push(topo);
        let mut roof = d.make(Kind::Roof, l2, None);
        roof.pts = vec![m(-600.0, -600.0), m(12600.0, -600.0), m(12600.0, 8600.0), m(-600.0, 8600.0)];
        d.elems.push(roof);
        let mut st = d.make(Kind::Stair, l1, None);
        st.pts = vec![m(1200.0, 7000.0), m(5680.0, 7000.0)];
        d.elems.push(st);
        let l1v = d.views.iter().find(|v| v.kind == ViewKind::Plan && v.level == l1).unwrap().id;
        for (name, x, y) in [("Living Room", 4300.0, 2600.0), ("Kitchen", 8800.0, 2900.0), ("Bedroom", 8700.0, 5900.0)] {
            let mut r = d.make(Kind::Room, l1, None);
            r.pts = vec![m(x, y)];
            r.text = name.into();
            let rid = r.id;
            d.elems.push(r);
            let mut t = d.make(Kind::Tag, l1, None);
            t.view = Some(l1v);
            t.host = Some(rid);
            t.pts = vec![m(x, y)];
            d.elems.push(t);
        }
        for (ty, x, y, rot) in [("Sofa 2000 x 900", 3000.0, 800.0, 0.0f64), ("Table 1800 x 900", 3500.0, 4200.0, 0.0), ("Bed 1500 x 2000", 10800.0, 6500.0, 0.0), ("Desk 1500 x 750", 8000.0, 7400.0, 0.0), ("Table 1800 x 900", 10900.0, 2200.0, 90.0)] {
            let mut f = d.make(Kind::Furniture, l1, Some(ty));
            f.pts = vec![m(x, y)];
            f.rot = rot.to_radians();
            d.elems.push(f);
        }
        for (name, a, b) in [("1", m(0.0, -3000.0), m(0.0, 10500.0)), ("2", m(7000.0, -3000.0), m(7000.0, 10500.0)), ("3", m(12000.0, -3000.0), m(12000.0, 10500.0)), ("A", m(-2500.0, 0.0), m(14500.0, 0.0)), ("B", m(-2500.0, 8000.0), m(14500.0, 8000.0))] {
            let id = d.new_id();
            d.grids.push(Grid { id, name: name.into(), file_id: 0, a, b, mid: None, words: vec![] });
        }
        for (a, b) in [(m(0.0, 0.0), m(7000.0, 0.0)), (m(7000.0, 0.0), m(12000.0, 0.0))] {
            let mut e = d.make(Kind::Dim, l1, None);
            e.view = Some(l1v);
            e.pts = vec![a, b, a.lerp(b, 0.5) + m(0.0, -1600.0)];
            d.elems.push(e);
        }
        let mut e = d.make(Kind::Dim, l1, None);
        e.view = Some(l1v);
        e.pts = vec![m(12000.0, 0.0), m(12000.0, 8000.0), m(13600.0, 4000.0)];
        d.elems.push(e);
        // schedules and a sheet
        for (name, k) in [("Door Schedule", Kind::Door), ("Room Schedule", Kind::Room), ("Wall Schedule", Kind::Wall)] {
            let id = d.new_id();
            d.views.push(View { id, kind: ViewKind::Schedule, name: name.into(), sched_kind: Some(k), ..Default::default() });
        }
        let sheet = d.new_id();
        let v3 = d.views.iter().find(|v| v.kind == ViewKind::ThreeD).unwrap().id;
        let (pa, pb) = (d.new_id(), d.new_id());
        d.views.push(View { id: sheet, kind: ViewKind::Sheet, name: "Ground Floor Plan".into(), sheet_no: "A101".into(), scale: 1.0, placed: vec![Placed { id: pa, view: l1v, pos: m(210.0, 320.0), anchor: None, label: None }, Placed { id: pb, view: v3, pos: m(540.0, 330.0), anchor: None, label: None }], ..Default::default() });
        d
    }
}

/// For a horizontal/vertical dimension: the measured axis and the side it sits on.
pub fn dim_axis(e: &Element) -> (P2, P2) {
    let (a, b, p) = (e.pts[0], e.pts[1], e.pts[2]);
    let mid = a.lerp(b, 0.5);
    let dx = (b.x - a.x).abs();
    let dy = (b.y - a.y).abs();
    // sit horizontally when the placement point is mostly above/below the measured points
    let horizontal = if dx < 1e-9 { false } else if dy < 1e-9 { true } else { (p.y - mid.y).abs() * dx >= (p.x - mid.x).abs() * dy };
    if horizontal {
        (p2(1.0, 0.0), p2(0.0, 1.0))
    } else {
        (p2(0.0, 1.0), p2(1.0, 0.0))
    }
}
