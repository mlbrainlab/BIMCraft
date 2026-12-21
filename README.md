<img src="assets/social-preview.png" alt="BIMCraft: building design for Windows, macOS and Linux" width="100%">

# BIMCraft

BIMCraft is a desktop app for designing buildings. You draw walls, doors, floors and roofs
once, and the plans, elevations, sections, 3D views, schedules and sheets all come from that
one model. It is written in Rust and runs on Windows, macOS and Linux.

It can also open Autodesk Revit projects, templates and families (`.rvt`, `.rte`, `.rfa`)
without Revit, with the limits listed below.

![BIMCraft on Windows, macOS and Linux](assets/platforms.png)

## Install or update

**macOS and Linux**: one line in the Terminal installs BIMCraft, and the same line updates it
later. Nothing has to be downloaded first. While the project is private, GitHub gives the
script only to someone signed in, so this line uses the GitHub command line tool (signed in
with `gh auth login`):

```sh
gh api -H "Accept: application/vnd.github.raw" repos/mlbrainlab/BIMCraft/contents/setup.sh | sh
```

Once the project is public, this shorter line does the same without a sign-in:

```sh
curl -fsSL https://raw.githubusercontent.com/mlbrainlab/BIMCraft/main/setup.sh | sh
```

**Windows**: download `BIMCraft-<version>-Windows.zip` from **Releases**, unpack it and start
`bimcraft.exe`.

<details>
<summary>More choices, and where BIMCraft goes</summary>

Put the choice after `sh -s --`, as in `... | sh -s -- --check`. With a copy of the script,
`sh setup.sh --check` does the same.

| Choice | What it does |
|---|---|
| *(none)* | install, or update to the newest release |
| `--check` | say which version is installed, and which is newest |
| `--version 0.10.0` | install that release instead (also to go back to it) |
| `--from BIMCraft-0.10.0-macOS.dmg` | install from a release file already downloaded |
| `--uninstall` | take BIMCraft away (saved projects stay) |

- **macOS:** BIMCraft goes into Applications (into your own Applications folder when the main
  one cannot be written). Start it from Launchpad or Applications.
- **Linux** (64-bit Intel and AMD, Ubuntu 22.04 or newer): it goes into
  `~/.local/share/bimcraft`, with `bimcraft` to type in `~/.local/bin` and an entry with its
  icon in the applications menu.
- Close BIMCraft before an update: the script stops if it is open.
- While the project is private, the download also needs the sign-in: the GitHub command line
  tool signed in, or an access token that may read the project in `GITHUB_TOKEN`. With
  `--from` no sign-in is needed.

</details>

![A floor plan in BIMCraft](shots/main.png)

![The same house in 3D](shots/3d.png)

## What it does

- **Home screen:** File > Close Project shows large buttons for a new project, opening one
  or the sample house, and the projects opened or saved last, each with a picture of how it
  looked when last saved or closed (a Revit file starts with its own preview picture).
- **Architecture:** walls (also leaning ones), curtain walls, doors, windows, columns, floors,
  ceilings, roofs over any outline with hips, valleys, gable ends and a slope of its own for
  each side, straight, turning, curved and spiral stairs, ramps, railings with rules for
  their rails and balusters, shafts, rooms, levels and straight or curved grid lines.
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
- **Cloud and shared folders:** the folders of OneDrive, Google Drive, Dropbox, iCloud Drive,
  Box and Nextcloud on the computer are found by themselves, and any other folder (a network
  drive, for example) can be added. Projects are opened from there, kept there, shared with a
  team there, and drawings and the 3D model are published there. See below.
- **Scripts:** a small language, JavaScript, TypeScript or Python, boxes joined by wires, and studies that try many
  inputs. A script can also run by itself whenever something is added, changed or deleted.
  Scripts work only on the project: they cannot read or write files, start programs or use
  the network. The scripts of a project that did not come from this computer do not run by
  themselves until you let them (Manage, Macro Security).
- **AI assistants:** an assistant can look at the open project, measure it, make pictures of
  it and change it, also with the program's own buttons. You choose how far it may go and when
  you are asked; every change can be undone and is written down. There are two ways: the
  **Assistant** window inside BIMCraft, which uses a key of your own (Add-Ins tab; see below),
  and assistant programs on the computer that speak MCP (Manage, Macros and Scripts, AI
  Assistant).
- **Link and import:** other BIMCraft or Revit projects, Revit family files (their types and
  their shape), IFC, DWG, DXF, DGN (versions 7 and 8), SketchUp models (saved by SketchUp 2021
  or later), SAT, FBX, COLLADA, glTF, the flat pages of DWFx and DWF files, PDF line work,
  OBJ, STL, point clouds, ground points, gbXML and pictures.
- **Export:** PDF, IFC, gbXML, DWG, DXF, DGN (version 7), DWFx, SAT, FBX, COLLADA, glTF, SVG,
  PNG, OBJ, STL, CSV tables, and a 3D web page anyone can open in a browser.

Projects can be in millimetres or in feet and inches, and are saved as `.bimcraft` files.
The window follows the computer's light or dark theme, or stays in the one you choose.

## Cloud and shared folders

Revit's cloud projects live on Autodesk's own online service, which BIMCraft cannot use. In
their place BIMCraft works with a folder that reaches the other computers by itself: the
folder of a cloud drive, or a shared network folder. BIMCraft signs in nowhere and sends
nothing itself; it reads and writes files in that folder (in a folder `BIMCraft` inside it),
and the drive's own program carries them.

| In the original | Here (File menu, and the list under Manage Models on the Collaborate tab) |
| --- | --- |
| Open Cloud Model, Manage Cloud Models | **Cloud Models**: the projects in the folder, with size, date and team; open, join, save a copy, rename, copy, put away (moved to a folder `Put Away`, never deleted) |
| Collaborate in Cloud | **Collaborate in Cloud**: shares the open project into the folder; everyone works in a copy of their own and **Synchronize** brings the changes together |
| Publish, Publish Settings | **Publish**: writes the chosen sheets and views as one PDF, the 3D model as a web page, and if wanted an IFC file and the project, into a new dated folder under `Published`, with a page that lists them |

Good to know with cloud drives:

- Wait until the drive's program shows the folder as up to date before and after you
  synchronize. BIMCraft refuses to synchronize while only part of a shared project has arrived.
- When two people synchronize in the same minute, the drive's program may keep two copies
  ("conflicted copy", or the name with a computer's name or a number added). BIMCraft finds
  such copies and tells you; Restore Backup has the earlier states.
- Sharing the folder with other people is done in the drive's own program or website.
- A project that names a shared project or watched files this computer has not worked with,
  or a copy of a shared project that was not made here with Share or Join, may have come
  from someone else: BIMCraft asks before it looks at those places or synchronizes.

Tried with folders on this computer standing in for a cloud drive; not yet tried with two real
computers and a real drive between them.

## The Assistant window (your own key)

**Add-Ins, Assistant** opens a conversation with an AI model that works in the open project:
it answers questions about it, checks it and changes it, with the same tools, rules and record
as assistants from outside. As in the original, it stands at the right of BIMCraft's window,
with the conversation filling it and the settings (service, model, key, what it may do) behind
the small cog at its top; the settings also show while something they need is missing. With
"At the right of BIMCraft" unticked it is a window of its own instead: it can stand anywhere on
the screen, beside BIMCraft or on a second screen, and stays in front unless you untick "Stay in
front". A change that waits for your yes can be allowed or refused there too. You bring the key (the
service bills you, not BIMCraft):

| Service | Where the key comes from |
| --- | --- |
| Anthropic (Claude) | console.anthropic.com |
| OpenAI | platform.openai.com |
| Google (Gemini) | aistudio.google.com |
| OpenRouter (many makers with one key) | openrouter.ai |
| On this computer (Ollama) | no key: nothing leaves the computer |
| Another service that speaks OpenAI's way | its address and, if it wants one, its key |

- No model is made for building design alone. The ones suggested are general models that
  are good at careful work with tools; what makes them useful here is that they can read and
  change the project itself. The names of models change every few months: **Refresh** asks
  the service which ones your key offers.
- The key goes to the chosen service only. It is never written into a project, the record
  or a message. By default it is forgotten when BIMCraft closes; if you tick "Keep it for next
  time" it is kept in BIMCraft's settings folder, on Windows locked to your account by
  Windows, on macOS and Linux in a file only your account can read. A key in the computer's
  settings (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY`, `OPENROUTER_API_KEY`) is
  used too.
- What you write, and what the assistant looks up in the project to answer (names, sizes,
  values, and pictures of views unless you switch those off), goes to that service. The
  window says so before the first message.
- It needs the program `curl`, which Windows 10 and 11 and macOS bring along; on Linux
  install the package `curl`.

Checked with a stand-in service on this computer and by asking the real services without a
key. A real conversation has been held with Anthropic's service; the other services have not
been tried with a key yet.

## Opening Revit files

These come in: levels, grids, walls (also leaning ones), floors, ceilings, roofs, rooms,
doors, windows, placed families, stairs (with their step counts) and railings with the rules
for their rails and balusters, ducts and pipes (also flexible ones), the colours and line
patterns of materials, phases, views, sheets and most schedules.

A family file (`.rfa`) adds its types to the open project together with the shape the file
was saved with: whatever is placed with those types shows it. A family file keeps the shape
of one size only. Where the sizes of its types (width, depth, length, height, diameter) tell
which way that shape was measured, the other types show it stretched to their own sizes;
where they do not, every type shows the saved shape. Stretching is not the same as the
family's own rules: a table that only gets longer shows thicker legs too.

Save keeps the whole project in a `.bimcraft` file.

## Saving into a Revit file (please check the result)

**File > Save a Revit Copy** writes these changes into a copy of the Revit file a project was
opened from. The opened file is never changed.

- Names of levels, grids, views, sheets and rooms, sheet and room numbers, room finishes,
  marks, comments and the project's details.
- The words of text notes, and notes that were moved (not those with a leader line).
- The scale, detail level and display style of views that have no view template.
- Furniture, plants and other placed things that were moved or turned, when they stand by
  themselves or on a level floor they stay on: not in a group, not attached to a wall,
  ceiling or work plane, not cut by or connected to anything else.
- Such things taken away, when they stand by themselves and nothing else in the file refers
  to them (a tag, a dimension or a view that hides one keeps it in the copy).
- New things of that kind, written as copies of one in the file: a copy made in BIMCraft,
  or a thing placed anew that has the same type, size and level as one that stands by
  itself in the file. The copy carries the mark and other words of the one it was made from.
- Such things given another type of their family, when a thing of that type stands by itself
  on the same level in the file: the thing keeps its own number, middle, direction, height
  above the level, mark, comments and tags, and is written from that one.

Everything else that was moved, resized, added or deleted is not written; BIMCraft lists it
after saving. That includes walls, floors, roofs and everything attached to them, things
given a type that no thing standing by itself on their level has, another size for a thing,
and levels set to another height: the file keeps the finished shapes of everything on a level, and BIMCraft does not
work those out anew the way Revit does. New settings of a schedule (its columns, filters and
sorting) are not written either. Tags and dimensions beside moved things stay where they
were.

The copies read back correctly in BIMCraft. Copies of one sample project with a thing moved,
one taken away, two added and a level renamed were opened in Revit 2027: it opened them
without a notice about the file, and its own check on loading found nothing missing. A copy
of another sample with a thing given another type opened the same way, and Revit's own IFC
export of it gives that thing the new type and the new type's shape, at its old place and
height. What
Revit shows of the changed things in each view was not compared, so look the copy over
there before you rely on it.

Known gaps when opening Revit files:

- Curved grid lines are read the way curved walls are kept; no file at hand holds one, so
  this could not be checked against a real one.
- Materials show their pictures (brick, wood, tiles) in level 3D views set to the new
  Realistic style, when the picture library that comes with Revit is installed on the same
  computer: BIMCraft reads the pictures from there and carries none itself. Set the
  `BIMCRAFT_MATERIAL_PICTURES` environment variable to another folder to use your own.
  Camera views, printing and exported pictures show the colours only, and so do materials
  whose picture is not found. Shine, relief and see-through pictures are not used.
- Views through a camera are drawn without perspective.
- A curtain wall that leans comes in leaning; its panels keep the shapes the file gives them.
- Measured areas agree with Revit's own area report to 1% in the sample project used for
  testing; two of its 57 rooms differ more (by 2% and 9%). Curtain panels that are walls are
  listed under one name instead of their wall's.
- Very large projects need a lot of memory: about 2 GB for a 183 MB file.

## What is not built yet

- Writing new, deleted or resized things, walls, doors, level heights, and things in groups or
  attached to walls into Revit files. Revit keeps the worked-out shape of everything that
  depends on such a change (a wall under a moved level, the hole a door cuts) and only
  works it out again itself; a copy changed from outside would hold a model that disagrees
  with itself. Keep such changes in the BIMCraft project, or pass them on as IFC.
- NWC files, SketchUp files saved before SketchUp 2021, and the 3D pages of DWF files: their
  formats are not published and are not read. Save those as IFC, DWG, COLLADA or a newer
  SketchUp file first. (DGN version 8, the older DWF and newer SketchUp files are read with
  BIMCraft's own readers, worked out from sample files: lines, arcs, curves, words, dimensions
  and placed symbols of DGN version 8, and its solids and surfaces made by moving an outline, its meshes
  and its curved surfaces as faces; lines, outlines and words of DWF pages; faces, groups, components,
  colours and the pictures of materials of SketchUp models. A SketchUp picture is kept in the
  project and shows in the realistic style where it was put on each face: moved, turned and
  sized as in SketchUp. A picture whose corners were dragged apart (distorted) is laid on as
  the nearest even placement. Left out: DGN version 8 solids made by turning an outline, smart
  solids (kept in another program's own form), the cut-out edges of curved surfaces, the
  numbers of angle dimensions and words typed in place of a dimension's own;
  SketchUp's words, dimensions and guides. They are not written: BIMCraft writes
  DGN version 7 and DWFx.)
- What needs Autodesk's own online services: rendering in the cloud, the online component
  library and the parameters service. Cloud projects and the assistant are replaced by the
  two sections above, not connected to Autodesk's.
- TypeScript runs, but its types are not checked. Python runs the usual language without
  its add-on libraries.
- The rules of a family file that reshape it for each of its sizes. Other sizes follow
  BIMCraft's own rule instead: furniture and the like show the saved shape stretched (or
  unchanged where the sizes do not tell how); doors and windows show it fitted, with frame and
  trim keeping their width while the leaf or glass between them grows or shrinks, and their trim
  moved to the faces of the wall they stand in. For the sample families this matches the shapes
  a project of the original keeps for their other sizes. In plans they show the family's own
  lines (its swing, frame and trim, or its window symbol), fitted the same way, with the swing
  kept round, and the faces of the wall below a window run across its opening. Each line
  shows at the detail levels (coarse, medium, fine) the family gives it, so a door's frame is
  plainer in a coarse plan than in a fine one. A family that draws nothing outside its wall
  but lets the 3D shape of its trim show in plans has that trim drawn from the shape: cut at
  the plan's cut height and seen from above below that; the sample windows let theirs show only
  in elevations, so their plans have none. Which settings mean what was worked out from the
  sample families and one plan of the original, not from its documents.
  Doors and windows from an opened project of the original show, in plans, the lines the
  project keeps for each of their types: a door's swing and leaf, a window's frame and sashes,
  at the size of the type. A door's frame and trim, which the original cuts from its 3D shape,
  are cut from the shape at the plan's cut height, its closed panel left out (found by looking
  at the sample doors). These lines show at every detail level, and a
  door or window type that keeps no such lines, like the sample sliding doors, keeps
  BIMCraft's own symbol.
- Each plan has a cut height (Cut Plane in its properties, 4'-0" above its level unless set);
  a plan from an opened project of the original takes the cut of its view range. It sets
  where door frames, trim and sills are cut and where a leaning wall is shown. Such a plan
  also takes the rest of its view range (Top, Bottom and View Depth in its properties) and
  shows what lies between its view depth and its top; what lies below its bottom is drawn
  as the rest is, not in the lighter style the original uses for it. A plan made in BIMCraft
  shows everything of its level and what else reaches up to 7'-6" above it, until its range
  is set. A ceiling plan is cut at its own height (7'-6" unless set) and looks up to the
  level above, or to its view depth from an opened project: it shows its level's ceilings and
  what reaches up past its cut, so walls lower than the cut are left out and walls run on
  over doors and windows the cut passes above. In any plan, a door or window opens its wall
  only where the cut goes through it. A cut above or below a whole door or window cuts its
  shape halfway up instead, a stand-in for how the original shows it from above. Lines a
  project's door and window types keep for every view are drawn when they lie below 4'-0",
  whatever the plan's cut, and a view template's view range is not followed.
- Assistants can press the buttons that work on the project, but not those for files,
  printing, sharing and the program's own options.

Each tab lists what it lacks under **Not built**.

The tabs follow the original's own panels, panel names and order of buttons (read from pictures
of its 2027 version). Tools of BIMCraft that the original does not show on a tab are in the list
behind a button (the small arrow under or beside its name) or in the list that opens under a
panel's name (the small arrow after the name). The Project Browser has the original's row of
buttons (All, Views, Legends, Schedules, Sheets, Families, Groups, Links) and a search box, and
lists views as the original does by default: by discipline, then by kind and type of view, as
in "Floor Plans (Architectural Plan)". Views from a Revit file keep the discipline and type the
file gives them; views made here are Architectural. Manage, Additional Settings, Browser
Organization can list them all together instead. Its tree has the original's dotted lines and
a small picture before each view, sheet and family type. As in the original, a click picks a view, sheet or
schedule there and the Properties pane shows its properties while the open view stays; a double
click opens it. A branch opens and closes with its small box or a double click; the top of the
views, schedules or sheets shows the browser's own properties (its folders and filter).

Every ribbon button has a picture of BIMCraft's own (no pictures of the original are used),
and buttons the original shows as a picture alone are shown so here too. The rest of the window
follows the original as well:

- **Properties**: at the top, a box with the picture and the type of what is selected (click it
  for the other types), then the list of what is selected by kind ("Walls (2)"; with several
  kinds selected, choose whose properties show) and **Edit Type**.
- **The row under the drawing**: the scale, then small pictures that open lists: detail level,
  visual style, sun (Solar Study, Sun Settings), temporary hide/isolate, reveal hidden, zoom to
  fit.
- **The drawing's upper right**: the navigation wheel and zoom (to fit, in and out).
- **View tabs**: a small picture of the kind of view, and at the right end the list of open
  views with Close Inactive Views.
- **Status bar**, at the right: the active workset and, in a project with design options, the
  active option ("Main Model" for none); what you make from then on belongs to them. Then
  the switch that lets pinned things be picked or not, and the filter with the number
  selected; click it to keep only some kinds of them.
- **The ribbon** folds to its tabs with the small button after them; folded, a tab shows its
  buttons over the drawing until one is used. **Properties** orders its rows in their groups
  or by name (the three small buttons at its bottom left).
- On Linux the window has rounded corners, as on macOS and Windows 11.

## Build it

You need [Rust](https://rustup.rs).

| System | Command | Result |
| --- | --- | --- |
| Windows | `cargo build --release` | `target/release/bimcraft.exe` |
| macOS | `sh build-macos.sh` (with `--dmg` also a disk image) | `dist/BIMCraft.app`, `dist/BIMCraft-<version>-macOS.dmg` |
| Ubuntu | `sh build-ubuntu.sh` | `target/release/bimcraft` |

GitHub builds all three versions: open **Actions**, then **Build for Windows, macOS and
Linux**, choose the newest run and download them under **Artifacts**. The workflow runs when
the source on `main` changes, or by hand with **Run workflow**. When all three were built, it
publishes them together under **Releases**, once for each version number in `Cargo.toml`
(up to 0.3.0 only the Windows version), and writes how the build went to the branch
`build-report`.

- Each release file carries its version in its name, as in `BIMCraft-0.10.0-macOS.dmg` (up to
  0.9.0 the names had no number).
- Each release also has `SHA256SUMS.txt`, the fingerprint of every file in it. To check a
  download: `sha256sum -c SHA256SUMS.txt --ignore-missing` (on a Mac: `shasum -a 256 -c ...`).
- The macOS app works on Apple silicon and Intel Macs. It comes as a disk image: open it and
  drag BIMCraft onto Applications, or use `setup.sh` (see Install or update). From 0.8.0 on it is signed by a
  registered developer; a version that Apple has also checked (notarized) opens without a
  warning. 0.8.0 and 0.9.0 were not checked by Apple, so macOS asks the first time: allow it
  in System Settings, Privacy & Security, Open Anyway. (When `setup.sh` downloads it itself,
  macOS does not ask: only files a browser downloads are marked for that question.) Versions up to 0.7.0 were not signed at all. `build-macos.sh` has Apple check the
  disk image when it is given `NOTARY_PROFILE` (a login saved with `xcrun notarytool
  store-credentials`) or the Apple ID, team and app-specific password.
- On a Mac the menus are in the system's menu bar at the top of the screen (BIMCraft, File,
  Edit, View, Tools, Window, Help) with the usual Command keys, and the window has the
  system's own title bar. The Tools menu holds every button of the ribbon, so the search box
  of the Help menu finds them. The File button inside the window is left out there.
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
| `--version` | says which version this is, and exits (from 0.10.0 on) |

## License

BIMCraft is free software: you can use it, share it and change it under the terms of the
[GNU General Public License](LICENSE), version 3 or (at your choice) any later version. If you
share BIMCraft or a changed version of it, you share it under the same license, with its source.
It comes with no warranty. The libraries and fonts it is built with keep their own licenses
(see below).

## More

[MECHANICS.md](MECHANICS.md) lists the rules and numbers BIMCraft uses, where each one comes
from, and which are estimates.

The letters in the window are [Instrument Sans](assets/fonts/InstrumentSans-OFL.txt), by The
Instrument Sans Project Authors, with [Inter](assets/fonts/Inter-LICENSE.txt), by The Inter Project
Authors, for the few signs it lacks; both under the SIL Open Font License. Exported drawings
carry one font made of the two (`make-letters.py` makes it), under the same license.

BIMCraft is built with libraries of others, each under its own licence: egui and eframe (MIT
or Apache-2.0) for the window, Boa (MIT or Unlicense) for JavaScript, oxc (MIT) for
TypeScript, Monty (MIT; the Python language itself under the Python Software Foundation
License) for Python, and acadrust (MPL-2.0) for DWG, SAT, FBX, COLLADA and glTF files. The
readers and writers for Revit, DGN and DWFx files are BIMCraft's own. All of them, with
their licenses and the license texts their packages carry, are listed in
[assets/licenses.txt](assets/licenses.txt), which the About window shows and can save; after a
change of libraries, `python3 make-licenses.py` writes it again.

BIMCraft is an independent project and is not affiliated with or endorsed by Autodesk. Autodesk
and Revit are trademarks of Autodesk, Inc.
