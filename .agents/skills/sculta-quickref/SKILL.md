---
name: sculta-quickref
description: Quick reference for Sculta primitives, modifiers, materials, and CLI flags in this repo.
---

# Sculta Quick Reference

## Core & Upgraded Primitives
- `box(x, y, z, at=...)`, `cyl(r, h, segs=, axis=, at=...)`, `cone(r_bot, r_top, h, segs=, axis=, at=...)`
- `sphere(r, segs=, rings=, at=...)`, `torus(R, r, segs=, rings=, at=...)`, `pipe(r_out, r_in, h, segs=, axis=)`
- `extrude2d(pts, z0, z1)`, `loft([(z, pts), ...])`, `sweep(profile, path, closed=, scale_end=, twist_deg=)`
- `blade2d(pts, spine_thick, edge_thick, tip_len=0.0)` — Sharp edge + 3D tip-point taper
- `ribbon(pts, width, thick, scale_end=0.75)` — Tapered flat cloth/leather strap
- `wrap_band(rx, ry, width, thick, segs=36)` — Seamless closed band around elliptical cross-sections
- `knurl_cyl(r, h, segs=24, rings=16, depth=..., axis=)` — Watertight diamond-knurled cylinder
- `text3d(text, size=, depth=)` — 3D extruded text

## 3D Chipboard / PCB & Mechanical Primitives
- `pcb_board(w, d, h=0.0016, corner_r=0.003, hole_r=0.0018)` — Rounded PCB with 4 drilled corner mounting holes
- `ic_chip(w, d, h=0.0025, pins_x=6, pins_y=6)` — IC/QFP package with perimeter pin leads
- `pin_header(cols=2, rows=8, pitch=0.00254, h=0.011)` — 2.54mm pitch header shroud + pin array
- `flange(r_out, r_bore, thick=0.012, bolts=6, bolt_r=, bolt_ring=, axis=)` — Pipe/pump/motor flange with drilled bore & bolt circle
- `impeller(r_out, r_hub, h, blades=6, blade_t=, axis=)` — Centrifugal pump / washing-station turbine impeller
- `heatsink(w, d, base_h=0.004, fin_h=0.018, fins=7, fin_t=)` — Machined finned cooling heatsink
- `motor_body(r=0.04, len=0.10, shaft_r=, shaft_len=, fins=10, axis=)` — Ribbed electric motor housing + bell + drive shaft

## Curve & Polygon Helpers
- `curve_poly(pts, iter=2, closed=true)` — Chaikin smooth curve subdivision on 2D polygons
- `fillet_poly(pts, r=0.05, segs=6, closed=true)` — Circular arc corner rounding
- `bezier(pts, segs=24)`, `nurbs(pts, degree=, segs=)`

## Modifiers & Booleans
- Transforms: `move(x,y,z)`, `rot(rx,ry,rz)`, `scale(sx,sy,sz)`, `mirror(axis)`, `array(n, step)`, `radial(n, r, axis)`
- Booleans: `add(other)`, `sub(other)` / `cut(other)`, `mask(other)` / `intersect(other)`
- Deformers & Mesh: `taper(axis=, factor=)`, `bend(axis=, angle=)`, `twist(axis=, angle=)`, `bevel("all", w, segs=3)`, `subsurf(levels=1)`, `smooth(180)`, `wireframe(r=0.006, segs=8)`

## Materials & Procedural Surface Textures
```sculta
mat("hex_steel", color=(0.74,0.77,0.80), metallic=0.88, roughness=0.24,
    emissive=(0,0,0), emissive_strength=1.0,
    pattern="hex", pattern_scale=10.0, pattern_color=(0.2,0.22,0.25), pattern_strength=0.6)
```
Patterns: `"hex"`, `"grid"`, `"brushed"`, `"circuit"`, `"knurl"`, `"noise"` (auto-generates triplanar `TEXCOORD_0` UVs and embeds PNG `baseColorTexture` in `.glb`).
