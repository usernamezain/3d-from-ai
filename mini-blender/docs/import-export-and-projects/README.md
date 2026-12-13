# Import, Export, and Projects

## Supported 3D Formats (`src/io_formats.rs`)

Mini-Blender prioritizes **`.glb` / `.gltf`** while supporting all major 3D interchange formats:

| Format | Import | Export | Notes |
|---|---|---|---|
| **`.glb` / `.gltf`** | Yes | Yes (Priority) | Exports all visible parts (including added primitives & 3D text), PBR materials, `TEXCOORD_0` UVs, and embedded PNG textures |
| **`.obj` (+ `.mtl`)** | Yes | Yes | Loads/writes object groups, normals, UVs, and `.mtl` material colors & diffuse textures |
| **`.stl`** | Yes | Yes | Auto-detects Binary & ASCII on import; exports Binary STL in world coordinates |
| **`.ply`** | Yes | Yes | Supports ASCII & binary little-endian on import; exports ASCII PLY with per-vertex colors |
| **`.off`** | Yes | — | Imports ASCII OFF polygon meshes |

---

## Save-All-Meshes Behavior

When you add primitives, 3D Text, duplicated parts, or appended models to a scene and click **File → Save / Export Model (`Ctrl+S`)**, Mini-Blender exports **all active visible parts together** into the output file.

By default, **Save / Export** and **Save Project** open inside the **`mini blender models/`** folder and automatically register the saved file in the Model Library.

---

## Project Files (`.mbproj`)

Use **File → Save Project (`.mbproj`)** and **File → Open Project (`.mbproj`)** to save a complete, self-contained JSON project including:
- All scene nodes, transforms, pivots, and parent-child hierarchy
- All meshes, materials, and PNG-compressed embedded textures
- All animation clips (Transform, Material/Color, and Camera keyframes)
- Camera state, multi-light rig settings, floor/shadow toggles, sky preset, and snap settings

---

## Render Image & Sequence Export

- **Save Render Snapshot (`.png`):** Captures the live OpenGL viewport (supports **Transparent PNG Background** when checked).
- **Export 360° Turntable Frames (`.png`):** Automatically orbits 360° and exports `frame_0001.png` .. `frame_0036.png` to a chosen folder.
- **Export Animation Frames (`.png`):** Steps through the active timeline clip and exports `frame_0001.png` .. `frame_0048.png`.
