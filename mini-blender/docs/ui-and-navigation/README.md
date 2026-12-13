# UI and Navigation

## 4-Panel Workspace Layout

1. **Top Menu & Quick Toolbar**
   - **File / Add / Edit / View** menus.
   - **Mode Selector:** `View` (read-only inspection), `Edit` (full modeling/material/keyframe editing), `Render` (clean studio lighting preview).
   - **Gizmo Tools:** `Select`, `✥ Move (G)`, `↻ Rotate (R)`, `⤢ Scale (S)`, `🧲 Snap`, `Gizmo` scale multiplier.
   - **Quick Actions:** `Duplicate`, `Delete`, `Floor` (Drop to `Z=0`), `T Text`, `🔄 Turntable`.
   - **Shading Modes:** `Wire`, `Solid`, `Material`, `Rendered`, `✏ Sketch`.
2. **Left Panel (Model Library & Scene Outliner)**
   - **Model Library:** Scans `output models/`, `mini blender models/`, `animated-results/`, and any custom folders you add. Toggle `+ Append to Scene (Multi-Model)` to combine multiple models in one scene.
   - **Scene Outliner:** Hierarchical tree of every part in the scene with eye-icon visibility toggles, double-click/button rename, isolate/unhide, and group lock (`🔒 Lock Group`).
3. **Center 3D Viewport**
   - Real-time OpenGL 3.3 viewport with Z-up right-handed coordinates, optional ground grid, studio floor, soft contact shadow, and interactive RGB axis gizmos.
4. **Right Properties Panel**
   - **Transform:** Parent selector, Location/Rotation/Scale (`Reset` per-axis), Pivot (`Center` / `Origin`), Mirror (`X/Y/Z`), Drop to Floor.
   - **Text:** Live 3D Text editor (string, size, depth, letter spacing, bold, alignment).
   - **Shader:** Principled BSDF controls, color keyframing, and Custom Shader presets.
   - **Render:** Multi-light rig, studio floor & shadow toggles, sky presets, and PNG / Turntable / Animation frame export.
   - **History:** Visual Undo/Redo command list.
5. **Bottom Timeline & Toggleable Keyframe Editor**
   - Playback controls, scrubber, speed/duration, Loop/Once/Bounce modes, Camera & Material keyframe buttons, and **`📊 Keyframes`** toggle to open/hide the full hand-editable Keyframe Editor panel.

---

## Camera Navigation (Mouse & Touchpad)

| Action | Input |
|---|---|
| **Orbit** | Middle-mouse drag, Right-mouse drag, or `Alt` + Left-mouse drag (great for laptop touchpads) |
| **Pan** | `Shift` + Middle-mouse drag, or `Shift` + Right-mouse drag |
| **Zoom** | Scroll wheel, Pinch, or bottom-right `➕` / `➖` buttons |
| **Frame Selected / All** | `F` or bottom-right `⌂ Frame` button |
| **View Presets** | Bottom-right `Front` (`1`), `Right` (`3`), `Top` (`7`), `Iso` (`0`) |
