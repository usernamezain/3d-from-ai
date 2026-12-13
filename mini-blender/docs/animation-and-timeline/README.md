# Animation and Timeline

## Keyframing System

Mini-Blender supports three types of keyframes inside an `AnimClip`:

1. **Transform Keyframes (`I` or `◆ +Key (I)`):**
   - Records the selected part's Location, Rotation, and Scale at the current timeline scrubber time (`anim_time`).
   - Supports clicking **`◆{time}`** diamond buttons on the Timeline to jump directly to any keyframe, or **`✕ Del Key`** to remove the nearest keyframe.
2. **Color & Material Keyframes (`🎨 Key @ {time}s` in Shader tab or `🎨 +Mat` / `🎨 +Color` on Timeline):**
   - Records **Base Color, Alpha, Emission Color, Emission Strength, Metallic, and Roughness** for the selected part's material.
   - Smoothly interpolates colors and glow intensity during playback.
3. **Camera Keyframes (`📷 +Cam` + `CamAnim` toggle):**
   - Records camera `target`, `yaw`, `pitch`, `distance`, and `fov_deg` for automated flythroughs and turntable shots.

---

## Playback Controls

- **Play / Pause (`Space`)**
- **Duration (`Dur`) & Speed (`Spd`):** Adjust clip length (`0.5s..30s`) and playback multiplier (`0.1x..4.0x`).
- **Interpolation (`Smooth`):** Toggle between **Smoothstep** (eased in/out) and **Linear** interpolation.
- **Playback Modes:** Click the mode button to cycle:
  - **`🔁 Loop`** — Repeats continuously from start to end.
  - **`➡ Once`** — Plays once and stops at the end.
  - **`↔ Bounce` (`PingPong`)** — Plays forward then backward smoothly.

---

## Toggleable Bottom Keyframe Editor (`📊 Keyframes`)

Click **`📊 Keyframes`** on the bottom Timeline bar to show or hide the resizable **Keyframe Editor (Dope Sheet & Properties)** panel:
- Filter tracks by **`All`**, **`Transforms`**, **`Colors / Materials`**, or **`Camera`**.
- Hand-edit every keyframe's exact **time (`t`)**, **Position X/Y/Z**, **Rotation X/Y/Z°**, **Scale X/Y/Z**, **Base Color**, **Emission**, **Metallic/Roughness**, or **Camera** parameters live.
- Jump to (`▶`) or delete (`🗑`) any individual keyframe in one click.
