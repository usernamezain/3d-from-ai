# Materials and Shaders

## Principled BSDF Shader Tab

Select any mesh part and open the **Shader** tab (`PropTab::Material`) in **Edit Mode** to tune:
- **Base Color & Alpha** (plus **`🎨 Key @ {time}s`** to animate color over time)
- **Metallic** (`0.0..1.0`) & **Roughness** (`0.05..1.0`)
- **Specular**, **Clearcoat**, **Rim / Fresnel**, and **Reflection Boost**
- **Emission Color & Emit Strength** (`0.0..4.0`) for glowing eyes, screens, and lanterns
- **Quick Material Presets:** `Plastic`, `Steel`, `Gold`, `Glass`, `Emissive`, etc.
- **Custom Shaders (`custom_shaders.json`):** Save named shader presets for reuse across models, or export individual `.shader.json` files.

---

## Hand-Drawn Toon / Sketch Shading Mode (`✏ Sketch`)

Select **`✏ Sketch`** in the top shading bar to render any `.glb` / 3D model in an illustrated, hand-drawn style without needing external texture maps:
1. **Inverted-Hull Ink Outline Pass:** Extrudes back-faces along vertex normals (`CULL_FACE FRONT`) to draw a crisp dark charcoal silhouette around every mesh part.
2. **3-Band Cel / Toon Quantization:** Steps diffuse lighting into three flat value bands (lit, midtone, and cool shadow tint).
3. **Procedural Painted Grain & Shadow Hatching:** Applies subtle screen-space paper/brush grain across surfaces, diagonal pen-hatching lines inside shadow bands, and a dark Fresnel ink rim on grazing angles.

---

## Multi-Light Rig & Studio Environment (`Render` Tab)

- **Key Sun Light:** Azimuth, Elevation, Power, and RGB Color.
- **Fill Light:** Secondary directional fill with independent angle, power, and color.
- **Rim Backlight:** Edge-highlighting backlight for crisp silhouettes.
- **2 Movable Point Lights:** Toggleable local lights with X/Y/Z position, color, power, and falloff range.
- **Lighting Presets:** `Studio`, `Golden Hour`, `Moonlight`.
- **Studio Floor & Soft Shadow:** Toggleable ground plane at the scene base with soft radial contact shadow.
- **Sky Presets:** `Studio Dark`, `Warm Sunset`, `Cool Studio`, `Blueprint`, `Light Clay`, and `Transparent`.
