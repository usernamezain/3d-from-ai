use crate::scene::{AnimClip, CpuMaterial, CpuPrimitive, CpuTexture, LoadedScene, SceneNode};
use crate::viewport::{OrbitCamera, RenderLightSettings};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTexture {
    pub width: u32,
    pub height: u32,
    pub png_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectViewportSettings {
    pub bg_preset: String,
    pub bg_color: [f32; 3],
    pub show_grid: bool,
    pub show_floor: bool,
    pub show_shadows: bool,
    pub snap_enabled: bool,
    pub snap_move: f32,
    pub snap_rot: f32,
    pub snap_scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: u32,
    pub name: String,
    pub source_path: String,
    pub nodes: Vec<SceneNode>,
    pub roots: Vec<usize>,
    pub meshes: Vec<Vec<CpuPrimitive>>,
    pub materials: Vec<CpuMaterial>,
    pub textures: Vec<SavedTexture>,
    pub animations: Vec<AnimClip>,
    pub camera: OrbitCamera,
    pub light: RenderLightSettings,
    pub viewport: ProjectViewportSettings,
}

pub fn save_project(
    path: &Path,
    scene: &LoadedScene,
    camera: &OrbitCamera,
    light: &RenderLightSettings,
    viewport: ProjectViewportSettings,
) -> Result<(), String> {
    let textures: Vec<SavedTexture> = scene
        .textures
        .iter()
        .map(|t| {
            let mut png_bytes = Vec::new();
            if let Some(buf) = image::RgbaImage::from_raw(t.width, t.height, t.rgba.clone()) {
                let mut cur = std::io::Cursor::new(&mut png_bytes);
                let _ = image::DynamicImage::ImageRgba8(buf)
                    .write_to(&mut cur, image::ImageFormat::Png);
            }
            SavedTexture {
                width: t.width,
                height: t.height,
                png_bytes,
            }
        })
        .collect();

    let proj = ProjectFile {
        version: 1,
        name: scene.name.clone(),
        source_path: scene.path.clone(),
        nodes: scene.nodes.clone(),
        roots: scene.roots.clone(),
        meshes: scene.meshes.clone(),
        materials: scene.materials.clone(),
        textures,
        animations: scene.animations.clone(),
        camera: *camera,
        light: *light,
        viewport,
    };

    let json = serde_json::to_string_pretty(&proj).map_err(|e| format!("Encode failed: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("Write failed: {e}"))
}

pub fn load_project(
    path: &Path,
) -> Result<(LoadedScene, OrbitCamera, RenderLightSettings, ProjectViewportSettings), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Read failed: {e}"))?;
    let proj: ProjectFile =
        serde_json::from_str(&text).map_err(|e| format!("Invalid .mbproj: {e}"))?;

    let textures: Vec<CpuTexture> = proj
        .textures
        .into_iter()
        .map(|st| {
            if let Ok(img) = image::load_from_memory(&st.png_bytes) {
                let rgba = img.to_rgba8();
                CpuTexture {
                    width: rgba.width(),
                    height: rgba.height(),
                    rgba: rgba.into_raw(),
                }
            } else {
                CpuTexture {
                    width: 1,
                    height: 1,
                    rgba: vec![255, 255, 255, 255],
                }
            }
        })
        .collect();

    let mut sc = LoadedScene {
        name: proj.name,
        path: proj.source_path,
        nodes: proj.nodes,
        roots: proj.roots,
        meshes: proj.meshes,
        materials: proj.materials,
        textures,
        animations: proj.animations,
        bounds_min: Vec3::ZERO,
        bounds_max: Vec3::ZERO,
        dirty_gpu: true,
    };
    sc.update_world_matrices();
    sc.recompute_bounds();
    Ok((sc, proj.camera, proj.light, proj.viewport))
}
