<img src="assets/bimcraft.png" alt="BIMCraft icon" width="96">

# BIMCraft

BIMCraft is a desktop app for designing buildings. You draw walls, doors, floors and roofs
once, and the plans, elevations, sections, 3D views, schedules and sheets all come from that
one model. It is written in Rust and runs on Windows; build scripts for macOS and Ubuntu are
included.

It can also open Autodesk Revit projects, templates and families (`.rvt`, `.rte`, `.rfa`)
without Revit, with the limits listed below.

![A floor plan in BIMCraft](shots/main.png)

![The same house in 3D](shots/3d.png)

## What it does

- **Architecture:** walls, curtain walls, doors, windows, columns, floors, ceilings, roofs,
  stairs, ramps, railings, shafts, rooms, levels and grids.
- **Structure and systems:** beams, braces and foundations; ducts, pipes, cable trays,
  conduits, fixtures and equipment.
- **Drawings:** floor and ceiling plans, elevations, sections, 3D, drafting views and legends,
  with dimensions, tags, notes and filled regions. Sheets come with a title block.
- **Lists:** schedules, material takeoffs and sheet lists.
- **Editing:** move, copy, rotate, mirror, align, offset, trim, split, array, pin, and phases
  (new and demolished work).
- **Checks:** a list of warnings, and elements that run into each other.
- **Export:** DXF and SVG drawings, PNG pictures, OBJ 3D models and CSV tables.
- **Import:** lines from DXF drawings.

Projects can be in millimetres or in feet and inches, and are saved as `.bimcraft` files.

## Opening Revit files

These come in: levels, grids, walls, floors, ceilings, roofs, rooms, doors, windows, placed
families, stairs and railings (as shapes), ducts and pipes, phases, views, sheets and most
schedules.

**BIMCraft cannot save Revit files.** A project opened from one is saved as a `.bimcraft` file.

Known gaps:

- Curved grids and flexible ducts are left out.
- Curtain panels are all drawn as glass.
- Stairs and railings have no step counts or rules.
- Some measured areas differ from Revit's by up to 7% in the sample project used for testing.
- Very large projects need a lot of memory: about 2 GB for a 183 MB file.

## What is not built yet

Many of Revit's commands are missing, among them family editing, rendering, reinforcement,
energy analysis, worksharing, IFC and DWG. Each tab's **More** menu lists the ones that belong
there and are not built.

## Build it

You need [Rust](https://rustup.rs).

| System | Command | Result |
| --- | --- | --- |
| Windows | `cargo build --release` | `target/release/bimcraft.exe` |
| macOS | `sh build-macos.sh` | `dist/BIMCraft.app` |
| Ubuntu | `sh build-ubuntu.sh` | `target/release/bimcraft` |

So far it has only been tested on Windows.

Run the tests with `cargo test`. The checks that open Revit files use the sample projects that
come with Revit 2027, and are skipped when those are not on the computer.

## Command line options

| Option | What it does |
| --- | --- |
| `--open <file>` | opens a project at the start |
| `--view <name>` | shows that view first |
| `--tab <name>` | shows that ribbon tab first |
| `--zoom <times>` | starts closer in |
| `--screenshot <file.png>` | saves a picture of the window and exits |

## More

[MECHANICS.md](MECHANICS.md) lists the rules and numbers BIMCraft uses, where each one comes
from, and which are estimates.

BIMCraft is an independent project and is not affiliated with or endorsed by Autodesk. Autodesk
and Revit are trademarks of Autodesk, Inc.
