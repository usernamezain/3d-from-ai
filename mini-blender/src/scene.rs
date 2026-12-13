use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderPreset {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub specular: f32,
    pub clearcoat: f32,
    pub rim_strength: f32,
    pub reflect_boost: f32,
    pub emissive: [f32; 3],
    pub emissive_strength: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuPrimitive {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub material_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct CpuTexture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuMaterial {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub specular: f32,
    pub clearcoat: f32,
    pub rim_strength: f32,
    pub reflect_boost: f32,
    pub emissive: [f32; 3],
    pub emissive_strength: f32,
    pub texture_idx: Option<usize>,
    pub double_sided: bool,
}

impl CpuMaterial {
    pub fn to_preset(&self, name: &str) -> ShaderPreset {
        ShaderPreset {
            name: name.to_string(),
            base_color: self.base_color,
            metallic: self.metallic,
            roughness: self.roughness,
            specular: self.specular,
            clearcoat: self.clearcoat,
            rim_strength: self.rim_strength,
            reflect_boost: self.reflect_boost,
            emissive: self.emissive,
            emissive_strength: self.emissive_strength,
        }
    }

    pub fn apply_preset(&mut self, p: &ShaderPreset) {
        self.base_color = p.base_color;
        self.metallic = p.metallic;
        self.roughness = p.roughness;
        self.specular = p.specular;
        self.clearcoat = p.clearcoat;
        self.rim_strength = p.rim_strength;
        self.reflect_boost = p.reflect_boost;
        self.emissive = p.emissive;
        self.emissive_strength = p.emissive_strength;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Text3DProps {
    pub text: String,
    pub size: f32,
    pub depth: f32,
    pub letter_spacing: f32,
    pub bold: f32,
    pub align: u8, // 0=Left, 1=Center, 2=Right
}

impl Default for Text3DProps {
    fn default() -> Self {
        Self {
            text: "HELLO".into(),
            size: 0.8,
            depth: 0.18,
            letter_spacing: 1.15,
            bold: 1.0,
            align: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneNode {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub base_translation: Vec3,
    pub base_rotation: Quat,
    pub base_scale: Vec3,
    pub user_translation: Vec3,
    pub user_rotation: Quat,
    pub user_scale: Vec3,
    pub pivot: Vec3,
    pub anim_translation: Option<Vec3>,
    pub anim_rotation: Option<Quat>,
    pub anim_scale: Option<Vec3>,
    pub mesh_idx: Option<usize>,
    pub text_props: Option<Text3DProps>,
    pub visible: bool,
    pub deleted: bool,
    pub expanded: bool,
    pub world_matrix: Mat4,
}

impl SceneNode {
    pub fn local_matrix(&self) -> Mat4 {
        let t = self.anim_translation.unwrap_or(self.base_translation);
        let r = self.anim_rotation.unwrap_or(self.base_rotation);
        let s = self.anim_scale.unwrap_or(self.base_scale);
        let base_mat = Mat4::from_scale_rotation_translation(s, r, t);
        let p = self.pivot;
        let user_mat = Mat4::from_translation(self.user_translation + p)
            * Mat4::from_quat(self.user_rotation)
            * Mat4::from_scale(self.user_scale)
            * Mat4::from_translation(-p);
        user_mat * base_mat
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayMode {
    Loop,
    Once,
    PingPong,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraKeyframe {
    pub time: f32,
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_deg: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatKeyframeChannel {
    pub mat_idx: usize,
    pub times: Vec<f32>,
    pub base_colors: Vec<[f32; 4]>,
    pub emissives: Vec<[f32; 3]>,
    pub emissive_strengths: Vec<f32>,
    pub metallic: Vec<f32>,
    pub roughness: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChannelValues {
    Translations(Vec<Vec3>),
    Rotations(Vec<Quat>),
    Scales(Vec<Vec3>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimChannel {
    pub node_idx: usize,
    pub times: Vec<f32>,
    pub values: ChannelValues,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimClip {
    pub name: String,
    pub duration: f32,
    pub smoothstep: bool,
    pub play_mode: PlayMode,
    pub channels: Vec<AnimChannel>,
    pub camera_keys: Vec<CameraKeyframe>,
    pub material_keys: Vec<MatKeyframeChannel>,
}

pub struct LoadedScene {
    pub name: String,
    pub path: String,
    pub nodes: Vec<SceneNode>,
    pub roots: Vec<usize>,
    pub meshes: Vec<Vec<CpuPrimitive>>,
    pub materials: Vec<CpuMaterial>,
    pub textures: Vec<CpuTexture>,
    pub animations: Vec<AnimClip>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub dirty_gpu: bool,
}

impl LoadedScene {
    pub fn load_gltf(path: &Path) -> Result<Self, String> {
        let (doc, buffers, images) =
            gltf::import(path).map_err(|e| format!("Failed to load glTF: {e}"))?;

        let textures: Vec<CpuTexture> = images
            .into_iter()
            .map(|img| {
                let rgba = match img.format {
                    gltf::image::Format::R8G8B8A8 => img.pixels,
                    gltf::image::Format::R8G8B8 => img
                        .pixels
                        .chunks_exact(3)
                        .flat_map(|c| [c[0], c[1], c[2], 255])
                        .collect(),
                    gltf::image::Format::R8G8 => img
                        .pixels
                        .chunks_exact(2)
                        .flat_map(|c| [c[0], c[1], 0, 255])
                        .collect(),
                    gltf::image::Format::R8 => img
                        .pixels
                        .iter()
                        .flat_map(|&g| [g, g, g, 255])
                        .collect(),
                    _ => vec![255; (img.width * img.height * 4) as usize],
                };
                CpuTexture {
                    width: img.width,
                    height: img.height,
                    rgba,
                }
            })
            .collect();

        let materials: Vec<CpuMaterial> = doc
            .materials()
            .map(|m| {
                let pbr = m.pbr_metallic_roughness();
                let tex_idx = pbr.base_color_texture().map(|t| t.texture().source().index());
                CpuMaterial {
                    name: m.name().unwrap_or("Material").to_string(),
                    base_color: pbr.base_color_factor(),
                    metallic: pbr.metallic_factor(),
                    roughness: pbr.roughness_factor(),
                    specular: 0.5,
                    clearcoat: 0.0,
                    rim_strength: 0.0,
                    reflect_boost: 0.25,
                    emissive: m.emissive_factor(),
                    emissive_strength: 1.0,
                    texture_idx: tex_idx,
                    double_sided: m.double_sided(),
                }
            })
            .collect();

        let mut meshes = Vec::new();
        for mesh in doc.meshes() {
            let mut prims = Vec::new();
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| Some(&buffers[b.index()]));
                let positions: Vec<[f32; 3]> = reader
                    .read_positions()
                    .map(|it| it.map(|p| [p[0], -p[2], p[1]]).collect())
                    .unwrap_or_default();
                if positions.is_empty() {
                    continue;
                }
                let uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|it| it.into_f32().collect())
                    .unwrap_or_else(|| vec![[0.0, 0.0]; positions.len()]);
                let indices: Vec<u32> = reader
                    .read_indices()
                    .map(|it| it.into_u32().collect())
                    .unwrap_or_else(|| (0..positions.len() as u32).collect());
                let normals: Vec<[f32; 3]> = reader
                    .read_normals()
                    .map(|it| it.map(|n| [n[0], -n[2], n[1]]).collect())
                    .unwrap_or_else(|| compute_flat_normals(&positions, &indices));

                prims.push(CpuPrimitive {
                    positions,
                    normals,
                    uvs,
                    indices,
                    material_idx: prim.material().index(),
                });
            }
            meshes.push(prims);
        }

        let node_count = doc.nodes().len();
        let mut nodes = vec![
            SceneNode {
                name: String::new(),
                parent: None,
                children: Vec::new(),
                base_translation: Vec3::ZERO,
                base_rotation: Quat::IDENTITY,
                base_scale: Vec3::ONE,
                user_translation: Vec3::ZERO,
                user_rotation: Quat::IDENTITY,
                user_scale: Vec3::ONE,
                pivot: Vec3::ZERO,
                anim_translation: None,
                anim_rotation: None,
                anim_scale: None,
                mesh_idx: None,
                text_props: None,
                visible: true,
                deleted: false,
                expanded: true,
                world_matrix: Mat4::IDENTITY,
            };
            node_count
        ];

        let q_yup_to_zup = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let mut gltf_idx_to_vec = HashMap::new();
        for (i, n) in doc.nodes().enumerate() {
            gltf_idx_to_vec.insert(n.index(), i);
            let (t, r, s) = n.transform().decomposed();
            nodes[i].name = n
                .name()
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("Part_{i}"));
            nodes[i].base_translation = Vec3::new(t[0], -t[2], t[1]);
            let rq = Quat::from_xyzw(r[0], r[1], r[2], r[3]);
            nodes[i].base_rotation = (q_yup_to_zup * rq * q_yup_to_zup.inverse()).normalize();
            nodes[i].base_scale = Vec3::new(s[0], s[2], s[1]);
            nodes[i].mesh_idx = n.mesh().map(|m| m.index());
        }

        for (i, n) in doc.nodes().enumerate() {
            for child in n.children() {
                if let Some(&ci) = gltf_idx_to_vec.get(&child.index()) {
                    nodes[i].children.push(ci);
                    nodes[ci].parent = Some(i);
                }
            }
        }

        let roots: Vec<usize> = (0..node_count)
            .filter(|&i| nodes[i].parent.is_none())
            .collect();

        // Wrap top-level nodes under a single named Model Group node for clean Group Selection
        let group_name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Model".into());
        let group_idx = nodes.len();
        for &r in &roots {
            nodes[r].parent = Some(group_idx);
        }
        nodes.push(SceneNode {
            name: group_name.clone(),
            parent: None,
            children: roots,
            base_translation: Vec3::ZERO,
            base_rotation: Quat::IDENTITY,
            base_scale: Vec3::ONE,
            user_translation: Vec3::ZERO,
            user_rotation: Quat::IDENTITY,
            user_scale: Vec3::ONE,
            pivot: Vec3::ZERO,
            anim_translation: None,
            anim_rotation: None,
            anim_scale: None,
            mesh_idx: None,
            text_props: None,
            visible: true,
            deleted: false,
            expanded: true,
            world_matrix: Mat4::IDENTITY,
        });
        let roots = vec![group_idx];

        let mut animations = Vec::new();
        for anim in doc.animations() {
            let mut channels = Vec::new();
            let mut max_t = 0.0f32;
            for ch in anim.channels() {
                let Some(&node_idx) = gltf_idx_to_vec.get(&ch.target().node().index()) else {
                    continue;
                };
                let reader = ch.reader(|b| Some(&buffers[b.index()]));
                let times: Vec<f32> = reader.read_inputs().map(|it| it.collect()).unwrap_or_default();
                if let Some(&last) = times.last() {
                    max_t = max_t.max(last);
                }
                let Some(outputs) = reader.read_outputs() else {
                    continue;
                };
                let values = match outputs {
                    gltf::animation::util::ReadOutputs::Translations(it) => {
                        ChannelValues::Translations(
                            it.map(|v| Vec3::new(v[0], -v[2], v[1])).collect(),
                        )
                    }
                    gltf::animation::util::ReadOutputs::Rotations(it) => {
                        ChannelValues::Rotations(
                            it.into_f32()
                                .map(|r| {
                                    let rq = Quat::from_xyzw(r[0], r[1], r[2], r[3]).normalize();
                                    (q_yup_to_zup * rq * q_yup_to_zup.inverse()).normalize()
                                })
                                .collect(),
                        )
                    }
                    gltf::animation::util::ReadOutputs::Scales(it) => {
                        ChannelValues::Scales(it.map(|s| Vec3::new(s[0], s[2], s[1])).collect())
                    }
                    _ => continue,
                };
                channels.push(AnimChannel {
                    node_idx,
                    times,
                    values,
                });
            }
            if !channels.is_empty() {
                animations.push(AnimClip {
                    name: anim.name().unwrap_or("Animation").to_string(),
                    duration: max_t.max(0.01),
                    smoothstep: false,
                    play_mode: PlayMode::Loop,
                    channels,
                    camera_keys: Vec::new(),
                    material_keys: Vec::new(),
                });
            }
        }

        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Scene".into());

        let mut scene = Self {
            name,
            path: path.to_string_lossy().to_string(),
            nodes,
            roots,
            meshes,
            materials,
            textures,
            animations,
            bounds_min: Vec3::splat(-1.0),
            bounds_max: Vec3::splat(1.0),
            dirty_gpu: true,
        };
        scene.update_world_matrices();
        scene.recompute_bounds();
        scene.init_pivots_to_centers();
        Ok(scene)
    }

    pub fn init_pivots_to_centers(&mut self) {
        for i in 0..self.nodes.len() {
            self.set_pivot_to_center(i);
        }
    }

    pub fn set_pivot_to_center(&mut self, idx: usize) {
        if let Some((min_v, max_v)) = self.subtree_bounds(idx) {
            let world_center = (min_v + max_v) * 0.5;
            let parent_mat = self.nodes[idx]
                .parent
                .map(|p| self.nodes[p].world_matrix)
                .unwrap_or(Mat4::IDENTITY);
            let local_center = parent_mat.inverse().transform_point3(world_center);
            // Adjust user_translation so changing pivot doesn't jump the mesh
            let old_world = self.nodes[idx].world_matrix;
            self.nodes[idx].pivot = local_center - self.nodes[idx].user_translation;
            self.update_world_matrices();
            let new_world = self.nodes[idx].world_matrix;
            let delta_w = old_world.w_axis.truncate() - new_world.w_axis.truncate();
            let delta_local = parent_mat.inverse().transform_vector3(delta_w);
            self.nodes[idx].user_translation += delta_local;
            self.update_world_matrices();
        }
    }

    pub fn reset_pivot_to_origin(&mut self, idx: usize) {
        if idx >= self.nodes.len() {
            return;
        }
        let parent_mat = self.nodes[idx]
            .parent
            .map(|p| self.nodes[p].world_matrix)
            .unwrap_or(Mat4::IDENTITY);
        let old_world = self.nodes[idx].world_matrix;
        self.nodes[idx].pivot = Vec3::ZERO;
        self.update_world_matrices();
        let new_world = self.nodes[idx].world_matrix;
        let delta_w = old_world.w_axis.truncate() - new_world.w_axis.truncate();
        let delta_local = parent_mat.inverse().transform_vector3(delta_w);
        self.nodes[idx].user_translation += delta_local;
        self.update_world_matrices();
    }

    pub fn append_gltf(&mut self, path: &Path) -> Result<usize, String> {
        let mut other = Self::load_gltf(path)?;
        let node_off = self.nodes.len();
        let mesh_off = self.meshes.len();
        let mat_off = self.materials.len();
        let tex_off = self.textures.len();

        for tex in other.textures.drain(..) {
            self.textures.push(tex);
        }
        for mut mat in other.materials.drain(..) {
            mat.texture_idx = mat.texture_idx.map(|i| i + tex_off);
            self.materials.push(mat);
        }
        for mut mesh_prims in other.meshes.drain(..) {
            for p in &mut mesh_prims {
                p.material_idx = p.material_idx.map(|i| i + mat_off);
            }
            self.meshes.push(mesh_prims);
        }
        for mut n in other.nodes.drain(..) {
            n.parent = n.parent.map(|p| p + node_off);
            n.children = n.children.into_iter().map(|c| c + node_off).collect();
            n.mesh_idx = n.mesh_idx.map(|m| m + mesh_off);
            self.nodes.push(n);
        }
        let new_root = other.roots[0] + node_off;
        // Offset newly appended model slightly along +X so it doesn't sit right on top of existing one
        let offset_x = (self.bounds_max.x - self.bounds_min.x).max(1.5) * 0.65;
        self.nodes[new_root].user_translation.x += offset_x;
        self.roots.push(new_root);

        for mut clip in other.animations.drain(..) {
            for ch in &mut clip.channels {
                ch.node_idx += node_off;
            }
            self.animations.push(clip);
        }

        self.update_world_matrices();
        self.recompute_bounds();
        for i in node_off..self.nodes.len() {
            self.set_pivot_to_center(i);
        }
        self.dirty_gpu = true;
        Ok(new_root)
    }

    pub fn root_group_of(&self, mut idx: usize) -> usize {
        while let Some(p) = self.nodes.get(idx).and_then(|n| n.parent) {
            idx = p;
        }
        idx
    }

    pub fn pick_node(&self, ray_origin: Vec3, ray_dir: Vec3) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (ni, node) in self.nodes.iter().enumerate() {
            if !node.visible || node.deleted {
                continue;
            }
            let Some(mi) = node.mesh_idx else { continue };
            let inv = node.world_matrix.inverse();
            let ro = inv.transform_point3(ray_origin);
            let rd = inv.transform_vector3(ray_dir).normalize_or_zero();
            if rd.length_squared() < 1e-6 {
                continue;
            }
            for prim in &self.meshes[mi] {
                for tri in prim.indices.chunks_exact(3) {
                    let v0 = Vec3::from(prim.positions[tri[0] as usize]);
                    let v1 = Vec3::from(prim.positions[tri[1] as usize]);
                    let v2 = Vec3::from(prim.positions[tri[2] as usize]);
                    if let Some(t_local) = ray_triangle(ro, rd, v0, v1, v2) {
                        let hit_world = node.world_matrix.transform_point3(ro + rd * t_local);
                        let dist = (hit_world - ray_origin).length();
                        if best.map(|(_, bd)| dist < bd).unwrap_or(true) {
                            best = Some((ni, dist));
                        }
                    }
                }
            }
        }
        best.map(|(ni, _)| ni)
    }

    pub fn apply_animation(&mut self, clip_idx: usize, time: f32) {
        for n in &mut self.nodes {
            n.anim_translation = None;
            n.anim_rotation = None;
            n.anim_scale = None;
        }
        let Some(clip) = self.animations.get(clip_idx) else {
            self.update_world_matrices();
            return;
        };
        let t = time.rem_euclid(clip.duration);
        let smooth = clip.smoothstep;
        for ch in &clip.channels {
            if ch.times.is_empty() || ch.node_idx >= self.nodes.len() {
                continue;
            }
            let (i0, i1, raw_alpha) = find_keyframe(&ch.times, t);
            let alpha = if smooth {
                raw_alpha * raw_alpha * (3.0 - 2.0 * raw_alpha)
            } else {
                raw_alpha
            };
            let node = &mut self.nodes[ch.node_idx];
            match &ch.values {
                ChannelValues::Translations(v) if i1 < v.len() => {
                    node.anim_translation = Some(v[i0].lerp(v[i1], alpha));
                }
                ChannelValues::Rotations(v) if i1 < v.len() => {
                    node.anim_rotation = Some(v[i0].slerp(v[i1], alpha));
                }
                ChannelValues::Scales(v) if i1 < v.len() => {
                    node.anim_scale = Some(v[i0].lerp(v[i1], alpha));
                }
                _ => {}
            }
        }
        for mk in &clip.material_keys {
            if mk.times.is_empty() || mk.mat_idx >= self.materials.len() {
                continue;
            }
            let (i0, i1, raw_alpha) = find_keyframe(&mk.times, t);
            let alpha = if smooth {
                raw_alpha * raw_alpha * (3.0 - 2.0 * raw_alpha)
            } else {
                raw_alpha
            };
            let lerp = |a: f32, b: f32| a + (b - a) * alpha;
            let mat = &mut self.materials[mk.mat_idx];
            if i1 < mk.base_colors.len() {
                for k in 0..4 {
                    mat.base_color[k] = lerp(mk.base_colors[i0][k], mk.base_colors[i1][k]);
                }
            }
            if i1 < mk.emissives.len() {
                for k in 0..3 {
                    mat.emissive[k] = lerp(mk.emissives[i0][k], mk.emissives[i1][k]);
                }
            }
            if i1 < mk.emissive_strengths.len() {
                mat.emissive_strength = lerp(mk.emissive_strengths[i0], mk.emissive_strengths[i1]);
            }
            if i1 < mk.metallic.len() {
                mat.metallic = lerp(mk.metallic[i0], mk.metallic[i1]);
            }
            if i1 < mk.roughness.len() {
                mat.roughness = lerp(mk.roughness[i0], mk.roughness[i1]);
            }
        }
        self.update_world_matrices();
    }

    pub fn update_world_matrices(&mut self) {
        let roots = self.roots.clone();
        for r in roots {
            self.update_node_recursive(r, Mat4::IDENTITY);
        }
    }

    fn update_node_recursive(&mut self, idx: usize, parent_mat: Mat4) {
        let local = self.nodes[idx].local_matrix();
        let world = parent_mat * local;
        self.nodes[idx].world_matrix = world;
        let children = self.nodes[idx].children.clone();
        for c in children {
            self.update_node_recursive(c, world);
        }
    }

    pub fn recompute_bounds(&mut self) {
        let mut min_v = Vec3::splat(f32::INFINITY);
        let mut max_v = Vec3::splat(f32::NEG_INFINITY);
        let mut any = false;
        for node in &self.nodes {
            let Some(mi) = node.mesh_idx else { continue };
            for prim in &self.meshes[mi] {
                for &p in &prim.positions {
                    let wp = node.world_matrix.transform_point3(Vec3::from(p));
                    min_v = min_v.min(wp);
                    max_v = max_v.max(wp);
                    any = true;
                }
            }
        }
        if any {
            self.bounds_min = min_v;
            self.bounds_max = max_v;
        }
    }

    pub fn node_world_center(&self, idx: usize) -> Vec3 {
        let Some(node) = self.nodes.get(idx) else {
            return Vec3::ZERO;
        };
        if let Some(mi) = node.mesh_idx {
            if let Some(prims) = self.meshes.get(mi) {
                let mut min_v = Vec3::splat(f32::INFINITY);
                let mut max_v = Vec3::splat(f32::NEG_INFINITY);
                let mut any = false;
                for p in prims {
                    for &pt in &p.positions {
                        let wp = node.world_matrix.transform_point3(Vec3::from(pt));
                        min_v = min_v.min(wp);
                        max_v = max_v.max(wp);
                        any = true;
                    }
                }
                if any {
                    return (min_v + max_v) * 0.5;
                }
            }
        }
        node.world_matrix.transform_point3(Vec3::ZERO)
    }

    pub fn stats(&self) -> (usize, usize) {
        let mut verts = 0usize;
        let mut tris = 0usize;
        for n in &self.nodes {
            if !n.visible || n.deleted {
                continue;
            }
            if let Some(mi) = n.mesh_idx {
                for p in &self.meshes[mi] {
                    verts += p.positions.len();
                    tris += p.indices.len() / 3;
                }
            }
        }
        (verts, tris)
    }

    pub fn collect_subtree(&self, idx: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack = vec![idx];
        while let Some(i) = stack.pop() {
            if let Some(n) = self.nodes.get(i) {
                out.push(i);
                for &c in &n.children {
                    stack.push(c);
                }
            }
        }
        out
    }

    pub fn subtree_bounds(&self, idx: usize) -> Option<(Vec3, Vec3)> {
        let mut min_v = Vec3::splat(f32::INFINITY);
        let mut max_v = Vec3::splat(f32::NEG_INFINITY);
        let mut any = false;
        for ni in self.collect_subtree(idx) {
            let n = &self.nodes[ni];
            if n.deleted {
                continue;
            }
            if let Some(mi) = n.mesh_idx {
                for prim in &self.meshes[mi] {
                    for &p in &prim.positions {
                        let wp = n.world_matrix.transform_point3(Vec3::from(p));
                        min_v = min_v.min(wp);
                        max_v = max_v.max(wp);
                        any = true;
                    }
                }
            }
        }
        if any {
            Some((min_v, max_v))
        } else {
            None
        }
    }

    pub fn duplicate_subtree(&mut self, idx: usize) -> Option<usize> {
        if idx >= self.nodes.len() {
            return None;
        }
        let parent_of_root = self.nodes[idx].parent;
        let new_root = self.clone_node_recursive(idx, parent_of_root);
        let offset = (self.bounds_max.x - self.bounds_min.x).max(0.5) * 0.25;
        self.nodes[new_root].user_translation.x += offset;
        self.nodes[new_root].name = format!("{}_copy", self.nodes[new_root].name);
        if let Some(p) = parent_of_root {
            self.nodes[p].children.push(new_root);
        } else {
            self.roots.push(new_root);
        }
        self.update_world_matrices();
        self.recompute_bounds();
        Some(new_root)
    }

    fn clone_node_recursive(&mut self, src_idx: usize, new_parent: Option<usize>) -> usize {
        let mut cloned = self.nodes[src_idx].clone();
        let src_children = cloned.children.clone();
        cloned.parent = new_parent;
        cloned.children = Vec::new();
        let new_idx = self.nodes.len();
        self.nodes.push(cloned);
        let mut new_children = Vec::with_capacity(src_children.len());
        for c in src_children {
            if !self.nodes[c].deleted {
                new_children.push(self.clone_node_recursive(c, Some(new_idx)));
            }
        }
        self.nodes[new_idx].children = new_children;
        new_idx
    }

    pub fn set_parent(&mut self, child_idx: usize, new_parent: Option<usize>) -> bool {
        if child_idx >= self.nodes.len() {
            return false;
        }
        if let Some(p) = new_parent {
            if p >= self.nodes.len() || p == child_idx {
                return false;
            }
            // Prevent cycles: check if p is in child_idx's subtree
            if self.collect_subtree(child_idx).contains(&p) {
                return false;
            }
        }
        let old_parent = self.nodes[child_idx].parent;
        if old_parent == new_parent {
            return false;
        }
        // Preserve current world transform by adjusting user_translation/rotation/scale?
        // Actually, keep local transform or preserve world: preserving world makes parenting seamless!
        self.update_world_matrices();
        let child_world = self.nodes[child_idx].world_matrix;
        let parent_world = new_parent
            .map(|p| self.nodes[p].world_matrix)
            .unwrap_or(Mat4::IDENTITY);

        if let Some(op) = old_parent {
            self.nodes[op].children.retain(|&c| c != child_idx);
        } else {
            self.roots.retain(|&r| r != child_idx);
        }

        self.nodes[child_idx].parent = new_parent;
        if let Some(np) = new_parent {
            self.nodes[np].children.push(child_idx);
        } else {
            self.roots.push(child_idx);
        }

        // Adjust user transform so world position stays unchanged when reparenting
        let base_mat = Mat4::from_scale_rotation_translation(
            self.nodes[child_idx].base_scale,
            self.nodes[child_idx].base_rotation,
            self.nodes[child_idx].base_translation,
        );
        let desired_local = parent_world.inverse() * child_world;
        let user_mat = desired_local * base_mat.inverse();
        let (s, r, t) = user_mat.to_scale_rotation_translation();
        self.nodes[child_idx].pivot = Vec3::ZERO;
        self.nodes[child_idx].user_translation = t;
        self.nodes[child_idx].user_rotation = r;
        self.nodes[child_idx].user_scale = s;

        self.update_world_matrices();
        self.recompute_bounds();
        self.set_pivot_to_center(child_idx);
        true
    }

    pub fn add_primitive(&mut self, kind: &str) -> usize {
        let prim_data = match kind {
            "Sphere" => make_sphere(0.5, 24, 14),
            "Cylinder" => make_cylinder(0.5, 1.0, 24),
            "Plane" => make_plane(4.0),
            "Cone" => make_cone(0.5, 1.0, 24),
            "Torus" => make_torus(0.55, 0.2, 28, 16),
            "Pyramid" => make_pyramid(1.0, 1.0),
            "Prism" => make_prism(0.5, 1.0, 6),
            "Capsule" => make_capsule(0.32, 0.7, 20, 8),
            "Ring" => make_ring(0.6, 0.35, 0.3, 28),
            "Arch" => make_arch(1.2, 1.2, 0.4, 16),
            "Stairs" => make_stairs(1.0, 1.0, 1.2, 5),
            "Icosphere" => make_icosphere(0.55, 1),
            _ => make_cube(1.0),
        };
        let mat_idx = self.materials.len();
        self.materials.push(CpuMaterial {
            name: format!("{kind}_Mat"),
            base_color: [0.76, 0.78, 0.82, 1.0],
            metallic: 0.05,
            roughness: 0.45,
            specular: 0.5,
            clearcoat: 0.0,
            rim_strength: 0.0,
            reflect_boost: 0.25,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            texture_idx: None,
            double_sided: false,
        });
        let (positions, normals, uvs, indices) = prim_data;
        let mesh_idx = self.meshes.len();
        self.meshes.push(vec![CpuPrimitive {
            positions,
            normals,
            uvs,
            indices,
            material_idx: Some(mat_idx),
        }]);
        let node_idx = self.nodes.len();
        self.nodes.push(SceneNode {
            name: format!("{kind}_{node_idx}"),
            parent: None,
            children: Vec::new(),
            base_translation: Vec3::new(0.0, 0.0, if kind == "Plane" { 0.0 } else { 0.5 }),
            base_rotation: Quat::IDENTITY,
            base_scale: Vec3::ONE,
            user_translation: Vec3::ZERO,
            user_rotation: Quat::IDENTITY,
            user_scale: Vec3::ONE,
            pivot: Vec3::ZERO,
            anim_translation: None,
            anim_rotation: None,
            anim_scale: None,
            mesh_idx: Some(mesh_idx),
            text_props: None,
            visible: true,
            deleted: false,
            expanded: true,
            world_matrix: Mat4::IDENTITY,
        });
        self.roots.push(node_idx);
        self.update_world_matrices();
        self.recompute_bounds();
        self.set_pivot_to_center(node_idx);
        self.dirty_gpu = true;
        node_idx
    }

    pub fn add_text3d(&mut self, props: Text3DProps) -> usize {
        let mat_idx = self.materials.len();
        self.materials.push(CpuMaterial {
            name: "Text3D_Mat".into(),
            base_color: [0.96, 0.82, 0.30, 1.0],
            metallic: 0.15,
            roughness: 0.32,
            specular: 0.6,
            clearcoat: 0.15,
            rim_strength: 0.0,
            reflect_boost: 0.35,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            texture_idx: None,
            double_sided: false,
        });
        let (positions, normals, uvs, indices) = build_text3d_mesh(&props);
        let mesh_idx = self.meshes.len();
        self.meshes.push(vec![CpuPrimitive {
            positions,
            normals,
            uvs,
            indices,
            material_idx: Some(mat_idx),
        }]);
        let node_idx = self.nodes.len();
        self.nodes.push(SceneNode {
            name: format!("Text3D_{}", props.text.chars().take(12).collect::<String>()),
            parent: None,
            children: Vec::new(),
            base_translation: Vec3::new(0.0, 0.0, props.size * 0.5),
            base_rotation: Quat::IDENTITY,
            base_scale: Vec3::ONE,
            user_translation: Vec3::ZERO,
            user_rotation: Quat::IDENTITY,
            user_scale: Vec3::ONE,
            pivot: Vec3::ZERO,
            anim_translation: None,
            anim_rotation: None,
            anim_scale: None,
            mesh_idx: Some(mesh_idx),
            text_props: Some(props),
            visible: true,
            deleted: false,
            expanded: true,
            world_matrix: Mat4::IDENTITY,
        });
        self.roots.push(node_idx);
        self.update_world_matrices();
        self.recompute_bounds();
        self.set_pivot_to_center(node_idx);
        self.dirty_gpu = true;
        node_idx
    }

    pub fn rebuild_text3d(&mut self, node_idx: usize) {
        let Some(props) = self.nodes.get(node_idx).and_then(|n| n.text_props.clone()) else {
            return;
        };
        let Some(mi) = self.nodes[node_idx].mesh_idx else {
            return;
        };
        let (positions, normals, uvs, indices) = build_text3d_mesh(&props);
        if let Some(prims) = self.meshes.get_mut(mi) {
            if let Some(p0) = prims.first_mut() {
                p0.positions = positions;
                p0.normals = normals;
                p0.uvs = uvs;
                p0.indices = indices;
            }
        }
        self.update_world_matrices();
        self.recompute_bounds();
        self.dirty_gpu = true;
    }

    pub fn ensure_default_clip(&mut self, duration: f32) -> usize {
        if self.animations.is_empty() {
            self.animations.push(AnimClip {
                name: "UserAnimation".into(),
                duration: duration.max(0.5),
                smoothstep: true,
                play_mode: PlayMode::Loop,
                channels: Vec::new(),
                camera_keys: Vec::new(),
                material_keys: Vec::new(),
            });
        }
        0
    }

    pub fn insert_camera_keyframe(&mut self, clip_idx: usize, key: CameraKeyframe) {
        let idx = if clip_idx < self.animations.len() {
            clip_idx
        } else {
            self.ensure_default_clip(4.0)
        };
        let clip = &mut self.animations[idx];
        if key.time > clip.duration {
            clip.duration = key.time;
        }
        if let Some(pos) = clip.camera_keys.iter().position(|k| (k.time - key.time).abs() < 1e-3) {
            clip.camera_keys[pos] = key;
        } else {
            clip.camera_keys.push(key);
            clip.camera_keys.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
        }
    }

    pub fn sample_camera_keyframe(&self, clip_idx: usize, time: f32) -> Option<CameraKeyframe> {
        let clip = self.animations.get(clip_idx)?;
        if clip.camera_keys.is_empty() {
            return None;
        }
        let t = time.clamp(0.0, clip.duration);
        let keys = &clip.camera_keys;
        if keys.len() == 1 || t <= keys[0].time {
            return Some(keys[0].clone());
        }
        if t >= keys[keys.len() - 1].time {
            return Some(keys[keys.len() - 1].clone());
        }
        for w in keys.windows(2) {
            if t >= w[0].time && t <= w[1].time {
                let dt = (w[1].time - w[0].time).max(1e-5);
                let mut a = ((t - w[0].time) / dt).clamp(0.0, 1.0);
                if clip.smoothstep {
                    a = a * a * (3.0 - 2.0 * a);
                }
                let lerp = |x: f32, y: f32| x + (y - x) * a;
                return Some(CameraKeyframe {
                    time: t,
                    target: [
                        lerp(w[0].target[0], w[1].target[0]),
                        lerp(w[0].target[1], w[1].target[1]),
                        lerp(w[0].target[2], w[1].target[2]),
                    ],
                    yaw: lerp(w[0].yaw, w[1].yaw),
                    pitch: lerp(w[0].pitch, w[1].pitch),
                    distance: lerp(w[0].distance, w[1].distance),
                    fov_deg: lerp(w[0].fov_deg, w[1].fov_deg),
                });
            }
        }
        None
    }

    pub fn insert_material_keyframe(&mut self, clip_idx: usize, mat_idx: usize, time: f32) {
        if mat_idx >= self.materials.len() {
            return;
        }
        let idx = if clip_idx < self.animations.len() {
            clip_idx
        } else {
            self.ensure_default_clip(4.0)
        };
        let mat = self.materials[mat_idx].clone();
        let clip = &mut self.animations[idx];
        if time > clip.duration {
            clip.duration = time;
        }
        let ch = if let Some(c) = clip.material_keys.iter_mut().find(|c| c.mat_idx == mat_idx) {
            c
        } else {
            clip.material_keys.push(MatKeyframeChannel {
                mat_idx,
                times: Vec::new(),
                base_colors: Vec::new(),
                emissives: Vec::new(),
                emissive_strengths: Vec::new(),
                metallic: Vec::new(),
                roughness: Vec::new(),
            });
            clip.material_keys.last_mut().unwrap()
        };
        if let Some(p) = ch.times.iter().position(|&t| (t - time).abs() < 1e-3) {
            ch.base_colors[p] = mat.base_color;
            ch.emissives[p] = mat.emissive;
            ch.emissive_strengths[p] = mat.emissive_strength;
            ch.metallic[p] = mat.metallic;
            ch.roughness[p] = mat.roughness;
        } else {
            let pos = ch.times.partition_point(|&t| t < time);
            ch.times.insert(pos, time);
            ch.base_colors.insert(pos, mat.base_color);
            ch.emissives.insert(pos, mat.emissive);
            ch.emissive_strengths.insert(pos, mat.emissive_strength);
            ch.metallic.insert(pos, mat.metallic);
            ch.roughness.insert(pos, mat.roughness);
        }
    }

    pub fn delete_material_keyframe(&mut self, clip_idx: usize, mat_idx: usize, key_idx: usize) {
        let Some(clip) = self.animations.get_mut(clip_idx) else { return };
        if let Some(ch) = clip.material_keys.iter_mut().find(|c| c.mat_idx == mat_idx) {
            if key_idx < ch.times.len() {
                ch.times.remove(key_idx);
                if key_idx < ch.base_colors.len() { ch.base_colors.remove(key_idx); }
                if key_idx < ch.emissives.len() { ch.emissives.remove(key_idx); }
                if key_idx < ch.emissive_strengths.len() { ch.emissive_strengths.remove(key_idx); }
                if key_idx < ch.metallic.len() { ch.metallic.remove(key_idx); }
                if key_idx < ch.roughness.len() { ch.roughness.remove(key_idx); }
            }
        }
        clip.material_keys.retain(|c| !c.times.is_empty());
    }

    pub fn delete_camera_keyframe(&mut self, clip_idx: usize, key_idx: usize) {
        let Some(clip) = self.animations.get_mut(clip_idx) else { return };
        if key_idx < clip.camera_keys.len() {
            clip.camera_keys.remove(key_idx);
        }
    }

    pub fn node_stats(&self, node_idx: usize) -> (usize, usize) {
        let Some(mi) = self.nodes.get(node_idx).and_then(|n| n.mesh_idx) else {
            return (0, 0);
        };
        let mut verts = 0usize;
        let mut tris = 0usize;
        for p in &self.meshes[mi] {
            verts += p.positions.len();
            tris += p.indices.len() / 3;
        }
        (verts, tris)
    }

    pub fn subdivide_node(&mut self, node_idx: usize, smooth: bool, crease_deg: f32) -> bool {
        let Some(mi) = self.nodes.get(node_idx).and_then(|n| n.mesh_idx) else {
            return false;
        };
        let mut new_prims = Vec::with_capacity(self.meshes[mi].len());
        for prim in &self.meshes[mi] {
            new_prims.push(loop_subdivide_prim(prim, smooth, crease_deg));
        }
        self.meshes[mi] = new_prims;
        self.dirty_gpu = true;
        true
    }

    pub fn smooth_node_normals(&mut self, node_idx: usize, crease_deg: f32) -> bool {
        let Some(mi) = self.nodes.get(node_idx).and_then(|n| n.mesh_idx) else {
            return false;
        };
        for prim in &mut self.meshes[mi] {
            *prim = split_smooth_normals_prim(prim, crease_deg);
        }
        self.dirty_gpu = true;
        true
    }

    pub fn flatten_node_normals(&mut self, node_idx: usize) -> bool {
        let Some(mi) = self.nodes.get(node_idx).and_then(|n| n.mesh_idx) else {
            return false;
        };
        for prim in &mut self.meshes[mi] {
            let mut pos = Vec::with_capacity(prim.indices.len());
            let mut norm = Vec::with_capacity(prim.indices.len());
            let mut uvs = Vec::with_capacity(prim.indices.len());
            let mut idx = Vec::with_capacity(prim.indices.len());
            for tri in prim.indices.chunks_exact(3) {
                let p0 = Vec3::from(prim.positions[tri[0] as usize]);
                let p1 = Vec3::from(prim.positions[tri[1] as usize]);
                let p2 = Vec3::from(prim.positions[tri[2] as usize]);
                let n: [f32; 3] = (p1 - p0).cross(p2 - p0).normalize_or(Vec3::Z).into();
                for &vi in tri {
                    idx.push(pos.len() as u32);
                    pos.push(prim.positions[vi as usize]);
                    norm.push(n);
                    uvs.push(prim.uvs.get(vi as usize).copied().unwrap_or([0.0, 0.0]));
                }
            }
            prim.positions = pos;
            prim.normals = norm;
            prim.uvs = uvs;
            prim.indices = idx;
        }
        self.dirty_gpu = true;
        true
    }

    pub fn insert_keyframe(&mut self, clip_idx: usize, node_idx: usize, time: f32) {
        if node_idx >= self.nodes.len() {
            return;
        }
        let idx = if clip_idx < self.animations.len() {
            clip_idx
        } else {
            self.ensure_default_clip(4.0)
        };
        let n = &mut self.nodes[node_idx];
        let pos = n.anim_translation.unwrap_or(n.base_translation) + n.user_translation;
        let rot = (n.user_rotation * n.anim_rotation.unwrap_or(n.base_rotation)).normalize();
        let scl = n.anim_scale.unwrap_or(n.base_scale) * n.user_scale;
        n.user_translation = Vec3::ZERO;
        n.user_rotation = Quat::IDENTITY;
        n.user_scale = Vec3::ONE;

        let clip = &mut self.animations[idx];
        if time > clip.duration {
            clip.duration = time;
        }
        upsert_channel_key(clip, node_idx, time, ChannelValues::Translations(vec![pos]));
        upsert_channel_key(clip, node_idx, time, ChannelValues::Rotations(vec![rot]));
        upsert_channel_key(clip, node_idx, time, ChannelValues::Scales(vec![scl]));
        self.apply_animation(idx, time);
    }

    pub fn delete_keyframe(&mut self, clip_idx: usize, node_idx: usize, time: f32) {
        let Some(clip) = self.animations.get_mut(clip_idx) else {
            return;
        };
        for ch in &mut clip.channels {
            if ch.node_idx != node_idx {
                continue;
            }
            if let Some(pos) = ch.times.iter().position(|&t| (t - time).abs() < 0.05) {
                ch.times.remove(pos);
                match &mut ch.values {
                    ChannelValues::Translations(v) => { v.remove(pos); }
                    ChannelValues::Rotations(v) => { v.remove(pos); }
                    ChannelValues::Scales(v) => { v.remove(pos); }
                }
            }
        }
        self.apply_animation(clip_idx, time);
    }

    pub fn keyframe_times(&self, clip_idx: usize, node_idx: usize) -> Vec<f32> {
        let Some(clip) = self.animations.get(clip_idx) else {
            return Vec::new();
        };
        for ch in &clip.channels {
            if ch.node_idx == node_idx {
                return ch.times.clone();
            }
        }
        Vec::new()
    }

    pub fn export_glb(&self, path: &Path) -> Result<(), String> {
        let mut bin: Vec<u8> = Vec::new();
        let mut buffer_views = Vec::new();
        let mut accessors = Vec::new();
        let mut gltf_meshes = Vec::new();
        let mut mesh_remap: HashMap<usize, usize> = HashMap::new();

        for (mi, prims) in self.meshes.iter().enumerate() {
            let mut gltf_prims = Vec::new();
            for p in prims {
                if p.positions.is_empty() || p.indices.is_empty() {
                    continue;
                }
                // Convert Z-up back to glTF Y-up: (x, z, -y)
                let mut min_p = [f32::INFINITY; 3];
                let mut max_p = [f32::NEG_INFINITY; 3];
                let pos_off = bin.len();
                for &pt in &p.positions {
                    let y_up = [pt[0], pt[2], -pt[1]];
                    for k in 0..3 {
                        min_p[k] = min_p[k].min(y_up[k]);
                        max_p[k] = max_p[k].max(y_up[k]);
                        bin.extend_from_slice(&y_up[k].to_le_bytes());
                    }
                }
                let pos_len = bin.len() - pos_off;
                let bv_pos = buffer_views.len();
                buffer_views.push(serde_json::json!({
                    "buffer": 0, "byteOffset": pos_off, "byteLength": pos_len, "target": 34962
                }));
                let acc_pos = accessors.len();
                accessors.push(serde_json::json!({
                    "bufferView": bv_pos, "componentType": 5126, "count": p.positions.len(),
                    "type": "VEC3", "min": min_p, "max": max_p
                }));

                let norm_off = bin.len();
                for &n in &p.normals {
                    let y_up = [n[0], n[2], -n[1]];
                    for k in 0..3 {
                        bin.extend_from_slice(&y_up[k].to_le_bytes());
                    }
                }
                let norm_len = bin.len() - norm_off;
                let bv_norm = buffer_views.len();
                buffer_views.push(serde_json::json!({
                    "buffer": 0, "byteOffset": norm_off, "byteLength": norm_len, "target": 34962
                }));
                let acc_norm = accessors.len();
                accessors.push(serde_json::json!({
                    "bufferView": bv_norm, "componentType": 5126, "count": p.normals.len(), "type": "VEC3"
                }));

                let uv_off = bin.len();
                for i in 0..p.positions.len() {
                    let uv = p.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                    bin.extend_from_slice(&uv[0].to_le_bytes());
                    bin.extend_from_slice(&uv[1].to_le_bytes());
                }
                let uv_len = bin.len() - uv_off;
                let bv_uv = buffer_views.len();
                buffer_views.push(serde_json::json!({
                    "buffer": 0, "byteOffset": uv_off, "byteLength": uv_len, "target": 34962
                }));
                let acc_uv = accessors.len();
                accessors.push(serde_json::json!({
                    "bufferView": bv_uv, "componentType": 5126, "count": p.positions.len(), "type": "VEC2"
                }));

                let idx_off = bin.len();
                for &ix in &p.indices {
                    bin.extend_from_slice(&ix.to_le_bytes());
                }
                let idx_len = bin.len() - idx_off;
                let bv_idx = buffer_views.len();
                buffer_views.push(serde_json::json!({
                    "buffer": 0, "byteOffset": idx_off, "byteLength": idx_len, "target": 34963
                }));
                let acc_idx = accessors.len();
                accessors.push(serde_json::json!({
                    "bufferView": bv_idx, "componentType": 5125, "count": p.indices.len(), "type": "SCALAR"
                }));

                let mut prim_json = serde_json::json!({
                    "attributes": { "POSITION": acc_pos, "NORMAL": acc_norm, "TEXCOORD_0": acc_uv },
                    "indices": acc_idx
                });
                if let Some(mat_i) = p.material_idx {
                    prim_json["material"] = serde_json::json!(mat_i);
                }
                gltf_prims.push(prim_json);
            }
            if !gltf_prims.is_empty() {
                let g_idx = gltf_meshes.len();
                gltf_meshes.push(serde_json::json!({ "primitives": gltf_prims }));
                mesh_remap.insert(mi, g_idx);
            }
        }

        // Embed textures as PNGs in the binary buffer
        let mut gltf_images = Vec::new();
        let mut gltf_textures = Vec::new();
        for (ti, tex) in self.textures.iter().enumerate() {
            let mut png_bytes: Vec<u8> = Vec::new();
            if let Some(img_buf) =
                image::RgbaImage::from_raw(tex.width, tex.height, tex.rgba.clone())
            {
                let mut cur = std::io::Cursor::new(&mut png_bytes);
                let _ = image::DynamicImage::ImageRgba8(img_buf)
                    .write_to(&mut cur, image::ImageFormat::Png);
            }
            if !png_bytes.is_empty() {
                while bin.len() % 4 != 0 {
                    bin.push(0);
                }
                let img_off = bin.len();
                bin.extend_from_slice(&png_bytes);
                let bv_img = buffer_views.len();
                buffer_views.push(serde_json::json!({
                    "buffer": 0, "byteOffset": img_off, "byteLength": png_bytes.len()
                }));
                let g_img_idx = gltf_images.len();
                gltf_images.push(serde_json::json!({
                    "bufferView": bv_img,
                    "mimeType": "image/png",
                    "name": format!("tex_{ti}")
                }));
                gltf_textures.push(serde_json::json!({ "source": g_img_idx }));
            }
        }
        while bin.len() % 4 != 0 {
            bin.push(0);
        }

        let gltf_mats: Vec<_> = self
            .materials
            .iter()
            .map(|m| {
                let mut pbr = serde_json::json!({
                    "baseColorFactor": m.base_color,
                    "metallicFactor": m.metallic,
                    "roughnessFactor": m.roughness
                });
                if let Some(ti) = m.texture_idx {
                    if ti < gltf_textures.len() {
                        pbr["baseColorTexture"] = serde_json::json!({ "index": ti });
                    }
                }
                serde_json::json!({
                    "name": m.name,
                    "pbrMetallicRoughness": pbr,
                    "emissiveFactor": [
                        (m.emissive[0] * m.emissive_strength).min(1.0),
                        (m.emissive[1] * m.emissive_strength).min(1.0),
                        (m.emissive[2] * m.emissive_strength).min(1.0)
                    ],
                    "doubleSided": m.double_sided,
                    "alphaMode": if m.base_color[3] < 0.99 { "BLEND" } else { "OPAQUE" }
                })
            })
            .collect();

        // Bake current world transform into active leaf/root nodes in glTF Y-up
        let q_zup_to_yup = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let zup_to_yup = Mat4::from_quat(q_zup_to_yup);
        let mut gltf_nodes = Vec::new();
        let mut scene_roots = Vec::new();
        for n in &self.nodes {
            if n.deleted || !n.visible {
                continue;
            }
            let Some(mi) = n.mesh_idx else { continue };
            let Some(&g_mesh) = mesh_remap.get(&mi) else {
                continue;
            };
            let yup_mat = zup_to_yup * n.world_matrix;
            let (s, r, t) = yup_mat.to_scale_rotation_translation();
            let ni = gltf_nodes.len();
            gltf_nodes.push(serde_json::json!({
                "name": n.name,
                "mesh": g_mesh,
                "translation": [t.x, t.y, t.z],
                "rotation": [r.x, r.y, r.z, r.w],
                "scale": [s.x, s.y, s.z]
            }));
            scene_roots.push(ni);
        }

        let mut json_doc = serde_json::json!({
            "asset": { "version": "2.0", "generator": "Mini-Blender" },
            "scene": 0,
            "scenes": [{ "nodes": scene_roots }],
            "nodes": gltf_nodes,
            "meshes": gltf_meshes,
            "materials": gltf_mats,
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": buffer_views,
            "accessors": accessors
        });
        if !gltf_images.is_empty() {
            json_doc["images"] = serde_json::json!(gltf_images);
            json_doc["textures"] = serde_json::json!(gltf_textures);
        }

        let mut json_bytes =
            serde_json::to_vec(&json_doc).map_err(|e| format!("JSON encode error: {e}"))?;
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }

        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total_len as u32).to_le_bytes());
        out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
        out.extend_from_slice(&json_bytes);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x004E4942u32.to_le_bytes());
        out.extend_from_slice(&bin);

        std::fs::write(path, out).map_err(|e| format!("Write failed: {e}"))
    }
}

fn make_cube(s: f32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let h = s * 0.5;
    let faces = [
        ([0.0, 0.0, 1.0], [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]]),
        ([0.0, 0.0, -1.0], [[-h, h, -h], [h, h, -h], [h, -h, -h], [-h, -h, -h]]),
        ([0.0, -1.0, 0.0], [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]]),
        ([0.0, 1.0, 0.0], [[h, h, -h], [-h, h, -h], [-h, h, h], [h, h, h]]),
        ([1.0, 0.0, 0.0], [[h, -h, -h], [h, h, -h], [h, h, h], [h, -h, h]]),
        ([-1.0, 0.0, 0.0], [[-h, h, -h], [-h, -h, -h], [-h, -h, h], [-h, h, h]]),
    ];
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for (n, quad) in faces {
        let base = pos.len() as u32;
        for (i, p) in quad.into_iter().enumerate() {
            pos.push(p);
            norm.push(n);
            uv.push(match i {
                0 => [0.0, 0.0],
                1 => [1.0, 0.0],
                2 => [1.0, 1.0],
                _ => [0.0, 1.0],
            });
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (pos, norm, uv, idx)
}

fn make_plane(s: f32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let h = s * 0.5;
    let pos = vec![[-h, -h, 0.0], [h, -h, 0.0], [h, h, 0.0], [-h, h, 0.0]];
    let norm = vec![[0.0, 0.0, 1.0]; 4];
    let uv = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let idx = vec![0, 1, 2, 0, 2, 3];
    (pos, norm, uv, idx)
}

fn make_sphere(r: f32, segs: u32, rings: u32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for iy in 0..=rings {
        let v = iy as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        for ix in 0..=segs {
            let u = ix as f32 / segs as f32;
            let theta = u * std::f32::consts::TAU;
            let x = phi.sin() * theta.cos();
            let y = phi.sin() * theta.sin();
            let z = phi.cos();
            pos.push([x * r, y * r, z * r]);
            norm.push([x, y, z]);
            uv.push([u, v]);
        }
    }
    let row = segs + 1;
    for iy in 0..rings {
        for ix in 0..segs {
            let a = iy * row + ix;
            let b = a + 1;
            let c = a + row;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    (pos, norm, uv, idx)
}

fn make_cylinder(r: f32, h: f32, segs: u32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let hh = h * 0.5;
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let a = u * std::f32::consts::TAU;
        let (ca, sa) = (a.cos(), a.sin());
        pos.push([ca * r, sa * r, -hh]);
        norm.push([ca, sa, 0.0]);
        uv.push([u, 0.0]);
        pos.push([ca * r, sa * r, hh]);
        norm.push([ca, sa, 0.0]);
        uv.push([u, 1.0]);
    }
    for i in 0..segs {
        let b = i * 2;
        idx.extend_from_slice(&[b, b + 2, b + 1, b + 1, b + 2, b + 3]);
    }
    let bot_c = pos.len() as u32;
    pos.push([0.0, 0.0, -hh]);
    norm.push([0.0, 0.0, -1.0]);
    uv.push([0.5, 0.5]);
    let top_c = pos.len() as u32;
    pos.push([0.0, 0.0, hh]);
    norm.push([0.0, 0.0, 1.0]);
    uv.push([0.5, 0.5]);
    for i in 0..segs {
        let b = i * 2;
        idx.extend_from_slice(&[bot_c, b + 2, b]);
        idx.extend_from_slice(&[top_c, b + 1, b + 3]);
    }
    (pos, norm, uv, idx)
}

fn build_text3d_mesh(
    props: &Text3DProps,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();

    let cell_h = props.size / 7.0;
    let cell_w = cell_h * 0.92;
    let char_adv = cell_w * 5.0 * props.letter_spacing;
    let line_adv = props.size * 1.35;
    let half_d = (props.depth * 0.5).max(0.005);
    let bw = (cell_w * 0.52 * props.bold).max(0.002);
    let bh = (cell_h * 0.52 * props.bold).max(0.002);

    let lines: Vec<&str> = props.text.split('\n').collect();
    let total_h = (lines.len().saturating_sub(1) as f32) * line_adv;

    for (li, line) in lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let line_w = if chars.is_empty() {
            0.0
        } else {
            (chars.len() as f32 - 1.0) * char_adv + cell_w * 5.0
        };
        let x_start = match props.align {
            0 => 0.0,
            2 => -line_w,
            _ => -line_w * 0.5,
        };
        let z_line = total_h * 0.5 - (li as f32) * line_adv;

        for (ci, ch) in chars.iter().enumerate() {
            let rows = glyph_5x7(*ch);
            let cx0 = x_start + (ci as f32) * char_adv;
            for (ry, row_bits) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if (row_bits >> (4 - rx)) & 1 == 1 {
                        let cx = cx0 + (rx as f32 + 0.5) * cell_w;
                        let cz = z_line + (3.0 - ry as f32) * cell_h;
                        append_box(
                            &mut pos,
                            &mut norm,
                            &mut uv,
                            &mut idx,
                            [cx - bw, -half_d, cz - bh],
                            [cx + bw, half_d, cz + bh],
                        );
                    }
                }
            }
        }
    }

    if pos.is_empty() {
        append_box(
            &mut pos,
            &mut norm,
            &mut uv,
            &mut idx,
            [-0.05, -half_d, -0.05],
            [0.05, half_d, 0.05],
        );
    }
    (pos, norm, uv, idx)
}

fn append_box(
    pos: &mut Vec<[f32; 3]>,
    norm: &mut Vec<[f32; 3]>,
    uv: &mut Vec<[f32; 2]>,
    idx: &mut Vec<u32>,
    mn: [f32; 3],
    mx: [f32; 3],
) {
    let faces = [
        ([0.0, 0.0, 1.0], [[mn[0], mn[1], mx[2]], [mx[0], mn[1], mx[2]], [mx[0], mx[1], mx[2]], [mn[0], mx[1], mx[2]]]),
        ([0.0, 0.0, -1.0], [[mn[0], mx[1], mn[2]], [mx[0], mx[1], mn[2]], [mx[0], mn[1], mn[2]], [mn[0], mn[1], mn[2]]]),
        ([0.0, -1.0, 0.0], [[mn[0], mn[1], mn[2]], [mx[0], mn[1], mn[2]], [mx[0], mn[1], mx[2]], [mn[0], mn[1], mx[2]]]),
        ([0.0, 1.0, 0.0], [[mx[0], mx[1], mn[2]], [mn[0], mx[1], mn[2]], [mn[0], mx[1], mx[2]], [mx[0], mx[1], mx[2]]]),
        ([1.0, 0.0, 0.0], [[mx[0], mn[1], mn[2]], [mx[0], mx[1], mn[2]], [mx[0], mx[1], mx[2]], [mx[0], mn[1], mx[2]]]),
        ([-1.0, 0.0, 0.0], [[mn[0], mx[1], mn[2]], [mn[0], mn[1], mn[2]], [mn[0], mn[1], mx[2]], [mn[0], mx[1], mx[2]]]),
    ];
    for (n, quad) in faces {
        let base = pos.len() as u32;
        for (i, p) in quad.into_iter().enumerate() {
            pos.push(p);
            norm.push(n);
            uv.push(match i {
                0 => [0.0, 0.0],
                1 => [1.0, 0.0],
                2 => [1.0, 1.0],
                _ => [0.0, 1.0],
            });
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

fn glyph_5x7(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '?' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b01000],
        ':' => [0b00000, 0b00100, 0b00000, 0b00000, 0b00000, 0b00100, 0b00000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        ' ' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        _ => [0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111],
    }
}

fn upsert_channel_key(clip: &mut AnimClip, node_idx: usize, time: f32, val: ChannelValues) {
    let want_kind = match &val {
        ChannelValues::Translations(_) => 0,
        ChannelValues::Rotations(_) => 1,
        ChannelValues::Scales(_) => 2,
    };
    let existing = clip.channels.iter_mut().find(|c| {
        c.node_idx == node_idx
            && match &c.values {
                ChannelValues::Translations(_) => want_kind == 0,
                ChannelValues::Rotations(_) => want_kind == 1,
                ChannelValues::Scales(_) => want_kind == 2,
            }
    });
    if let Some(ch) = existing {
        if let Some(pos) = ch.times.iter().position(|&t| (t - time).abs() < 0.02) {
            match (&mut ch.values, val) {
                (ChannelValues::Translations(v), ChannelValues::Translations(nv)) => v[pos] = nv[0],
                (ChannelValues::Rotations(v), ChannelValues::Rotations(nv)) => v[pos] = nv[0],
                (ChannelValues::Scales(v), ChannelValues::Scales(nv)) => v[pos] = nv[0],
                _ => {}
            }
        } else {
            let ins = ch.times.iter().position(|&t| t > time).unwrap_or(ch.times.len());
            ch.times.insert(ins, time);
            match (&mut ch.values, val) {
                (ChannelValues::Translations(v), ChannelValues::Translations(nv)) => v.insert(ins, nv[0]),
                (ChannelValues::Rotations(v), ChannelValues::Rotations(nv)) => v.insert(ins, nv[0]),
                (ChannelValues::Scales(v), ChannelValues::Scales(nv)) => v.insert(ins, nv[0]),
                _ => {}
            }
        }
    } else {
        clip.channels.push(AnimChannel {
            node_idx,
            times: vec![time],
            values: val,
        });
    }
}

fn find_keyframe(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() == 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0);
    }
    for i in 0..last {
        if t >= times[i] && t <= times[i + 1] {
            let dt = (times[i + 1] - times[i]).max(1e-6);
            return (i, i + 1, (t - times[i]) / dt);
        }
    }
    (0, 0, 0.0)
}

fn compute_flat_normals(pos: &[[f32; 3]], idx: &[u32]) -> Vec<[f32; 3]> {
    let mut normals = vec![[0.0f32; 3]; pos.len()];
    for tri in idx.chunks_exact(3) {
        let a = Vec3::from(pos[tri[0] as usize]);
        let b = Vec3::from(pos[tri[1] as usize]);
        let c = Vec3::from(pos[tri[2] as usize]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        for &vi in tri {
            let v = &mut normals[vi as usize];
            v[0] += n.x;
            v[1] += n.y;
            v[2] += n.z;
        }
    }
    for n in &mut normals {
        let v = Vec3::from(*n).normalize_or_zero();
        *n = v.to_array();
    }
    normals
}

fn ray_triangle(ro: Vec3, rd: Vec3, v0: Vec3, v1: Vec3, v2: Vec3) -> Option<f32> {
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let p = rd.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-6 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = ro - v0;
    let u = tvec.dot(p) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = tvec.cross(e1);
    let v = rd.dot(q) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv_det;
    if t > 1e-4 {
        Some(t)
    } else {
        None
    }
}


type MeshTuple = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>);

fn make_cone(r: f32, h: f32, segs: u32) -> MeshTuple {
    let hh = h * 0.5;
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    let slope = r / h;
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let a = u * std::f32::consts::TAU;
        let (ca, sa) = (a.cos(), a.sin());
        let n = Vec3::new(ca, sa, slope).normalize();
        pos.push([ca * r, sa * r, -hh]);
        norm.push(n.into());
        uv.push([u, 0.0]);
        pos.push([0.0, 0.0, hh]);
        norm.push(n.into());
        uv.push([u, 1.0]);
    }
    for i in 0..segs {
        let b = i * 2;
        idx.extend_from_slice(&[b, b + 2, b + 1]);
    }
    let bot_c = pos.len() as u32;
    pos.push([0.0, 0.0, -hh]);
    norm.push([0.0, 0.0, -1.0]);
    uv.push([0.5, 0.5]);
    let bot_start = pos.len() as u32;
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        pos.push([a.cos() * r, a.sin() * r, -hh]);
        norm.push([0.0, 0.0, -1.0]);
        uv.push([a.cos() * 0.5 + 0.5, a.sin() * 0.5 + 0.5]);
    }
    for i in 0..segs {
        idx.extend_from_slice(&[bot_c, bot_start + i + 1, bot_start + i]);
    }
    (pos, norm, uv, idx)
}

fn make_torus(major_r: f32, minor_r: f32, segs_u: u32, segs_v: u32) -> MeshTuple {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for iu in 0..=segs_u {
        let u = iu as f32 / segs_u as f32;
        let theta = u * std::f32::consts::TAU;
        let (ct, st) = (theta.cos(), theta.sin());
        for iv in 0..=segs_v {
            let v = iv as f32 / segs_v as f32;
            let phi = v * std::f32::consts::TAU;
            let (cp, sp) = (phi.cos(), phi.sin());
            let r = major_r + minor_r * cp;
            pos.push([r * ct, r * st, minor_r * sp]);
            norm.push([cp * ct, cp * st, sp]);
            uv.push([u, v]);
        }
    }
    let row = segs_v + 1;
    for iu in 0..segs_u {
        for iv in 0..segs_v {
            let a = iu * row + iv;
            let b = (iu + 1) * row + iv;
            let c = a + 1;
            let d = b + 1;
            idx.extend_from_slice(&[a, b, c, c, b, d]);
        }
    }
    (pos, norm, uv, idx)
}

fn make_pyramid(base: f32, h: f32) -> MeshTuple {
    let hb = base * 0.5;
    let hh = h * 0.5;
    let apex = [0.0, 0.0, hh];
    let b0 = [-hb, -hb, -hh];
    let b1 = [hb, -hb, -hh];
    let b2 = [hb, hb, -hh];
    let b3 = [-hb, hb, -hh];
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    let mut add_tri = |p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]| {
        let n: [f32; 3] = (Vec3::from(p1) - Vec3::from(p0))
            .cross(Vec3::from(p2) - Vec3::from(p0))
            .normalize_or(Vec3::Z)
            .into();
        let i = pos.len() as u32;
        pos.extend_from_slice(&[p0, p1, p2]);
        norm.extend_from_slice(&[n, n, n]);
        uv.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]);
        idx.extend_from_slice(&[i, i + 1, i + 2]);
    };
    add_tri(b0, b1, apex);
    add_tri(b1, b2, apex);
    add_tri(b2, b3, apex);
    add_tri(b3, b0, apex);
    let bi = pos.len() as u32;
    pos.extend_from_slice(&[b0, b3, b2, b1]);
    norm.extend_from_slice(&[[0.0, 0.0, -1.0]; 4]);
    uv.extend_from_slice(&[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
    idx.extend_from_slice(&[bi, bi + 1, bi + 2, bi, bi + 2, bi + 3]);
    (pos, norm, uv, idx)
}

fn make_prism(r: f32, h: f32, sides: u32) -> MeshTuple {
    let hh = h * 0.5;
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for i in 0..sides {
        let a0 = (i as f32 / sides as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / sides as f32) * std::f32::consts::TAU;
        let p0 = [a0.cos() * r, a0.sin() * r, -hh];
        let p1 = [a1.cos() * r, a1.sin() * r, -hh];
        let p2 = [a1.cos() * r, a1.sin() * r, hh];
        let p3 = [a0.cos() * r, a0.sin() * r, hh];
        let am = (a0 + a1) * 0.5;
        let n = [am.cos(), am.sin(), 0.0];
        let base = pos.len() as u32;
        pos.extend_from_slice(&[p0, p1, p2, p3]);
        norm.extend_from_slice(&[n; 4]);
        uv.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    for (sign, z) in [(1.0f32, hh), (-1.0f32, -hh)] {
        let c = pos.len() as u32;
        pos.push([0.0, 0.0, z]);
        norm.push([0.0, 0.0, sign]);
        uv.push([0.5, 0.5]);
        let start = pos.len() as u32;
        for i in 0..=sides {
            let a = (i as f32 / sides as f32) * std::f32::consts::TAU;
            pos.push([a.cos() * r, a.sin() * r, z]);
            norm.push([0.0, 0.0, sign]);
            uv.push([a.cos() * 0.5 + 0.5, a.sin() * 0.5 + 0.5]);
        }
        for i in 0..sides {
            if sign > 0.0 {
                idx.extend_from_slice(&[c, start + i, start + i + 1]);
            } else {
                idx.extend_from_slice(&[c, start + i + 1, start + i]);
            }
        }
    }
    (pos, norm, uv, idx)
}

fn make_capsule(r: f32, cyl_h: f32, segs: u32, hemi_rings: u32) -> MeshTuple {
    let hh = cyl_h * 0.5;
    let total_rings = hemi_rings * 2 + 1;
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for ir in 0..=total_rings {
        let (ring_r, z, nz, xy_n) = if ir <= hemi_rings {
            let t = ir as f32 / hemi_rings as f32;
            let phi = t * std::f32::consts::FRAC_PI_2;
            (r * phi.sin(), hh + r * phi.cos(), phi.cos(), phi.sin())
        } else {
            let t = (ir - hemi_rings - 1) as f32 / hemi_rings as f32;
            let phi = t * std::f32::consts::FRAC_PI_2;
            (r * phi.cos(), -hh - r * phi.sin(), -phi.sin(), phi.cos())
        };
        let v = ir as f32 / total_rings as f32;
        for ix in 0..=segs {
            let u = ix as f32 / segs as f32;
            let a = u * std::f32::consts::TAU;
            let (ca, sa) = (a.cos(), a.sin());
            pos.push([ca * ring_r, sa * ring_r, z]);
            norm.push([ca * xy_n, sa * xy_n, nz]);
            uv.push([u, v]);
        }
    }
    let row = segs + 1;
    for ir in 0..total_rings {
        for ix in 0..segs {
            let a = ir * row + ix;
            let b = a + 1;
            let c = a + row;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    (pos, norm, uv, idx)
}

fn make_ring(outer_r: f32, inner_r: f32, h: f32, segs: u32) -> MeshTuple {
    let hh = h * 0.5;
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    let mut add_quad = |p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], p3: [f32; 3], n: [f32; 3]| {
        let b = pos.len() as u32;
        pos.extend_from_slice(&[p0, p1, p2, p3]);
        norm.extend_from_slice(&[n; 4]);
        uv.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());
        let am = (a0 + a1) * 0.5;
        let (cm, sm) = (am.cos(), am.sin());
        // Outer wall
        add_quad(
            [c0 * outer_r, s0 * outer_r, -hh],
            [c1 * outer_r, s1 * outer_r, -hh],
            [c1 * outer_r, s1 * outer_r, hh],
            [c0 * outer_r, s0 * outer_r, hh],
            [cm, sm, 0.0],
        );
        // Inner wall
        add_quad(
            [c1 * inner_r, s1 * inner_r, -hh],
            [c0 * inner_r, s0 * inner_r, -hh],
            [c0 * inner_r, s0 * inner_r, hh],
            [c1 * inner_r, s1 * inner_r, hh],
            [-cm, -sm, 0.0],
        );
        // Top cap
        add_quad(
            [c0 * inner_r, s0 * inner_r, hh],
            [c0 * outer_r, s0 * outer_r, hh],
            [c1 * outer_r, s1 * outer_r, hh],
            [c1 * inner_r, s1 * inner_r, hh],
            [0.0, 0.0, 1.0],
        );
        // Bottom cap
        add_quad(
            [c1 * inner_r, s1 * inner_r, -hh],
            [c1 * outer_r, s1 * outer_r, -hh],
            [c0 * outer_r, s0 * outer_r, -hh],
            [c0 * inner_r, s0 * inner_r, -hh],
            [0.0, 0.0, -1.0],
        );
    }
    (pos, norm, uv, idx)
}

fn make_arch(w: f32, h: f32, depth: f32, segs: u32) -> MeshTuple {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    let hd = depth * 0.5;
    let outer_r = w * 0.5;
    let inner_r = w * 0.28;
    let pillar_h = (h - outer_r).max(0.1);
    let mut add_box = |cx: f32, cy: f32, cz: f32, sx: f32, sy: f32, sz: f32| {
        let (bp, bn, buv, bidx) = make_cube(1.0);
        let base = pos.len() as u32;
        for p in bp {
            pos.push([p[0] * sx + cx, p[1] * sy + cy, p[2] * sz + cz]);
        }
        norm.extend(bn);
        uv.extend(buv);
        idx.extend(bidx.into_iter().map(|i| i + base));
    };
    let pw = outer_r - inner_r;
    add_box(-(inner_r + pw * 0.5), 0.0, pillar_h * 0.5 - h * 0.5, pw, depth, pillar_h);
    add_box(inner_r + pw * 0.5, 0.0, pillar_h * 0.5 - h * 0.5, pw, depth, pillar_h);
    let cz = pillar_h - h * 0.5;
    let mut add_quad = |p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], p3: [f32; 3], n: [f32; 3]| {
        let b = pos.len() as u32;
        pos.extend_from_slice(&[p0, p1, p2, p3]);
        norm.extend_from_slice(&[n; 4]);
        uv.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::PI;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::PI;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());
        let am = (a0 + a1) * 0.5;
        add_quad(
            [c0 * outer_r, -hd, cz + s0 * outer_r],
            [c0 * inner_r, -hd, cz + s0 * inner_r],
            [c1 * inner_r, -hd, cz + s1 * inner_r],
            [c1 * outer_r, -hd, cz + s1 * outer_r],
            [0.0, -1.0, 0.0],
        );
        add_quad(
            [c1 * outer_r, hd, cz + s1 * outer_r],
            [c1 * inner_r, hd, cz + s1 * inner_r],
            [c0 * inner_r, hd, cz + s0 * inner_r],
            [c0 * outer_r, hd, cz + s0 * outer_r],
            [0.0, 1.0, 0.0],
        );
        add_quad(
            [c0 * outer_r, -hd, cz + s0 * outer_r],
            [c1 * outer_r, -hd, cz + s1 * outer_r],
            [c1 * outer_r, hd, cz + s1 * outer_r],
            [c0 * outer_r, hd, cz + s0 * outer_r],
            [am.cos(), 0.0, am.sin()],
        );
        add_quad(
            [c1 * inner_r, -hd, cz + s1 * inner_r],
            [c0 * inner_r, -hd, cz + s0 * inner_r],
            [c0 * inner_r, hd, cz + s0 * inner_r],
            [c1 * inner_r, hd, cz + s1 * inner_r],
            [-am.cos(), 0.0, -am.sin()],
        );
    }
    (pos, norm, uv, idx)
}

fn make_stairs(w: f32, h: f32, depth: f32, steps: u32) -> MeshTuple {
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    let step_h = h / steps as f32;
    let step_d = depth / steps as f32;
    for i in 0..steps {
        let cur_h = step_h * (i + 1) as f32;
        let cz = -h * 0.5 + cur_h * 0.5;
        let cy = -depth * 0.5 + step_d * (i as f32 + 0.5);
        let (bp, bn, buv, bidx) = make_cube(1.0);
        let base = pos.len() as u32;
        for p in bp {
            pos.push([p[0] * w, p[1] * step_d + cy, p[2] * cur_h + cz]);
        }
        norm.extend(bn);
        uv.extend(buv);
        idx.extend(bidx.into_iter().map(|ix| ix + base));
    }
    (pos, norm, uv, idx)
}

fn make_icosphere(r: f32, subdivisions: u32) -> MeshTuple {
    let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut verts: Vec<Vec3> = vec![
        Vec3::new(-1.0, t, 0.0),
        Vec3::new(1.0, t, 0.0),
        Vec3::new(-1.0, -t, 0.0),
        Vec3::new(1.0, -t, 0.0),
        Vec3::new(0.0, -1.0, t),
        Vec3::new(0.0, 1.0, t),
        Vec3::new(0.0, -1.0, -t),
        Vec3::new(0.0, 1.0, -t),
        Vec3::new(t, 0.0, -1.0),
        Vec3::new(t, 0.0, 1.0),
        Vec3::new(-t, 0.0, -1.0),
        Vec3::new(-t, 0.0, 1.0),
    ]
    .into_iter()
    .map(|v| v.normalize())
    .collect();

    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];

    for _ in 0..subdivisions {
        let mut mid_cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next_tris = Vec::with_capacity(tris.len() * 4);
        let mut get_mid = |a: u32, b: u32, verts: &mut Vec<Vec3>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&m) = mid_cache.get(&key) {
                return m;
            }
            let m = verts.len() as u32;
            verts.push(((verts[a as usize] + verts[b as usize]) * 0.5).normalize());
            mid_cache.insert(key, m);
            m
        };
        for [a, b, c] in tris {
            let ab = get_mid(a, b, &mut verts);
            let bc = get_mid(b, c, &mut verts);
            let ca = get_mid(c, a, &mut verts);
            next_tris.push([a, ab, ca]);
            next_tris.push([b, bc, ab]);
            next_tris.push([c, ca, bc]);
            next_tris.push([ab, bc, ca]);
        }
        tris = next_tris;
    }

    let pos: Vec<[f32; 3]> = verts.iter().map(|v| (*v * r).into()).collect();
    let norm: Vec<[f32; 3]> = verts.iter().map(|v| (*v).into()).collect();
    let uvs: Vec<[f32; 2]> = verts
        .iter()
        .map(|v| [0.5 + v.y.atan2(v.x) / std::f32::consts::TAU, 0.5 - v.z.asin() / std::f32::consts::PI])
        .collect();
    let idx: Vec<u32> = tris.into_iter().flat_map(|t| t).collect();
    (pos, norm, uvs, idx)
}


fn quant_key(p: [f32; 3]) -> (i64, i64, i64) {
    (
        (p[0] as f64 * 10000.0).round() as i64,
        (p[1] as f64 * 10000.0).round() as i64,
        (p[2] as f64 * 10000.0).round() as i64,
    )
}

fn loop_subdivide_prim(prim: &CpuPrimitive, smooth: bool, crease_deg: f32) -> CpuPrimitive {
    if prim.positions.is_empty() || prim.indices.len() < 3 {
        return prim.clone();
    }
    // 1. Weld coincident vertices
    let mut weld_map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut old_to_weld: Vec<u32> = Vec::with_capacity(prim.positions.len());
    let mut weld_pos: Vec<Vec3> = Vec::new();
    let mut weld_uv: Vec<[f32; 2]> = Vec::new();
    for (i, &p) in prim.positions.iter().enumerate() {
        let k = quant_key(p);
        if let Some(&wi) = weld_map.get(&k) {
            old_to_weld.push(wi);
        } else {
            let wi = weld_pos.len() as u32;
            weld_map.insert(k, wi);
            weld_pos.push(Vec3::from(p));
            weld_uv.push(prim.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
            old_to_weld.push(wi);
        }
    }

    let mut tris: Vec<[u32; 3]> = Vec::with_capacity(prim.indices.len() / 3);
    let mut face_norms: Vec<Vec3> = Vec::with_capacity(prim.indices.len() / 3);
    for t in prim.indices.chunks_exact(3) {
        let a = old_to_weld[t[0] as usize];
        let b = old_to_weld[t[1] as usize];
        let c = old_to_weld[t[2] as usize];
        if a == b || b == c || a == c {
            continue;
        }
        let n = (weld_pos[b as usize] - weld_pos[a as usize])
            .cross(weld_pos[c as usize] - weld_pos[a as usize])
            .normalize_or(Vec3::Z);
        tris.push([a, b, c]);
        face_norms.push(n);
    }

    // 2. Build edge adjacency (sorted edge -> list of (face_idx, opposite_vert))
    let mut edge_faces: HashMap<(u32, u32), Vec<(usize, u32)>> = HashMap::new();
    let mut neighbors: Vec<Vec<u32>> = vec![Vec::new(); weld_pos.len()];
    for (fi, &[a, b, c]) in tris.iter().enumerate() {
        for &(u, v, opp) in &[(a, b, c), (b, c, a), (c, a, b)] {
            let key = if u < v { (u, v) } else { (v, u) };
            edge_faces.entry(key).or_default().push((fi, opp));
            if !neighbors[u as usize].contains(&v) {
                neighbors[u as usize].push(v);
            }
            if !neighbors[v as usize].contains(&u) {
                neighbors[v as usize].push(u);
            }
        }
    }

    let cos_thresh = crease_deg.to_radians().cos();
    let mut sharp_verts = vec![false; weld_pos.len()];
    for (&(u, v), adj) in &edge_faces {
        let is_sharp = adj.len() != 2
            || face_norms[adj[0].0].dot(face_norms[adj[1].0]) < cos_thresh;
        if is_sharp {
            sharp_verts[u as usize] = true;
            sharp_verts[v as usize] = true;
        }
    }

    // 3. Smooth original vertices (Loop stencil on non-crease interior vertices)
    let mut new_pos: Vec<Vec3> = Vec::with_capacity(weld_pos.len() + edge_faces.len());
    let mut new_uv: Vec<[f32; 2]> = Vec::with_capacity(weld_pos.len() + edge_faces.len());
    for i in 0..weld_pos.len() {
        let v = weld_pos[i];
        let nbrs = &neighbors[i];
        if smooth && !sharp_verts[i] && nbrs.len() >= 3 {
            let n = nbrs.len() as f32;
            let beta = if nbrs.len() == 3 {
                3.0 / 16.0
            } else {
                3.0 / (8.0 * n)
            };
            let sum: Vec3 = nbrs.iter().map(|&ni| weld_pos[ni as usize]).sum();
            new_pos.push(v * (1.0 - n * beta) + sum * beta);
        } else {
            new_pos.push(v);
        }
        new_uv.push(weld_uv[i]);
    }

    // 4. Create edge midpoint vertices
    let mut edge_mid: HashMap<(u32, u32), u32> = HashMap::with_capacity(edge_faces.len());
    for (&(u, v), adj) in &edge_faces {
        let is_sharp = adj.len() != 2
            || face_norms[adj[0].0].dot(face_norms[adj[1].0]) < cos_thresh;
        let p = if smooth && !is_sharp && adj.len() == 2 {
            (weld_pos[u as usize] + weld_pos[v as usize]) * 0.375
                + (weld_pos[adj[0].1 as usize] + weld_pos[adj[1].1 as usize]) * 0.125
        } else {
            (weld_pos[u as usize] + weld_pos[v as usize]) * 0.5
        };
        let uv0 = weld_uv[u as usize];
        let uv1 = weld_uv[v as usize];
        let idx = new_pos.len() as u32;
        new_pos.push(p);
        new_uv.push([(uv0[0] + uv1[0]) * 0.5, (uv0[1] + uv1[1]) * 0.5]);
        edge_mid.insert((u, v), idx);
    }

    // 5. Re-triangulate each triangle into 4 triangles
    let mut new_indices: Vec<u32> = Vec::with_capacity(tris.len() * 12);
    let get_mid = |a: u32, b: u32| -> u32 {
        let key = if a < b { (a, b) } else { (b, a) };
        edge_mid[&key]
    };
    for &[a, b, c] in &tris {
        let ab = get_mid(a, b);
        let bc = get_mid(b, c);
        let ca = get_mid(c, a);
        new_indices.extend_from_slice(&[a, ab, ca, b, bc, ab, c, ca, bc, ab, bc, ca]);
    }

    let raw = CpuPrimitive {
        positions: new_pos.into_iter().map(|v| v.into()).collect(),
        normals: vec![[0.0, 0.0, 1.0]; new_uv.len()],
        uvs: new_uv,
        indices: new_indices,
        material_idx: prim.material_idx,
    };
    split_smooth_normals_prim(&raw, crease_deg)
}

fn split_smooth_normals_prim(prim: &CpuPrimitive, crease_deg: f32) -> CpuPrimitive {
    if prim.positions.is_empty() || prim.indices.len() < 3 {
        return prim.clone();
    }
    let cos_thresh = crease_deg.to_radians().cos();
    // Weld by position to find shared smooth neighbors across split seams
    let mut pos_groups: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    let mut tri_norms: Vec<Vec3> = Vec::with_capacity(prim.indices.len() / 3);
    let mut vert_tris: Vec<Vec<usize>> = vec![Vec::new(); prim.positions.len()];
    for (ti, t) in prim.indices.chunks_exact(3).enumerate() {
        let p0 = Vec3::from(prim.positions[t[0] as usize]);
        let p1 = Vec3::from(prim.positions[t[1] as usize]);
        let p2 = Vec3::from(prim.positions[t[2] as usize]);
        let n = (p1 - p0).cross(p2 - p0).normalize_or(Vec3::Z);
        tri_norms.push(n);
        for &vi in t {
            let k = quant_key(prim.positions[vi as usize]);
            pos_groups.entry(k).or_default().push(ti);
            vert_tris[vi as usize].push(ti);
        }
    }

    let mut out_pos = Vec::with_capacity(prim.indices.len());
    let mut out_norm = Vec::with_capacity(prim.indices.len());
    let mut out_uv = Vec::with_capacity(prim.indices.len());
    let mut out_idx = Vec::with_capacity(prim.indices.len());

    for (ti, t) in prim.indices.chunks_exact(3).enumerate() {
        let fn_cur = tri_norms[ti];
        for &vi in t {
            let p = prim.positions[vi as usize];
            let k = quant_key(p);
            let mut sum_n = Vec3::ZERO;
            if let Some(group) = pos_groups.get(&k) {
                for &oti in group {
                    let on = tri_norms[oti];
                    if fn_cur.dot(on) >= cos_thresh {
                        sum_n += on;
                    }
                }
            }
            let n: [f32; 3] = sum_n.normalize_or(fn_cur).into();
            out_idx.push(out_pos.len() as u32);
            out_pos.push(p);
            out_norm.push(n);
            out_uv.push(prim.uvs.get(vi as usize).copied().unwrap_or([0.0, 0.0]));
        }
    }

    CpuPrimitive {
        positions: out_pos,
        normals: out_norm,
        uvs: out_uv,
        indices: out_idx,
        material_idx: prim.material_idx,
    }
}
