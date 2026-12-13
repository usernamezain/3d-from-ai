---
description: Create a watertight 3D model, preview, and CAD blueprints from a reference image
---

# Create 3D Model Workflow

1. **Inspect the Reference Image**:
   - Identify overall dimensions, orientation (e.g., length along `X`, thickness along `Y`, height along `Z`), and every tiny sub-part (bolts, vents, rails, grips, collars, chamfers).
   - Separate **3D geometry** from **surface textures** (hex grids, panel lines, brushed grain, circuit traces belong in `mat(..., pattern=...)`, NOT extra 3D polygons!).

2. **Author the `.sculta` Script**:
   - Save to `working-area/scripts/<model_name>.sculta`.
   - Use `blade2d(..., tip_len=...)` for sharp tapered blades, `wrap_band` / `ribbon` for bindings, `knurl_cyl` for diamond-knurled grips, `curve_poly` / `fillet_poly` for smooth curves, `sub(...)` for drilled holes, and `bevel("all", w, segs=3)` for rounded bevels.
   - Prefix consumed boolean helper meshes with `_` (e.g., `_holes`) so they are omitted from multi-part exports.

3. **Export Everything in One Command**:
   ```powershell
   .\working-area\forma\target\release\sculta.exe eval --scene `
     --out "output models\<model_name>\<model_name>.glb" `
     --out "output models\<model_name>\<model_name>.obj" `
     --render "output models\<model_name>\<model_name>_preview.png" `
     --draw "output models\<model_name>\<model_name>_blueprint.svg" `
     --draw-detailed "output models\<model_name>\detailed-blueprint.svg" `
     --draw-parts "output models\<model_name>\blueprint_svg" `
     "working-area\scripts\<model_name>.sculta"
   ```

4. **Verify**:
   - Confirm every part reports `WT=ok NM=0 B=0`.
   - Visually inspect `output models\<model_name>\<model_name>_preview.png` to catch orientation, tip taper, or floating-part issues before reporting done.
