![MiniBlender + Sculta Studio Poster](assets/poster.jpg)

# MiniBlender + Sculta — AI-Driven 3D CAD & Model Studio

A lightweight, self-contained 3D modeling and viewing workspace combining:
- **MiniBlender** (`mini-blender/`) — A fast, lightweight Rust 3D viewport & scene editor (Edit / View / Render modes, gizmos, layers, materials, 3D text, keyframe animation timeline, and `.glb`/`.obj` import/export).
- **Sculta** (`working-area/forma/`) — An upgraded parametric polyhedral CSG & CAD blueprint engine (`sculta-core`, `sculta-lang`, `sculta-cli`) that builds 100% watertight, manifold 3D models from concise scripts.

---

## Project Structure

```text
.
├── .agents/                    # AI Agent guides, workflows & Sculta quickref shortcuts
├── .github/workflows/          # GitHub Actions CI build (Windows & Linux binaries)
├── assets/                     # Repository poster & visual branding assets
├── mini-blender/               # Rust MiniBlender desktop application source
├── working-area/
│   ├── forma/                  # Upgraded Sculta CAD/CSG engine (Rust workspace)
│   └── scripts/                # Parametric .sculta model scripts
├── output models/              # Generated .glb, .obj, previews, and SVG blueprints
├── mini blender models/        # Saved MiniBlender project scenes
├── images/                     # Reference orthographic & concept images
├── showcase/                   # Web showcase gallery
├── library.json                # MiniBlender model library index
├── mini-blender-config.json    # MiniBlender configuration
├── AGENTS.md                   # Universal AI agent entry-point & 50-yr sculptor rules
└── README.md                   # This documentation & Master AI Setup Prompt
```

---

## Honest Capabilities: What This Repo CAN & CANNOT Generate

### What It CAN Generate Well
- **Hard-Surface & Mechanical Props**: Sci-fi weapons, tactical blades (`blade2d` with razor edge & 3D tip taper), gadgets, macro pads, robotics, gears, pipes, brackets, vents, and assemblies with real drilled CSG holes (`sub`), linear/radial arrays, and beveled edges (`bevel(..., segs=3)`).
- **Clean Boxy & Modular Architecture**: Stylized houses, cabins, pavilions, lanterns, props, furniture, and clean geometric / cube-phase structures.
- **Procedural Surface Textures Without Extra Polygons**: `mat(..., pattern="hex" | "grid" | "brushed" | "circuit" | "knurl" | "noise")` bakes tileable 256×256 PNG `baseColorTexture` maps with automatic triplanar UVs directly into `.glb` exports.
- **CAD Blueprints & Multi-Format Exports**:
  - Watertight (`WT=ok NM=0 B=0`) `.glb`, `.obj`, `.stl`, `.3mf`, and `.step` exports
  - Quad-view `_preview.png` renders (with emissive glow support)
  - `detailed-blueprint.svg` (1800×1350 hairline CAD sheet with 6 zoomed tiny-part callouts)
  - Per-part `blueprint_svg/` directories (`00_full_assembly.svg` + `01_...svg` per part)

### What It CANNOT Generate Well (Honest Limitations)
- **Human Bodies & Organic Human Anatomy**: **Cannot** generate realistic human faces, musculature, hands/fingers with organic skinning, or lifelike human/creature anatomy. Using CSG primitives, lofts, and `subsurf` produces stylized blockout/mannequin approximations at best, not ZBrush/Blender-level organic characters.
- **Skeletal Rigging & Bone Skinning**: Sculta outputs static watertight meshes; MiniBlender supports object-level keyframe animation (position, rotation, scale, color), not skeletal bone rigs or IK.
- **Soft Simulation & Sculpting**: No dynamic cloth simulation, hair strands/cards, fluid meshing, or freeform digital clay sculpting.

---

## Feature Status & Known Gaps

| Capability | Status | Notes |
|---|---|---|
| Watertight CSG (`add`, `sub`, `mask`/`intersect`) | Working | Certified manifoldness checks (`WT=ok NM=0`) |
| Sharp blades & cloth bands (`blade2d`, `wrap_band`, `ribbon`) | Working | Supports edge taper + 3D `tip_len` point taper |
| Curves & edge cages (`curve_poly`, `fillet_poly`, `wireframe`) | Working | Smooth 2D edge curves & CSG-unioned 3D edge cages |
| Diamond-knurl grips (`knurl_cyl`) | Working | Watertight diamond-weave cylindrical grips |
| 3D Chipboards & Electronics (`pcb_board`, `ic_chip`, `pin_header`) | Working | Rounded PCBs with mounting holes, QFP IC packages & 2.54mm pin headers |
| 3D Mechanical Assemblies (`flange`, `impeller`, `heatsink`, `motor_body`) | Working | Pumps, motors, washing stations, flanges, fins & shafts (`WT=ok NM=0`) |
| Emissive PBR materials (`emissive`, `emissive_strength`) | Working | Rendered in `.glb` and `_preview.png` |
| Procedural surface textures (`mat(..., pattern=...)`) | Working | Baked into `.glb` `baseColorTexture`; software PNG preview shows flat base color |
| Detailed & per-part CAD blueprints (`--draw-detailed`, `--draw-parts`) | Working | Generates `detailed-blueprint.svg` + `blueprint_svg/` |
| Multi-segment rounded bevels (`bevel("all", w, segs=3)`) | Working | Default `segs=1` (flat chamfer); pass `segs=3..4` for Blender-like round bevels |
| Skeletal rigging / bone animation | Missing | Object-level transforms only in MiniBlender |
| Freeform organic human anatomy sculpting | Missing | Use Blender/ZBrush for organic character sculpting |

---

## Usage

### 1. Generate a 3D Model & Blueprints with Sculta
```powershell
# Export GLB, OBJ, quad-view PNG preview, normal blueprint, detailed blueprint, and per-part SVGs
.\working-area\forma\target\release\sculta.exe eval --scene `
  --out "output models\my_model\my_model.glb" `
  --out "output models\my_model\my_model.obj" `
  --render "output models\my_model\my_model_preview.png" `
  --draw "output models\my_model\my_model_blueprint.svg" `
  --draw-detailed "output models\my_model\detailed-blueprint.svg" `
  --draw-parts "output models\my_model\blueprint_svg" `
  "working-area\scripts\my_model.sculta"
```

### 2. View, Edit & Animate in MiniBlender
```powershell
.\mini-blender\target\release\mini-blender.exe
```
- **Modes**: Switch between **View**, **Edit**, and **Render** (built-in lighting & shaders).
- **Tools**: Move/Rotate/Scale gizmos, group lock/unlock, reset pivot, 3D text editing, keyframe animation timeline (transforms & color), and `.glb`/`.obj` import & export.

---

## Credits & Upstream Attribution

This project builds openly and respectfully on the work of the open-source community. We explicitly credit the original authors whose foundations made this studio possible:

- **Sculta / Forma (`wrong-nebula`)** — [github.com/wrong-nebula/sculta](https://github.com/wrong-nebula/sculta) (and `wrong-nebula/forma`):
  - **What came from upstream**: The core polyhedral CSG kernel (`sculta-core`), `.sculta` language parser (`sculta-lang`), CLI (`sculta-cli`), watertightness/manifoldness invariants, software PNG renderer, and `.glb`/`.obj`/`.stl`/`.3mf`/`.step` exporters.
  - **Custom upgrades built on top in this repo**:
    - Tapered blade & cloth primitives: `blade2d` (with 3D `tip_len`), `ribbon`, `wrap_band`, and `knurl_cyl`.
    - Curve & edge tools: `curve_poly`, `fillet_poly`, `wireframe`, `mask`, and direct `taper`/`bend`/`twist` aliases.
    - Blueprint & CAD enhancements: two-weight CAD ink lines, `--draw-parts` (`00_full_assembly.svg` + per-part SVGs), and `--draw-detailed` (`detailed-blueprint.svg` with zoomed tiny-part callouts).
    - Procedural surface textures: `mat(..., pattern="hex"|"grid"|"brushed"|"circuit"|"knurl"|"noise")` with automatic triplanar UV generation.
- **MiniBlender (`mini-blender/`)**: Built from scratch in Rust using open-source Rust crates (`eframe`/`egui`, `glow`, `gltf`, `rfd`, `serde`) inspired by Blender's viewport workflow.

---

## Master AI Agent Setup & Onboarding Prompt

Copy and paste this **Master Prompt** into any AI coding agent (Antigravity, Claude Code, Cursor, Codex, etc.) on a fresh machine. The agent will autonomously clone, configure, build, verify, and guide you with zero unnecessary questions:

```text
You are setting up and operating the **MiniBlender + Sculta 3D Studio** repository (`https://github.com/usernamezain/3d-from-ai.git`). Execute everything autonomously without asking unnecessary questions:

1. **Repository Sync**:
   - If you are not already inside the repo root, run:
     `git clone https://github.com/usernamezain/3d-from-ai.git` and enter `3d-from-ai/`.
   - If already inside, run `git pull origin main`.

2. **Load Agent Instructions**:
   - Immediately read `AGENTS.md`, `.agents/RULES.md`, `.agents/README.md`, `.agents/workflows/setup.md`, and `.agents/skills/sculta-quickref/SKILL.md` so you adopt the 50-year master 3D modeler visual-spatial rules and know every exact shortcut path, build flag, and modeling rule in this workspace.

3. **Environment & Rust/Cargo Check**:
   - Check `rustc --version` and `cargo --version`.
   - **If Rust/Cargo is NOT installed**, STOP and ask me this single decision question:
     > "Rust/Cargo is not installed on this system.
     > - **Option A — Install Rust locally (`rustup`)**: Requires ~2.0–2.5 GB of free disk space (toolchain + Cargo build cache) and 4 GB+ RAM recommended.
     > - **Option B — Proceed with GitHub Actions**: Use `.github/workflows/build.yml` to build `sculta` and `mini-blender` in the cloud with zero local disk/RAM build overhead.
     > Do we have to install Rust locally, or do we need to proceed in GitHub Actions?"
   - Wait for my answer:
     - If **Option A**: install `rustup` and proceed to Step 4.
     - If **Option B**: trigger/inspect `.github/workflows/build.yml` on GitHub Actions (`gh workflow run build.yml` if `gh` is available, or guide me to the Actions tab to download the `sculta-*` and `mini-blender-*` artifacts).

4. **Autonomous Build & Verification** (when Rust is ready):
   - Detect OS & toolchains (`rustup toolchain list`):
     - Build **Sculta CLI** in `working-area/forma`: use `cargo +stable-x86_64-pc-windows-gnullvm build --release -p sculta-cli` if that toolchain is installed on Windows, otherwise `cargo build --release -p sculta-cli`.
     - Build **MiniBlender** in `mini-blender`: run `cargo build --release`.
   - Verify both `working-area/forma/target/release/sculta(.exe)` and `mini-blender/target/release/mini-blender(.exe)` exist and run cleanly.

5. **Final Onboarding Report**:
   - Give me exact clickable/copyable paths and commands for:
     - Launching **MiniBlender**
     - Running **Sculta** to export `.glb`, `.obj`, `_preview.png`, `detailed-blueprint.svg`, and `blueprint_svg/`
     - Where `working-area/scripts/`, `images/`, `output models/`, and `mini blender models/` live
   - Explain clearly and honestly:
     - **What we CAN generate well**: Hard-surface props, sci-fi weapons, mechanical assemblies, boxy/modular architecture & houses, watertight CSG parts, procedural surface textures (`mat(..., pattern=...)`), and multi-part CAD blueprints.
     - **What we CANNOT generate well**: Realistic human bodies, human faces, organic human anatomy, skeletal bone rigging/IK, and soft cloth/hair physics.
   - Ask what 3D model or image I want to build first!
```
