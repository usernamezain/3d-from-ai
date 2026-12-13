# Modeling and Primitives

## Handcrafted 3D Primitives (`Add` Menu)

In **Edit Mode**, you can add procedural watertight 3D shapes directly to an existing model or an empty scene:

- **Basic:** `Cube`, `Sphere`, `Icosphere`, `Cylinder`, `Cone`, `Plane`
- **Architectural & Stylized:** `Torus`, `Pyramid`, `Prism` (6-sided), `Capsule`, `Ring` (hollow pipe), `Arch` (rounded portal), `Stairs` (stepped staircase)

Every added shape is created with clean outward normals, UV coordinates, a dedicated material, and an auto-centered pivot. When you save/export (`.glb`, `.obj`, `.stl`, `.ply`), all added shapes are saved together with the model.

---

## 3D Text Tool (`T Text` / `Add → 3D Text`)

Creates extruded 3D vector text as an editable scene node. Select any 3D Text object and open the **Text** tab in the right panel to live-edit:
- **Text String**
- **Size** & **Extrusion Depth**
- **Letter Spacing** & **Bold** thickness
- **Alignment** (Left / Center / Right)

---

## Transform, Pivot & Hierarchy Tools

- **Duplicate (`Shift+D`):** Clones the selected part (or entire subtree) with a slight X offset and Undo support.
- **Mirror (`Edit → Mirror Selected`):** Flips the selected part along `X`, `Y`, or `Z` with Undo support.
- **Snapping (`🧲 Snap`):** Quantizes gizmo drag movement, rotation (15° increments), and scale to clean steps.
- **Drop to Floor (`Floor`):** Moves the selected part or group so its lowest vertex rests cleanly at `Z = 0`.
- **In-Place Pivot (`Pivot → Center` / `Origin`):** Sets the rotation/scale pivot to the mesh's bounding-box center so rotating a part spins it in place instead of swinging around the world origin.
- **Per-Axis Reset:** Independent `Reset` buttons for Location, Rotation, and Scale.
- **Parent-Child Hierarchy (`Parent:` dropdown in Transform tab):** Link any part as a child of another part (with automatic cycle prevention and world-transform preservation). Moving or rotating the parent moves all children together.


---

## Mesh Topology, Loop Subdivision & Normal Smoothing

In the **Transform** tab (Edit Mode), you can inspect live vertex/triangle counts (`Mesh Topology`) and refine any imported or primitive mesh:

- **`🔺 Subdivide (4×)`:** Applies **Loop Subdivision**—welding vertices, splitting every triangle into 4 smooth triangles (`3/8*(A+B) + 1/8*(C+D)` edge points), and preserving sharp mechanical creases above `40°`. Click multiple times for `4×`, `16×`, or `64×` triangle density.
- **`🔺 Flat Split (4×)`:** Subdivides triangles `4×` without moving vertices.
- **`🔺 Subdivide All`:** Applies Loop Subdivision to every active part in the scene.
- **`✨ Smooth` / `◇ Flat`:** Computes crease-aware smooth normals (`40°` threshold) or flat faceted triangle normals.
- **`🕸 Tris` (Top Shading Bar):** Toggles a live triangle wireframe overlay on top of any shaded mode (`Solid`, `Material`, `Rendered`, `✏ Sketch`).
