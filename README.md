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
- **Views:** callouts, extra elevations, structural plans, view templates, and colours or line
  weights of their own for single elements or whole categories.
- **Editing:** move, copy, rotate, mirror, scale, align, offset, trim, split (also with a
  joint), array, pin, groups, selection sets, paste to several levels or views, find and
  replace in notes, and phases (new and demolished work).
- **Details:** sweeps, gutters, openings, parts, reinforcement, steel connections, fittings,
  spaces, areas, loads and analytical members.
- **Checks:** a list of warnings, elements that run into each other, duct, pipe and circuit
  checks, sizes and pressure loss, heating and cooling loads, a year's energy, carbon, beams,
  escape routes, daylight and wind. These are simple estimates, not a substitute for an
  engineer's calculation.
- **Pictures:** rendered pictures, walkthroughs, solar studies and films.
- **Working together:** several people share one project through a folder they can all reach,
  with history, requests and restoring of earlier states. Levels, grids and walls can be
  copied from another project and watched for changes.
- **Scripts:** a small language, boxes joined by wires, and studies that try many inputs.
- **Link and import:** other BIMCraft or Revit projects, IFC, DXF, PDF line work, OBJ, STL,
  point clouds, ground points, gbXML and pictures.
- **Export:** PDF, IFC, gbXML, DXF, SVG, PNG, OBJ, STL, CSV tables, and a 3D web page anyone
  can open in a browser.

Projects can be in millimetres or in feet and inches, and are saved as `.bimcraft` files.

## Opening Revit files

These come in: levels, grids, walls, floors, ceilings, roofs, rooms, doors, windows, placed
families, stairs and railings (as shapes), ducts and pipes (also flexible ones), the colours
of materials, phases, views, sheets and most schedules.

**BIMCraft cannot save Revit files.** A project opened from one is saved as a `.bimcraft` file.

Known gaps:

- Curved grids are left out.
- Materials show as plain colours, without patterns or pictures.
- Views through a camera are drawn without perspective.
- Stairs and railings have no step counts or rules.
- Some measured areas differ from Revit's by up to 7% in the sample project used for testing.
- Very large projects need a lot of memory: about 2 GB for a 183 MB file.

## What is not built yet

- Saving Revit files, and reading or writing DWG, DGN, SAT and SKP files. Their formats are
  not published; save those drawings as DXF, OBJ, STL or IFC first.
- Everything that needs Autodesk's online services: cloud projects and rendering, the online
  component library, the parameters service and the assistant.
- A full family editor. Components can be made in place, or loaded from a family's list of
  types or a 3D shape.

Each tab lists what it lacks under **Not built**.

## Build it

You need [Rust](https://rustup.rs).

| System | Command | Result |
| --- | --- | --- |
| Windows | `cargo build --release` | `target/release/bimcraft.exe` |
| macOS | `sh build-macos.sh` | `dist/BIMCraft.app` |
| Ubuntu | `sh build-ubuntu.sh` | `target/release/bimcraft` |

GitHub builds all three versions: open **Actions**, then **Build for Windows, macOS and
Linux**, choose the newest run and download them under **Artifacts**. The workflow runs when
the source on `main` changes, or by hand with **Run workflow**. It also publishes the Windows
version under **Releases**, once for each version number in `Cargo.toml`, and writes how the
build went to the branch `build-report`.

- The macOS app works on Apple silicon and Intel Macs. It is not signed by a registered
  developer, so macOS blocks it the first time; allow it in System Settings, Privacy &
  Security.
- The Windows program is not signed either, so Windows may warn the first time.
- The Linux program is built on Ubuntu 22.04 and needs that version or a newer one.

BIMCraft has only been used by hand on Windows so far.

Run the tests with `cargo test`. The checks that open Revit files use the sample projects that
come with Revit 2027, and are skipped when those are not on the computer.

## Command line options

| Option | What it does |
| --- | --- |
| `--open <file>` | opens a project at the start |
| `--view <name>` | shows that view first |
| `--tab <name>` | shows that ribbon tab first |
| `--zoom <times>` | starts closer in |
| `--run <command>` | gives a command once the window is there |
| `--screenshot <file.png>` | saves a picture of the window and exits |

## More

[MECHANICS.md](MECHANICS.md) lists the rules and numbers BIMCraft uses, where each one comes
from, and which are estimates.

BIMCraft is an independent project and is not affiliated with or endorsed by Autodesk. Autodesk
and Revit are trademarks of Autodesk, Inc.
