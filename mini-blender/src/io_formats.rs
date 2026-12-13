use crate::scene::{CpuMaterial, CpuPrimitive, CpuTexture, LoadedScene, SceneNode};
use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

pub fn is_supported_3d_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "glb" | "gltf" | "obj" | "stl" | "ply" | "off"
    )
}

pub fn load_any_model(path: &Path) -> Result<LoadedScene, String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "glb" | "gltf" => LoadedScene::load_gltf(path),
        "obj" => load_obj(path),
        "stl" => load_stl(path),
        "ply" => load_ply(path),
        "off" => load_off(path),
        _ => Err(format!("Unsupported 3D format: .{ext}")),
    }
}

pub fn export_any_model(scene: &LoadedScene, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("glb")
        .to_ascii_lowercase();
    match ext.as_str() {
        "glb" => scene.export_glb(path),
        "obj" => export_obj(scene, path),
        "stl" => export_stl(scene, path),
        "ply" => export_ply(scene, path),
        _ => scene.export_glb(path),
    }
}

fn default_material(name: &str) -> CpuMaterial {
    CpuMaterial {
        name: name.to_string(),
        base_color: [0.78, 0.78, 0.80, 1.0],
        metallic: 0.05,
        roughness: 0.45,
        specular: 0.5,
        clearcoat: 0.0,
        rim_strength: 0.0,
        reflect_boost: 0.25,
        emissive: [0.0; 3],
        emissive_strength: 1.0,
        texture_idx: None,
        double_sided: true,
    }
}

fn finalize_imported_scene(
    path: &Path,
    nodes: Vec<SceneNode>,
    roots: Vec<usize>,
    meshes: Vec<Vec<CpuPrimitive>>,
    materials: Vec<CpuMaterial>,
    textures: Vec<CpuTexture>,
) -> LoadedScene {
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Model")
        .to_string();
    let mut sc = LoadedScene {
        name,
        path: path.to_string_lossy().to_string(),
        nodes,
        roots,
        meshes,
        materials,
        textures,
        animations: Vec::new(),
        bounds_min: Vec3::ZERO,
        bounds_max: Vec3::ZERO,
        dirty_gpu: true,
    };
    sc.update_world_matrices();
    sc.recompute_bounds();
    sc.init_pivots_to_centers();
    sc
}

fn compute_smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut norms = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let a = Vec3::from(positions[tri[0] as usize]);
        let b = Vec3::from(positions[tri[1] as usize]);
        let c = Vec3::from(positions[tri[2] as usize]);
        let n = (b - a).cross(c - a);
        norms[tri[0] as usize] += n;
        norms[tri[1] as usize] += n;
        norms[tri[2] as usize] += n;
    }
    norms
        .into_iter()
        .map(|n| n.normalize_or(Vec3::Z).into())
        .collect()
}

// ============================================================================
// Wavefront OBJ + MTL Importer
// ============================================================================

fn load_mtl_file(
    mtl_path: &Path,
    materials: &mut Vec<CpuMaterial>,
    mat_map: &mut HashMap<String, usize>,
    textures: &mut Vec<CpuTexture>,
) {
    let Ok(text) = std::fs::read_to_string(mtl_path) else {
        return;
    };
    let parent_dir = mtl_path.parent().unwrap_or_else(|| Path::new("."));
    let mut cur_idx: Option<usize> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(cmd) = parts.next() else { continue };
        match cmd {
            "newmtl" => {
                let mname = parts.collect::<Vec<_>>().join(" ");
                let mname = if mname.is_empty() {
                    format!("Mat_{}", materials.len())
                } else {
                    mname
                };
                let idx = materials.len();
                materials.push(default_material(&mname));
                mat_map.insert(mname, idx);
                cur_idx = Some(idx);
            }
            "Kd" => {
                if let Some(i) = cur_idx {
                    let vals: Vec<f32> = parts.filter_map(|s| s.parse().ok()).collect();
                    if vals.len() >= 3 {
                        materials[i].base_color[0] = vals[0].clamp(0.0, 1.0);
                        materials[i].base_color[1] = vals[1].clamp(0.0, 1.0);
                        materials[i].base_color[2] = vals[2].clamp(0.0, 1.0);
                    }
                }
            }
            "Ke" => {
                if let Some(i) = cur_idx {
                    let vals: Vec<f32> = parts.filter_map(|s| s.parse().ok()).collect();
                    if vals.len() >= 3 {
                        materials[i].emissive = [vals[0], vals[1], vals[2]];
                    }
                }
            }
            "Ns" => {
                if let Some(i) = cur_idx {
                    if let Some(Ok(ns)) = parts.next().map(|s| s.parse::<f32>()) {
                        materials[i].roughness = (1.0 - (ns / 1000.0).sqrt()).clamp(0.05, 1.0);
                    }
                }
            }
            "d" => {
                if let Some(i) = cur_idx {
                    if let Some(Ok(a)) = parts.next().map(|s| s.parse::<f32>()) {
                        materials[i].base_color[3] = a.clamp(0.0, 1.0);
                    }
                }
            }
            "Tr" => {
                if let Some(i) = cur_idx {
                    if let Some(Ok(tr)) = parts.next().map(|s| s.parse::<f32>()) {
                        materials[i].base_color[3] = (1.0 - tr).clamp(0.0, 1.0);
                    }
                }
            }
            "map_Kd" => {
                if let Some(i) = cur_idx {
                    let tex_rel = parts.collect::<Vec<_>>().join(" ");
                    let tex_path = parent_dir.join(tex_rel);
                    if let Ok(img) = image::open(&tex_path) {
                        let rgba = img.to_rgba8();
                        let tid = textures.len();
                        textures.push(CpuTexture {
                            width: rgba.width(),
                            height: rgba.height(),
                            rgba: rgba.into_raw(),
                        });
                        materials[i].texture_idx = Some(tid);
                    }
                }
            }
            _ => {}
        }
    }
}

fn load_obj(path: &Path) -> Result<LoadedScene, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Failed to read OBJ: {e}"))?;
    let parent_dir = path.parent().unwrap_or_else(|| Path::new("."));

    let mut raw_pos: Vec<[f32; 3]> = Vec::new();
    let mut raw_uv: Vec<[f32; 2]> = Vec::new();
    let mut raw_norm: Vec<[f32; 3]> = Vec::new();

    let mut materials = vec![default_material("OBJ_Default")];
    let mut mat_map: HashMap<String, usize> = HashMap::new();
    mat_map.insert("OBJ_Default".into(), 0);
    let mut textures: Vec<CpuTexture> = Vec::new();

    struct GroupBuilder {
        name: String,
        prims: HashMap<usize, (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>, HashMap<(isize, isize, isize), u32>)>,
    }

    let mut groups: Vec<GroupBuilder> = vec![GroupBuilder {
        name: path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("OBJ_Mesh")
            .to_string(),
        prims: HashMap::new(),
    }];
    let mut cur_mat: usize = 0;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(cmd) = parts.next() else { continue };
        match cmd {
            "mtllib" => {
                let mtl_rel = parts.collect::<Vec<_>>().join(" ");
                load_mtl_file(&parent_dir.join(mtl_rel), &mut materials, &mut mat_map, &mut textures);
            }
            "usemtl" => {
                let mname = parts.collect::<Vec<_>>().join(" ");
                if let Some(&idx) = mat_map.get(&mname) {
                    cur_mat = idx;
                }
            }
            "o" | "g" => {
                let gname = parts.collect::<Vec<_>>().join(" ");
                let gname = if gname.is_empty() {
                    format!("Object_{}", groups.len())
                } else {
                    gname
                };
                let cur_has_data = !groups.last().map(|g| g.prims.is_empty()).unwrap_or(true);
                if cur_has_data {
                    groups.push(GroupBuilder {
                        name: gname,
                        prims: HashMap::new(),
                    });
                } else if let Some(last) = groups.last_mut() {
                    last.name = gname;
                }
            }
            "v" => {
                let nums: Vec<f32> = parts.filter_map(|s| s.parse().ok()).collect();
                if nums.len() >= 3 {
                    // Convert Y-up OBJ -> Z-up scene
                    raw_pos.push([nums[0], -nums[2], nums[1]]);
                }
            }
            "vt" => {
                let nums: Vec<f32> = parts.filter_map(|s| s.parse().ok()).collect();
                if nums.len() >= 2 {
                    raw_uv.push([nums[0], 1.0 - nums[1]]);
                }
            }
            "vn" => {
                let nums: Vec<f32> = parts.filter_map(|s| s.parse().ok()).collect();
                if nums.len() >= 3 {
                    raw_norm.push([nums[0], -nums[2], nums[1]]);
                }
            }
            "f" => {
                let verts: Vec<&str> = parts.collect();
                if verts.len() < 3 {
                    continue;
                }
                let grp = groups.last_mut().unwrap();
                let entry = grp.prims.entry(cur_mat).or_insert_with(|| {
                    (Vec::new(), Vec::new(), Vec::new(), Vec::new(), HashMap::new())
                });
                let mut face_indices = Vec::with_capacity(verts.len());
                for tok in verts {
                    let mut segs = tok.split('/');
                    let vi: isize = segs.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                    let ti: isize = segs.next().and_then(|s| if s.is_empty() { None } else { s.parse().ok() }).unwrap_or(0);
                    let ni: isize = segs.next().and_then(|s| if s.is_empty() { None } else { s.parse().ok() }).unwrap_or(0);
                    let resolve = |idx: isize, len: usize| -> Option<usize> {
                        if idx > 0 && (idx as usize) <= len {
                            Some((idx - 1) as usize)
                        } else if idx < 0 && ((-idx) as usize) <= len {
                            Some(len - ((-idx) as usize))
                        } else {
                            None
                        }
                    };
                    let key = (vi, ti, ni);
                    if let Some(&cached) = entry.4.get(&key) {
                        face_indices.push(cached);
                    } else {
                        let p = resolve(vi, raw_pos.len()).map(|i| raw_pos[i]).unwrap_or([0.0; 3]);
                        let uv = resolve(ti, raw_uv.len()).map(|i| raw_uv[i]).unwrap_or([0.0; 2]);
                        let n = resolve(ni, raw_norm.len()).map(|i| raw_norm[i]).unwrap_or([0.0, 0.0, 0.0]);
                        let out_i = entry.0.len() as u32;
                        entry.0.push(p);
                        entry.1.push(n);
                        entry.2.push(uv);
                        entry.4.insert(key, out_i);
                        face_indices.push(out_i);
                    }
                }
                for k in 1..(face_indices.len() - 1) {
                    entry.3.push(face_indices[0]);
                    entry.3.push(face_indices[k]);
                    entry.3.push(face_indices[k + 1]);
                }
            }
            _ => {}
        }
    }

    let mut nodes = Vec::new();
    let mut roots = Vec::new();
    let mut meshes = Vec::new();

    for grp in groups {
        if grp.prims.is_empty() {
            continue;
        }
        let mut prim_list = Vec::new();
        for (mat_i, (pos, mut norm, uvs, idx, _)) in grp.prims {
            if pos.is_empty() || idx.is_empty() {
                continue;
            }
            let needs_norm = norm.iter().all(|n| n[0] == 0.0 && n[1] == 0.0 && n[2] == 0.0);
            if needs_norm {
                norm = compute_smooth_normals(&pos, &idx);
            }
            prim_list.push(CpuPrimitive {
                positions: pos,
                normals: norm,
                uvs,
                indices: idx,
                material_idx: Some(mat_i),
            });
        }
        if prim_list.is_empty() {
            continue;
        }
        let mi = meshes.len();
        meshes.push(prim_list);
        let ni = nodes.len();
        nodes.push(SceneNode {
            name: grp.name,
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
            mesh_idx: Some(mi),
            text_props: None,
            visible: true,
            deleted: false,
            expanded: true,
            world_matrix: Mat4::IDENTITY,
        });
        roots.push(ni);
    }

    if meshes.is_empty() {
        return Err("OBJ contained no valid triangles".into());
    }
    Ok(finalize_imported_scene(path, nodes, roots, meshes, materials, textures))
}

// ============================================================================
// STL (Binary & ASCII) Importer
// ============================================================================

fn load_stl(path: &Path) -> Result<LoadedScene, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read STL: {e}"))?;
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    let mut uvs = Vec::new();
    let mut idx = Vec::new();

    let is_ascii = bytes.starts_with(b"solid")
        && std::str::from_utf8(&bytes[..bytes.len().min(512)])
            .map(|s| s.contains("facet"))
            .unwrap_or(false);

    if is_ascii {
        let text = String::from_utf8_lossy(&bytes);
        let mut cur_n = [0.0f32, 0.0, 1.0];
        let mut tri_verts: Vec<[f32; 3]> = Vec::new();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if let Some(rest) = line.strip_prefix("facet normal") {
                let nums: Vec<f32> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                if nums.len() >= 3 {
                    cur_n = [nums[0], nums[1], nums[2]];
                }
            } else if let Some(rest) = line.strip_prefix("vertex") {
                let nums: Vec<f32> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                if nums.len() >= 3 {
                    tri_verts.push([nums[0], nums[1], nums[2]]);
                    if tri_verts.len() == 3 {
                        for v in tri_verts.drain(..) {
                            idx.push(pos.len() as u32);
                            pos.push(v);
                            norm.push(cur_n);
                            uvs.push([0.0, 0.0]);
                        }
                    }
                }
            }
        }
    } else {
        if bytes.len() < 84 {
            return Err("Invalid binary STL (too small)".into());
        }
        let tri_count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        let expected = 84 + tri_count * 50;
        if bytes.len() < expected {
            return Err("Truncated binary STL".into());
        }
        pos.reserve(tri_count * 3);
        norm.reserve(tri_count * 3);
        uvs.reserve(tri_count * 3);
        idx.reserve(tri_count * 3);
        let mut off = 84;
        let read_f32 = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
        for _ in 0..tri_count {
            let nx = read_f32(&bytes[off..off + 4]);
            let ny = read_f32(&bytes[off + 4..off + 8]);
            let nz = read_f32(&bytes[off + 8..off + 12]);
            let mut n = [nx, ny, nz];
            let mut verts = [[0.0f32; 3]; 3];
            for k in 0..3 {
                let vo = off + 12 + k * 12;
                verts[k] = [
                    read_f32(&bytes[vo..vo + 4]),
                    read_f32(&bytes[vo + 4..vo + 8]),
                    read_f32(&bytes[vo + 8..vo + 12]),
                ];
            }
            if nx == 0.0 && ny == 0.0 && nz == 0.0 {
                let a = Vec3::from(verts[0]);
                let b = Vec3::from(verts[1]);
                let c = Vec3::from(verts[2]);
                n = (b - a).cross(c - a).normalize_or(Vec3::Z).into();
            }
            for v in verts {
                idx.push(pos.len() as u32);
                pos.push(v);
                norm.push(n);
                uvs.push([0.0, 0.0]);
            }
            off += 50;
        }
    }

    if idx.is_empty() {
        return Err("STL contained no triangles".into());
    }

    let mat = default_material("STL_Material");
    let prim = CpuPrimitive {
        positions: pos,
        normals: norm,
        uvs,
        indices: idx,
        material_idx: Some(0),
    };
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("STL_Model")
        .to_string();
    let node = SceneNode {
        name,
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
        mesh_idx: Some(0),
        text_props: None,
        visible: true,
        deleted: false,
        expanded: true,
        world_matrix: Mat4::IDENTITY,
    };
    Ok(finalize_imported_scene(
        path,
        vec![node],
        vec![0],
        vec![vec![prim]],
        vec![mat],
        Vec::new(),
    ))
}

// ============================================================================
// PLY (ASCII & Binary Little Endian) Importer
// ============================================================================

fn load_ply(path: &Path) -> Result<LoadedScene, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read PLY: {e}"))?;
    let header_end = bytes
        .windows(10)
        .position(|w| w == b"end_header")
        .ok_or_else(|| "Invalid PLY: missing end_header".to_string())?;
    let mut data_start = header_end + 10;
    while data_start < bytes.len() && (bytes[data_start] == b'\r' || bytes[data_start] == b'\n') {
        data_start += 1;
    }
    let header = String::from_utf8_lossy(&bytes[..header_end]);

    let mut is_ascii = true;
    let mut v_count = 0usize;
    let mut f_count = 0usize;
    let mut in_vertex = false;
    let mut v_props: Vec<(String, String)> = Vec::new();

    for raw in header.lines() {
        let line = raw.trim();
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        match parts[0] {
            "format" => {
                if parts.get(1) == Some(&"binary_little_endian") {
                    is_ascii = false;
                } else if parts.get(1) != Some(&"ascii") {
                    return Err("Unsupported PLY format (use ASCII or binary_little_endian)".into());
                }
            }
            "element" => {
                in_vertex = parts.get(1) == Some(&"vertex");
                if in_vertex {
                    v_count = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
                } else if parts.get(1) == Some(&"face") {
                    f_count = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
                }
            }
            "property" if in_vertex && parts.len() >= 3 => {
                v_props.push((parts[1].to_string(), parts[2].to_string()));
            }
            _ => {}
        }
    }

    let mut pos = Vec::with_capacity(v_count);
    let mut norm = vec![[0.0f32; 3]; v_count];
    let mut idx = Vec::new();
    let mut has_normals = false;

    if is_ascii {
        let body = String::from_utf8_lossy(&bytes[data_start..]);
        let mut lines = body.lines().map(|l| l.trim()).filter(|l| !l.is_empty());
        let ix = v_props.iter().position(|(_, n)| n == "x").unwrap_or(0);
        let iy = v_props.iter().position(|(_, n)| n == "y").unwrap_or(1);
        let iz = v_props.iter().position(|(_, n)| n == "z").unwrap_or(2);
        let inx = v_props.iter().position(|(_, n)| n == "nx");
        let iny = v_props.iter().position(|(_, n)| n == "ny");
        let inz = v_props.iter().position(|(_, n)| n == "nz");
        has_normals = inx.is_some() && iny.is_some() && inz.is_some();

        for vi in 0..v_count {
            let Some(line) = lines.next() else { break };
            let vals: Vec<f32> = line.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            let x = *vals.get(ix).unwrap_or(&0.0);
            let y = *vals.get(iy).unwrap_or(&0.0);
            let z = *vals.get(iz).unwrap_or(&0.0);
            pos.push([x, -z, y]);
            if let (Some(a), Some(b), Some(c)) = (inx, iny, inz) {
                let nx = *vals.get(a).unwrap_or(&0.0);
                let ny = *vals.get(b).unwrap_or(&0.0);
                let nz = *vals.get(c).unwrap_or(&1.0);
                norm[vi] = [nx, -nz, ny];
            }
        }
        for _ in 0..f_count {
            let Some(line) = lines.next() else { break };
            let nums: Vec<u32> = line.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            if nums.len() >= 4 {
                let n = nums[0] as usize;
                if nums.len() >= n + 1 && n >= 3 {
                    for k in 1..(n - 1) {
                        idx.push(nums[1]);
                        idx.push(nums[k + 1]);
                        idx.push(nums[k + 2]);
                    }
                }
            }
        }
    } else {
        let mut cur = Cursor::new(&bytes[data_start..]);
        use std::io::Read;
        let read_prop = |cur: &mut Cursor<&[u8]>, ty: &str| -> Result<f32, String> {
            let mut b4 = [0u8; 4];
            let mut b1 = [0u8; 1];
            let mut b2 = [0u8; 2];
            let mut b8 = [0u8; 8];
            Ok(match ty {
                "float" | "float32" => {
                    cur.read_exact(&mut b4).map_err(|e| e.to_string())?;
                    f32::from_le_bytes(b4)
                }
                "double" | "float64" => {
                    cur.read_exact(&mut b8).map_err(|e| e.to_string())?;
                    f64::from_le_bytes(b8) as f32
                }
                "uchar" | "uint8" => {
                    cur.read_exact(&mut b1).map_err(|e| e.to_string())?;
                    b1[0] as f32
                }
                "char" | "int8" => {
                    cur.read_exact(&mut b1).map_err(|e| e.to_string())?;
                    (b1[0] as i8) as f32
                }
                "ushort" | "uint16" => {
                    cur.read_exact(&mut b2).map_err(|e| e.to_string())?;
                    u16::from_le_bytes(b2) as f32
                }
                "short" | "int16" => {
                    cur.read_exact(&mut b2).map_err(|e| e.to_string())?;
                    i16::from_le_bytes(b2) as f32
                }
                "uint" | "uint32" => {
                    cur.read_exact(&mut b4).map_err(|e| e.to_string())?;
                    u32::from_le_bytes(b4) as f32
                }
                "int" | "int32" => {
                    cur.read_exact(&mut b4).map_err(|e| e.to_string())?;
                    i32::from_le_bytes(b4) as f32
                }
                _ => {
                    cur.read_exact(&mut b4).map_err(|e| e.to_string())?;
                    0.0
                }
            })
        };
        for vi in 0..v_count {
            let mut x = 0.0;
            let mut y = 0.0;
            let mut z = 0.0;
            let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
            for (ty, pname) in &v_props {
                let v = read_prop(&mut cur, ty)?;
                match pname.as_str() {
                    "x" => x = v,
                    "y" => y = v,
                    "z" => z = v,
                    "nx" => {
                        nx = v;
                        has_normals = true;
                    }
                    "ny" => ny = v,
                    "nz" => nz = v,
                    _ => {}
                }
            }
            pos.push([x, -z, y]);
            norm[vi] = [nx, -nz, ny];
        }
        for _ in 0..f_count {
            let mut cnt = [0u8; 1];
            if cur.read_exact(&mut cnt).is_err() {
                break;
            }
            let n = cnt[0] as usize;
            let mut face = Vec::with_capacity(n);
            for _ in 0..n {
                let mut b4 = [0u8; 4];
                if cur.read_exact(&mut b4).is_err() {
                    break;
                }
                face.push(u32::from_le_bytes(b4));
            }
            if face.len() >= 3 {
                for k in 1..(face.len() - 1) {
                    idx.push(face[0]);
                    idx.push(face[k]);
                    idx.push(face[k + 1]);
                }
            }
        }
    }

    if idx.is_empty() {
        return Err("PLY contained no faces".into());
    }
    if !has_normals {
        norm = compute_smooth_normals(&pos, &idx);
    }
    let uvs = vec![[0.0, 0.0]; pos.len()];
    let prim = CpuPrimitive {
        positions: pos,
        normals: norm,
        uvs,
        indices: idx,
        material_idx: Some(0),
    };
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("PLY_Model")
        .to_string();
    let node = SceneNode {
        name,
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
        mesh_idx: Some(0),
        text_props: None,
        visible: true,
        deleted: false,
        expanded: true,
        world_matrix: Mat4::IDENTITY,
    };
    Ok(finalize_imported_scene(
        path,
        vec![node],
        vec![0],
        vec![vec![prim]],
        vec![default_material("PLY_Material")],
        Vec::new(),
    ))
}

// ============================================================================
// OFF Importer
// ============================================================================

fn load_off(path: &Path) -> Result<LoadedScene, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Failed to read OFF: {e}"))?;
    let mut lines = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty());

    let first = lines.next().ok_or_else(|| "Empty OFF file".to_string())?;
    let counts_line = if first.starts_with("OFF") {
        let rest = first.trim_start_matches("OFF").trim();
        if rest.is_empty() {
            lines.next().ok_or_else(|| "Missing OFF counts".to_string())?
        } else {
            rest
        }
    } else {
        first
    };
    let counts: Vec<usize> = counts_line
        .split_whitespace()
        .filter_map(|s| s.parse().ok())
        .collect();
    if counts.len() < 2 {
        return Err("Invalid OFF header counts".into());
    }
    let v_count = counts[0];
    let f_count = counts[1];

    let mut pos = Vec::with_capacity(v_count);
    for _ in 0..v_count {
        let Some(l) = lines.next() else { break };
        let nums: Vec<f32> = l.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if nums.len() >= 3 {
            pos.push([nums[0], -nums[2], nums[1]]);
        }
    }
    let mut idx = Vec::new();
    for _ in 0..f_count {
        let Some(l) = lines.next() else { break };
        let nums: Vec<u32> = l.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if nums.len() >= 4 {
            let n = nums[0] as usize;
            if nums.len() >= n + 1 && n >= 3 {
                for k in 1..(n - 1) {
                    idx.push(nums[1]);
                    idx.push(nums[k + 1]);
                    idx.push(nums[k + 2]);
                }
            }
        }
    }
    if idx.is_empty() {
        return Err("OFF contained no faces".into());
    }
    let norm = compute_smooth_normals(&pos, &idx);
    let uvs = vec![[0.0, 0.0]; pos.len()];
    let prim = CpuPrimitive {
        positions: pos,
        normals: norm,
        uvs,
        indices: idx,
        material_idx: Some(0),
    };
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("OFF_Model")
        .to_string();
    let node = SceneNode {
        name,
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
        mesh_idx: Some(0),
        text_props: None,
        visible: true,
        deleted: false,
        expanded: true,
        world_matrix: Mat4::IDENTITY,
    };
    Ok(finalize_imported_scene(
        path,
        vec![node],
        vec![0],
        vec![vec![prim]],
        vec![default_material("OFF_Material")],
        Vec::new(),
    ))
}

// ============================================================================
// Multi-Format Exporters (OBJ + MTL, Binary STL, ASCII PLY)
// ============================================================================

fn export_obj(scene: &LoadedScene, path: &Path) -> Result<(), String> {
    let mtl_path = path.with_extension("mtl");
    let mtl_name = mtl_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("materials.mtl");

    let mut mtl = String::from("# Mini-Blender MTL\n");
    for (i, m) in scene.materials.iter().enumerate() {
        let safe_name = m.name.replace(' ', "_");
        mtl.push_str(&format!("newmtl mat_{i}_{safe_name}\n"));
        mtl.push_str(&format!(
            "Kd {:.4} {:.4} {:.4}\n",
            m.base_color[0], m.base_color[1], m.base_color[2]
        ));
        mtl.push_str(&format!(
            "Ke {:.4} {:.4} {:.4}\n",
            m.emissive[0] * m.emissive_strength,
            m.emissive[1] * m.emissive_strength,
            m.emissive[2] * m.emissive_strength
        ));
        mtl.push_str(&format!("d {:.4}\n", m.base_color[3]));
        let ns = ((1.0 - m.roughness).clamp(0.0, 1.0).powi(2) * 1000.0).max(1.0);
        mtl.push_str(&format!("Ns {ns:.2}\n\n"));
    }
    std::fs::write(&mtl_path, mtl).map_err(|e| format!("Failed to write MTL: {e}"))?;

    let mut obj = format!("# Mini-Blender OBJ\nmtllib {mtl_name}\n");
    let mut v_off = 1usize;
    let mut vt_off = 1usize;
    let mut vn_off = 1usize;

    for node in &scene.nodes {
        if node.deleted || !node.visible {
            continue;
        }
        let Some(mi) = node.mesh_idx else { continue };
        let safe_node = node.name.replace(' ', "_");
        obj.push_str(&format!("o {safe_node}\n"));
        let nmat = node.world_matrix.inverse().transpose();

        for prim in &scene.meshes[mi] {
            if prim.positions.is_empty() || prim.indices.is_empty() {
                continue;
            }
            if let Some(mat_i) = prim.material_idx {
                if let Some(m) = scene.materials.get(mat_i) {
                    let safe_m = m.name.replace(' ', "_");
                    obj.push_str(&format!("usemtl mat_{mat_i}_{safe_m}\n"));
                }
            }
            for &p in &prim.positions {
                let wp = node.world_matrix.transform_point3(Vec3::from(p));
                // Convert Z-up -> Y-up OBJ
                obj.push_str(&format!("v {:.6} {:.6} {:.6}\n", wp.x, wp.z, -wp.y));
            }
            for &uv in &prim.uvs {
                obj.push_str(&format!("vt {:.6} {:.6}\n", uv[0], 1.0 - uv[1]));
            }
            for &n in &prim.normals {
                let wn = nmat.transform_vector3(Vec3::from(n)).normalize_or(Vec3::Z);
                obj.push_str(&format!("vn {:.6} {:.6} {:.6}\n", wn.x, wn.z, -wn.y));
            }
            for tri in prim.indices.chunks_exact(3) {
                let a = tri[0] as usize;
                let b = tri[1] as usize;
                let c = tri[2] as usize;
                obj.push_str(&format!(
                    "f {}/{}/{} {}/{}/{} {}/{}/{}\n",
                    v_off + a,
                    vt_off + a,
                    vn_off + a,
                    v_off + b,
                    vt_off + b,
                    vn_off + b,
                    v_off + c,
                    vt_off + c,
                    vn_off + c,
                ));
            }
            v_off += prim.positions.len();
            vt_off += prim.uvs.len();
            vn_off += prim.normals.len();
        }
    }
    std::fs::write(path, obj).map_err(|e| format!("Failed to write OBJ: {e}"))
}

fn export_stl(scene: &LoadedScene, path: &Path) -> Result<(), String> {
    let mut tris: Vec<([f32; 3], [f32; 3], [f32; 3])> = Vec::new();
    for node in &scene.nodes {
        if node.deleted || !node.visible {
            continue;
        }
        let Some(mi) = node.mesh_idx else { continue };
        for prim in &scene.meshes[mi] {
            for tri in prim.indices.chunks_exact(3) {
                let a: [f32; 3] = node
                    .world_matrix
                    .transform_point3(Vec3::from(prim.positions[tri[0] as usize]))
                    .into();
                let b: [f32; 3] = node
                    .world_matrix
                    .transform_point3(Vec3::from(prim.positions[tri[1] as usize]))
                    .into();
                let c: [f32; 3] = node
                    .world_matrix
                    .transform_point3(Vec3::from(prim.positions[tri[2] as usize]))
                    .into();
                tris.push((a, b, c));
            }
        }
    }
    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut header = [0u8; 80];
    let tag = b"Mini-Blender Binary STL";
    header[..tag.len()].copy_from_slice(tag);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for (a, b, c) in tris {
        let va = Vec3::from(a);
        let vb = Vec3::from(b);
        let vc = Vec3::from(c);
        let n = (vb - va).cross(vc - va).normalize_or(Vec3::Z);
        for v in [n.x, n.y, n.z, a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    std::fs::write(path, out).map_err(|e| format!("Failed to write STL: {e}"))
}

fn export_ply(scene: &LoadedScene, path: &Path) -> Result<(), String> {
    let mut verts: Vec<([f32; 3], [f32; 3], [u8; 3])> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for node in &scene.nodes {
        if node.deleted || !node.visible {
            continue;
        }
        let Some(mi) = node.mesh_idx else { continue };
        let nmat = node.world_matrix.inverse().transpose();
        for prim in &scene.meshes[mi] {
            let col = prim
                .material_idx
                .and_then(|i| scene.materials.get(i))
                .map(|m| {
                    [
                        (m.base_color[0].clamp(0.0, 1.0) * 255.0) as u8,
                        (m.base_color[1].clamp(0.0, 1.0) * 255.0) as u8,
                        (m.base_color[2].clamp(0.0, 1.0) * 255.0) as u8,
                    ]
                })
                .unwrap_or([200, 200, 200]);
            let base = verts.len() as u32;
            for (i, &p) in prim.positions.iter().enumerate() {
                let wp = node.world_matrix.transform_point3(Vec3::from(p));
                let n = prim.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
                let wn = nmat.transform_vector3(Vec3::from(n)).normalize_or(Vec3::Z);
                verts.push(([wp.x, wp.z, -wp.y], [wn.x, wn.z, -wn.y], col));
            }
            for tri in prim.indices.chunks_exact(3) {
                faces.push([base + tri[0], base + tri[1], base + tri[2]]);
            }
        }
    }
    let mut out = format!(
        "ply\nformat ascii 1.0\ncomment Mini-Blender Export\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nproperty float nx\nproperty float ny\nproperty float nz\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face {}\nproperty list uchar int vertex_indices\nend_header\n",
        verts.len(),
        faces.len()
    );
    for (p, n, c) in verts {
        out.push_str(&format!(
            "{:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {} {} {}\n",
            p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2]
        ));
    }
    for f in faces {
        out.push_str(&format!("3 {} {} {}\n", f[0], f[1], f[2]));
    }
    std::fs::write(path, out).map_err(|e| format!("Failed to write PLY: {e}"))
}
