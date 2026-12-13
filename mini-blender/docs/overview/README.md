# Overview

## What Is Mini-Blender?

**Mini-Blender** is a portable, pure-Rust 3D viewport, scene assembler, material editor, keyframe animator, and multi-format converter packaged into a single ~4.65 MB Windows executable (`mini-blender.exe`).

It is built specifically for workflows where 3D models are generated via AI/procedural engines (such as **Forma**, **BoneDry**, **Rootcause**, or **Jolteon**) or imported from standard 3D formats, and then inspected, assembled, textured/shaded, animated, and exported cleanly.

---

## Core Design Principles

1. **Ultra-Lightweight Footprint (< 5 MB):** Compiles to a single standalone binary with zero Python, Electron, or heavy runtime dependencies.
2. **Blender-Familiar UX:** Uses a 4-panel layout (Outliner + Model Library on the left, 3D OpenGL Viewport in the center, Properties Inspector on the right, Timeline + toggleable Keyframe Editor on the bottom) and classic modal shortcuts (`G`, `R`, `S`, `X/Y/Z`, `Shift+D`, `I`, `Ctrl+Z/Y`).
3. **Zero-Config Workspace Auto-Detection:** On startup, `detect_workspace_root()` walks up from both the working directory and the executable's path to automatically locate `output models/`, `mini blender models/`, and `animated-results/` — making it portable across clones and GitHub setups.
4. **Non-Destructive Undo/Redo:** Every transform, visibility toggle, rename, material color change, duplicate, mirror, and deletion is recorded on an undo stack (`Ctrl+Z` / `Ctrl+Y`).

---

## Source Modules

| File | Responsibility |
|---|---|
| `src/main.rs` | Application state, `egui` panels, gizmo/modal interaction, shortcuts, PNG sequence capture |
| `src/scene.rs` | Scene graph (`SceneNode`), PBR materials, handcrafted primitives, 3D Text generator, animation & keyframe sampling, `.glb` export |
| `src/viewport.rs` | OpenGL (`glow`) renderer, `OrbitCamera`, 3D gizmos, multi-light PBR shader, `✏ Sketch` toon/outline shader, studio floor & soft shadow |
| `src/io_formats.rs` | Pure-Rust importers & exporters for `.glb`/`.gltf`, `.obj`+`.mtl`, `.stl`, `.ply`, and `.off` |
| `src/project.rs` | Self-contained `.mbproj` JSON project serialization (scene, meshes, textures, lights, camera, keyframes) |
| `src/history.rs` | Undo/Redo command definitions (`TransformNode`, `SetVisibility`, `SetMaterialColor`, `SetDeleted`, `RenameNode`) |
| `src/config.rs` | Persistent `mini-blender-config.json` (keymap & theme) and `library.json` folder scanner |
