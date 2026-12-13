# Shortcuts and Configuration

## Default Keyboard & Mouse Shortcuts

| Shortcut | Action |
|---|---|
| `G` / `R` / `S` | Modal Move (Grab) / Rotate / Scale |
| `X` / `Y` / `Z` (during modal) | Lock transform to X, Y, or Z axis |
| `Shift+D` | Duplicate selected part / subtree |
| `I` | Insert transform keyframe at current timeline time |
| `H` / `Alt+H` | Hide selected part / Unhide all parts |
| `X` or `Delete` | Delete selected part (Undoable) |
| `F` | Frame all / selected in camera |
| `Space` | Play / Pause animation timeline |
| `Tab` | Cycle View / Edit / Render mode |
| `Z` | Toggle Wireframe shading |
| `Shift+G` | Toggle viewport ground grid |
| `Ctrl+O` / `Ctrl+Shift+O` | Open model / Append model to scene |
| `Ctrl+S` | Save / Export model |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `1` / `3` / `7` / `0` | Front / Right / Top / Isometric camera view |

---

## Configuration Files (Workspace Root)

All configuration files are stored in the auto-detected workspace root:

1. **`mini-blender-config.json`:** Stores customizable keymap bindings, theme colors (`bg_viewport`, `accent_orange`), panel sizes, and default grid/axes visibility.
2. **`library.json`:** Stores registered model folders. Automatically includes `output models/`, `mini blender models/`, and `animated-results/`, and prunes missing folders on startup.
3. **`custom_shaders.json`:** Stores user-saved `ShaderPreset` definitions created in the **Shader** tab.
