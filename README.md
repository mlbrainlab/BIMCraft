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

- **Architecture:** walls, curtain walls, doors, windows, columns, floors, ceilings, roofs
  over any outline with hips, valleys and gable ends, straight and turning stairs, ramps,
  railings, shafts, rooms, levels and grids.
- **Structure and systems:** beams, braces and foundations; ducts, pipes, cable trays,
  conduits, fixtures and equipment.
- **Drawings:** floor and ceiling plans, elevations, sections, 3D, drafting views and legends,
  with dimensions, tags, notes and filled regions. Dimensions follow the walls, doors, grid
  lines and levels they measure, and typing a new value on one moves what it measures. A dimension can be
  locked, and a row of things can be kept evenly apart. Sheets come with a title block.
- **Your own components:** make furniture, doors, windows, lights and other things with
  named sizes, types, formulas and shapes, and cut shapes out of them. Put one inside
  another, and give them a symbol of their own for plans. Placed ones follow every change. (Component, then Make or Edit a Family.)
- **Lists:** schedules, material takeoffs and sheet lists. Click a cell to change the model
  from the table; choose columns, filters, sorting, groups, totals and calculated columns.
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
- **Scripts:** a small language, JavaScript or TypeScript, boxes joined by wires, and studies that try many
  inputs. A script can also run by itself whenever something is added, changed or deleted.
- **AI assistants:** an assistant that speaks MCP can look at the open project, measure it,
  make pictures of it and change it, also with the program's own buttons. You choose how far it may go and when you are asked;
  every change can be undone and is written down. (Manage, Macros and Scripts, AI Assistant.)
- **Link and import:** other BIMCraft or Revit projects, IFC, DXF, PDF line work, OBJ, STL,
  point clouds, ground points, gbXML and pictures.
- **Export:** PDF, IFC, gbXML, DXF, SVG, PNG, OBJ, STL, CSV tables, and a 3D web page anyone
  can open in a browser.

Projects can be in millimetres or in feet and inches, and are saved as `.bimcraft` files.
The window follows the computer's light or dark theme, or stays in the one you choose.

## Opening Revit files

These come in: levels, grids, walls, floors, ceilings, roofs, rooms, doors, windows, placed
families, stairs (with their step counts) and railings, ducts and pipes (also flexible ones), the colours
of materials, phases, views, sheets and most schedules.

Save keeps the whole project in a `.bimcraft` file.

## Saving into a Revit file (new, please check the result)

**File > Save a Revit Copy** writes these changes into a copy of the Revit file a project was
opened from. The opened file is never changed.

- Names of levels, grids, views, sheets and rooms, sheet and room numbers, room finishes,
  marks, comments and the project's details.
- The words of text notes, and notes that were moved (not those with a leader line).
- The scale, detail level and display style of views that have no view template.
- Furniture, plants and other placed things that were moved or turned, when they stand by
  themselves: not in a group, not attached to a wall or floor, not cut by or connected to
  anything else.

Everything else that was moved, resized, added or deleted is not written; BIMCraft lists it
after saving. New settings of a schedule (its columns, filters and sorting) are not written
either. Tags and dimensions beside moved things stay where they were. The copies
read back correctly in BIMCraft, and one has been opened in Revit successfully; not every kind
of change has been checked there. Revit may say that the file was last saved by another
program.

Known gaps when opening Revit files:

- Curved grids and leaning curtain walls are left out.
- Materials show as plain colours, without patterns or pictures.
- Views through a camera are drawn without perspective.
- Railings show their type and rail heights, but not the rules for placing balusters.
- Some measured areas differ from Revit's by up to 7% in the sample project used for testing.
- Very large projects need a lot of memory: about 2 GB for a 183 MB file.

## What is not built yet

- Writing new, deleted or resized things, walls, doors and level heights into Revit files, and
  reading or writing DWG, DGN, SAT and SKP files. Their formats are not published; save those
  as DXF, OBJ, STL or IFC first.
- Everything that needs Autodesk's online services: cloud projects and rendering, the online
  component library, the parameters service and the assistant.
- Python for scripts. TypeScript runs, but its types are not checked.
- Reading the shapes out of the original's family files. Components can be made here, or
  loaded from a family's list of types or a 3D shape.
- Curved and spiral stairs, and roofs whose sides have different slopes.
- Assistants can press the buttons that work on the project, but not those for files,
  printing, sharing and the program's own options.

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
| `--assist` | lets AI assistants use this window, this one time |
| `--mcp` | connects an AI assistant to the open window |
| `--mcp <file> --allow look` | lets an assistant work on a project file without a window; `look`, `values` or `all` |

## More

[MECHANICS.md](MECHANICS.md) lists the rules and numbers BIMCraft uses, where each one comes
from, and which are estimates.

The letters in the window are [Inter](assets/fonts/Inter-LICENSE.txt), by The Inter Project
Authors, under the SIL Open Font License.

BIMCraft is an independent project and is not affiliated with or endorsed by Autodesk. Autodesk
and Revit are trademarks of Autodesk, Inc.
