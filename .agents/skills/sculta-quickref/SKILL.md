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
