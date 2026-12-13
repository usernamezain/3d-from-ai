# Mini-Blender Documentation

**Mini-Blender** is a lightweight (~4.65 MB), single-executable Rust 3D studio built with `eframe`/`egui` + OpenGL (`glow`) + `glam`, designed to give AI-generated and custom 3D assets a fast Blender-style workflow without installing a ~950 MB desktop suite.

---

## Documentation Sitemap

Each topic lives in its own folder with a dedicated `README.md`:

| Folder | Topic | Summary |
|---|---|---|
| [`overview/`](overview/README.md) | **Overview** | What Mini-Blender is, architecture, workspace auto-detection, and design goals |
| [`ui-and-navigation/`](ui-and-navigation/README.md) | **UI and Navigation** | 4-panel Blender-style layout, camera controls, View/Edit/Render modes, and 5 shading modes (including `✏ Sketch`) |
| [`modeling-and-primitives/`](modeling-and-primitives/README.md) | **Modeling and Primitives** | 13 handcrafted shapes, 3D Text Tool, Duplicate, Mirror, Snapping, Drop to Floor, Pivot, and Parent-Child Hierarchy |
| [`materials-and-shaders/`](materials-and-shaders/README.md) | **Materials and Shaders** | Principled BSDF editor, Custom Shader presets, Hand-Drawn `✏ Sketch` Toon/Ink shader, Multi-Light Rig, Studio Floor & Sky presets |
| [`animation-and-timeline/`](animation-and-timeline/README.md) | **Animation and Timeline** | Transform keyframes (`I`), Color/Material keyframes, Camera keyframes, Loop/Once/Bounce modes, and the Toggleable Keyframe Editor |
| [`import-export-and-projects/`](import-export-and-projects/README.md) | **Import, Export, and Projects** | Multi-format 3D import/export (`.glb` priority, `.obj`, `.stl`, `.ply`, `.off`), Save-All-Meshes, `.mbproj` projects, and PNG / Turntable sequence export |
| [`shortcuts-and-config/`](shortcuts-and-config/README.md) | **Shortcuts and Configuration** | Full keyboard/mouse reference, `mini-blender-config.json`, `library.json`, and `custom_shaders.json` |

---

## Maintenance Rule

Whenever a new feature, shader, format, or UI control is added to Mini-Blender, update the corresponding folder's `README.md` (and this index if a new topic folder is added) so the documentation always matches the binary.
