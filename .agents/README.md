# AI Agent Guide — MiniBlender + Sculta 3D Studio

Read this first whenever operating in this repository (`https://github.com/usernamezain/3d-from-ai.git`).

## Exact Shortcut Paths

| Purpose | Exact Path (Relative to Repo Root) |
|---|---|
| **Sculta CLI Binary** | `working-area/forma/target/release/sculta.exe` (or `sculta` on macOS/Linux) |
| **MiniBlender Binary** | `mini-blender/target/release/mini-blender.exe` (or `mini-blender` on macOS/Linux) |
| **Sculta Engine Source** | `working-area/forma/` (`sculta-core`, `sculta-lang`, `sculta-cli`) |
| **MiniBlender Source** | `mini-blender/src/` |
| **MiniBlender Docs** | `mini-blender/docs/README.md` |
| **Parametric `.sculta` Scripts** | `working-area/scripts/` |
| **Reference Images** | `images/` |
| **Generated Outputs** | `output models/<model_name>/` (`.glb`, `.obj`, `_preview.png`, `_blueprint.svg`, `detailed-blueprint.svg`, `blueprint_svg/`) |
| **Saved MiniBlender Projects** | `mini blender models/` |
| **Showcase Gallery** | `showcase/` |
| **Poster & Branding** | `assets/poster.jpg` |
| **CI Build Workflow** | `.github/workflows/build.yml` |
| **Config & Library** | `library.json`, `mini-blender-config.json` |

---

## Build Commands

### Build Sculta CLI
- **Windows (GNU LLVM toolchain, if installed)**:
  ```powershell
  cd working-area/forma
  cargo +stable-x86_64-pc-windows-gnullvm build --release -p sculta-cli
  ```
- **Standard Windows MSVC / macOS / Linux**:
  ```bash
  cd working-area/forma
  cargo build --release -p sculta-cli
  ```

### Build MiniBlender
```bash
cd mini-blender
cargo build --release
```

---

## Honest Capabilities & Boundaries

### CAN Generate Well
- Hard-surface & mechanical props (sci-fi blades, blasters, macro pads, bots, gears, pipes, brackets).
- Clean boxy & modular architecture (houses, cabins, pavilions, lanterns, furniture).
- Watertight CSG assemblies (`add`, `sub`, `mask`/`intersect`) with `WT=ok NM=0 B=0`.
- Procedural surface textures baked into `.glb` (`mat(..., pattern="hex"|"grid"|"brushed"|"circuit"|"knurl"|"noise")`) — **never** model flat surface etchings as protruding 3D polygons!
- Multi-format exports (`.glb`, `.obj`, `.stl`, `.3mf`, `.step`) + `detailed-blueprint.svg` + per-part `blueprint_svg/`.

### CANNOT Generate Well (Be Honest with the User)
- Realistic human bodies, human faces, lifelike musculature, or ZBrush-level organic anatomy.
- Skeletal bone rigging / IK animation (MiniBlender animates object transforms & colors only).
- Soft-body cloth physics or hair card simulation.

---

## Sub-Guides
- **Master 3D Modeler Vision Rules (READ FIRST)**: `.agents/RULES.md`
- Setup & Rust/GitHub Actions check: `.agents/workflows/setup.md`
- Creating a new 3D model from an image: `.agents/workflows/create-model.md`
- Sculta primitives, modifiers & CLI flags: `.agents/skills/sculta-quickref/SKILL.md`
