use crate::scene::{CpuPrimitive, LoadedScene};
use eframe::egui;
use eframe::glow::{self, HasContext};
use glam::{Mat4, Vec3, Vec4};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadingMode {
    Wireframe,
    Solid,
    Material,
    Rendered,
    Sketch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoTool {
    Select,
    Move,
    Rotate,
    Scale,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct PointLight {
    pub enabled: bool,
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct RenderLightSettings {
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub intensity: f32,
    pub color: [f32; 3],
    pub fill_azimuth_deg: f32,
    pub fill_elevation_deg: f32,
    pub fill_intensity: f32,
    pub fill_color: [f32; 3],
    pub rim_azimuth_deg: f32,
    pub rim_elevation_deg: f32,
    pub rim_intensity: f32,
    pub rim_color: [f32; 3],
    pub point_lights: [PointLight; 2],
    pub env_reflection: f32,
    pub ambient: f32,
}

impl Default for RenderLightSettings {
    fn default() -> Self {
        Self {
            azimuth_deg: 45.0,
            elevation_deg: 48.0,
            intensity: 1.35,
            color: [1.0, 0.96, 0.90],
            fill_azimuth_deg: 215.0,
            fill_elevation_deg: 25.0,
            fill_intensity: 0.55,
            fill_color: [0.65, 0.80, 1.0],
            rim_azimuth_deg: 145.0,
            rim_elevation_deg: 32.0,
            rim_intensity: 0.65,
            rim_color: [0.95, 0.92, 1.0],
            point_lights: [
                PointLight {
                    enabled: false,
                    pos: [2.2, -1.8, 2.0],
                    color: [1.0, 0.68, 0.35],
                    intensity: 2.2,
                    range: 8.0,
                },
                PointLight {
                    enabled: false,
                    pos: [-2.2, 1.8, 1.8],
                    color: [0.35, 0.72, 1.0],
                    intensity: 2.0,
                    range: 8.0,
                },
            ],
            env_reflection: 0.45,
            ambient: 0.28,
        }
    }
}

impl RenderLightSettings {
    pub fn direction(&self) -> Vec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        Vec3::new(el.cos() * az.cos(), el.cos() * az.sin(), el.sin()).normalize()
    }

    pub fn fill_direction(&self) -> Vec3 {
        let az = self.fill_azimuth_deg.to_radians();
        let el = self.fill_elevation_deg.to_radians();
        Vec3::new(el.cos() * az.cos(), el.cos() * az.sin(), el.sin()).normalize()
    }

    pub fn rim_direction(&self) -> Vec3 {
        let az = self.rim_azimuth_deg.to_radians();
        let el = self.rim_elevation_deg.to_radians();
        Vec3::new(el.cos() * az.cos(), el.cos() * az.sin(), el.sin()).normalize()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoAxis {
    X,
    Y,
    Z,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_deg: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.65,
            pitch: 0.45,
            distance: 6.0,
            fov_deg: 40.0,
        }
    }
}

impl OrbitCamera {
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        let dir = Vec3::new(cp * self.yaw.cos(), cp * self.yaw.sin(), self.pitch.sin());
        self.target + dir * self.distance
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let eye = self.eye();
        let view = Mat4::look_at_rh(eye, self.target, Vec3::Z);
        let near = (self.distance * 0.005).max(0.01);
        let far = (self.distance * 40.0).max(200.0);
        let proj = Mat4::perspective_rh(self.fov_deg.to_radians(), aspect.max(0.1), near, far);
        proj * view
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.52, 1.52);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        let eye = self.eye();
        let forward = (self.target - eye).normalize_or_zero();
        let right = forward.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let speed = self.distance * 0.0016;
        self.target -= right * dx * speed;
        self.target += up * dy * speed;
    }

    pub fn zoom(&mut self, delta: f32) {
        let factor = (1.0 - delta * 0.0015).clamp(0.5, 1.8);
        self.distance = (self.distance * factor).clamp(0.05, 5000.0);
    }

    pub fn frame_bounds(&mut self, min_v: Vec3, max_v: Vec3) {
        let center = (min_v + max_v) * 0.5;
        let radius = ((max_v - min_v).length() * 0.5).max(0.1);
        self.target = center;
        self.distance = radius * 2.6;
    }

    pub fn world_to_screen(&self, wp: Vec3, rect: egui::Rect) -> Option<egui::Pos2> {
        let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
        let clip: Vec4 = self.view_proj(aspect) * Vec4::new(wp.x, wp.y, wp.z, 1.0);
        if clip.w <= 1e-4 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        let sx = rect.left() + (ndc.x * 0.5 + 0.5) * rect.width();
        let sy = rect.top() + (0.5 - ndc.y * 0.5) * rect.height();
        Some(egui::pos2(sx, sy))
    }

    pub fn screen_to_ray(&self, pos: egui::Pos2, rect: egui::Rect) -> (Vec3, Vec3) {
        let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
        let nx = ((pos.x - rect.left()) / rect.width().max(1.0)) * 2.0 - 1.0;
        let ny = 1.0 - ((pos.y - rect.top()) / rect.height().max(1.0)) * 2.0;
        let inv_vp = self.view_proj(aspect).inverse();
        let near_w = inv_vp * Vec4::new(nx, ny, -1.0, 1.0);
        let far_w = inv_vp * Vec4::new(nx, ny, 1.0, 1.0);
        let p0 = near_w.truncate() / near_w.w.max(1e-5);
        let p1 = far_w.truncate() / far_w.w.max(1e-5);
        (self.eye(), (p1 - p0).normalize_or_zero())
    }
}

/// Returns signed rotation radians matching the visual screen-space tangent of the ring
/// so dragging clockwise/along any ring (X, Y, Z) always rotates in the expected direction.
pub fn compute_ring_drag_angle(
    cam: &OrbitCamera,
    rect: egui::Rect,
    center: Vec3,
    axis: GizmoAxis,
    start_mouse: egui::Pos2,
    delta: egui::Vec2,
) -> f32 {
    let dir = match axis {
        GizmoAxis::X => Vec3::X,
        GizmoAxis::Y => Vec3::Y,
        GizmoAxis::Z => Vec3::Z,
    };
    let (ro, rd) = cam.screen_to_ray(start_mouse, rect);
    let denom = rd.dot(dir);
    let hit_vec = if denom.abs() > 1e-4 {
        let t = (center - ro).dot(dir) / denom;
        let p = ro + rd * t;
        (p - center).normalize_or_zero()
    } else {
        let (u, _) = ortho_basis(dir);
        u
    };
    // Tangent for positive right-handed rotation around `dir`: dir x hit_vec
    let tangent_3d = dir.cross(hit_vec).normalize_or_zero();
    if let (Some(p0), Some(p1)) = (
        cam.world_to_screen(center + hit_vec, rect),
        cam.world_to_screen(center + hit_vec + tangent_3d * 0.25, rect),
    ) {
        let screen_tan = (p1 - p0).normalized();
        if screen_tan.length_sq() > 0.1 {
            return delta.dot(screen_tan) * 0.015;
        }
    }
    delta.x * 0.012
}

/// Projects 2D mouse delta onto the screen-space direction of a 3D world axis (X, Y, or Z),
/// so dragging along any colored arrow/handle always moves/scales in that exact visual direction.
pub fn compute_axis_drag_amount(
    cam: &OrbitCamera,
    rect: egui::Rect,
    center: Vec3,
    axis: GizmoAxis,
    delta: egui::Vec2,
) -> f32 {
    let dir = match axis {
        GizmoAxis::X => Vec3::X,
        GizmoAxis::Y => Vec3::Y,
        GizmoAxis::Z => Vec3::Z,
    };
    let len = (cam.distance * 0.16).max(0.15);
    if let (Some(p0), Some(p1)) = (
        cam.world_to_screen(center, rect),
        cam.world_to_screen(center + dir * len, rect),
    ) {
        let screen_dir = p1 - p0;
        if screen_dir.length_sq() > 1.0 {
            let unit = screen_dir.normalized();
            return delta.dot(unit) * (cam.distance * 0.0025);
        }
    }
    delta.x * (cam.distance * 0.0025)
}

pub fn hit_test_gizmo(
    cam: &OrbitCamera,
    rect: egui::Rect,
    center: Vec3,
    tool: GizmoTool,
    gizmo_scale: f32,
    mouse: egui::Pos2,
) -> Option<GizmoAxis> {
    if tool == GizmoTool::Select {
        return None;
    }
    let len = (cam.distance * 0.16 * gizmo_scale).max(0.15);
    let axes = [
        (GizmoAxis::X, Vec3::X),
        (GizmoAxis::Y, Vec3::Y),
        (GizmoAxis::Z, Vec3::Z),
    ];

    let mut best: Option<(GizmoAxis, f32)> = None;
    match tool {
        GizmoTool::Move | GizmoTool::Scale => {
            let Some(p0) = cam.world_to_screen(center, rect) else {
                return None;
            };
            for (axis, dir) in axes {
                let Some(p1) = cam.world_to_screen(center + dir * len, rect) else {
                    continue;
                };
                let d = dist_point_to_segment(mouse, p0, p1);
                if d < 14.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some((axis, d));
                }
            }
        }
        GizmoTool::Rotate => {
            let r = len * 0.9;
            for (axis, dir) in axes {
                let (u, v) = ortho_basis(dir);
                let mut min_d = f32::INFINITY;
                let segs = 28;
                for i in 0..segs {
                    let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                    let w0 = center + (u * a0.cos() + v * a0.sin()) * r;
                    let w1 = center + (u * a1.cos() + v * a1.sin()) * r;
                    if let (Some(p0), Some(p1)) =
                        (cam.world_to_screen(w0, rect), cam.world_to_screen(w1, rect))
                    {
                        min_d = min_d.min(dist_point_to_segment(mouse, p0, p1));
                    }
                }
                if min_d < 12.0 && best.map(|(_, bd)| min_d < bd).unwrap_or(true) {
                    best = Some((axis, min_d));
                }
            }
        }
        GizmoTool::Select => {}
    }
    best.map(|(a, _)| a)
}

pub fn draw_gizmo_egui(
    painter: &egui::Painter,
    cam: &OrbitCamera,
    rect: egui::Rect,
    center: Vec3,
    tool: GizmoTool,
    gizmo_scale: f32,
    active_axis: Option<GizmoAxis>,
) {
    if tool == GizmoTool::Select {
        return;
    }
    let len = (cam.distance * 0.16 * gizmo_scale).max(0.15);
    let axes = [
        (GizmoAxis::X, Vec3::X, egui::Color32::from_rgb(235, 72, 72)),
        (GizmoAxis::Y, Vec3::Y, egui::Color32::from_rgb(88, 210, 88)),
        (GizmoAxis::Z, Vec3::Z, egui::Color32::from_rgb(82, 145, 245)),
    ];
    let hi = egui::Color32::from_rgb(255, 225, 70);

    match tool {
        GizmoTool::Move | GizmoTool::Scale => {
            let Some(p0) = cam.world_to_screen(center, rect) else {
                return;
            };
            for (axis, dir, base_col) in axes {
                let col = if active_axis == Some(axis) { hi } else { base_col };
                let Some(p1) = cam.world_to_screen(center + dir * len, rect) else {
                    continue;
                };
                painter.line_segment([p0, p1], egui::Stroke::new(3.0_f32, col));
                if tool == GizmoTool::Move {
                    let v = (p1 - p0).normalized();
                    let perp = egui::vec2(-v.y, v.x);
                    let tip = p1 + v * 6.0;
                    let l = p1 - v * 7.0 + perp * 5.0;
                    let r = p1 - v * 7.0 - perp * 5.0;
                    painter.add(egui::Shape::convex_polygon(
                        vec![tip, l, r],
                        col,
                        egui::Stroke::NONE,
                    ));
                } else {
                    painter.rect_filled(
                        egui::Rect::from_center_size(p1, egui::vec2(9.0, 9.0)),
                        1.0,
                        col,
                    );
                }
            }
            painter.circle_filled(p0, 4.5, egui::Color32::WHITE);
        }
        GizmoTool::Rotate => {
            let r = len * 0.9;
            for (axis, dir, base_col) in axes {
                let col = if active_axis == Some(axis) { hi } else { base_col };
                let (u, v) = ortho_basis(dir);
                let segs = 36;
                for i in 0..segs {
                    let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                    let w0 = center + (u * a0.cos() + v * a0.sin()) * r;
                    let w1 = center + (u * a1.cos() + v * a1.sin()) * r;
                    if let (Some(p0), Some(p1)) =
                        (cam.world_to_screen(w0, rect), cam.world_to_screen(w1, rect))
                    {
                        painter.line_segment([p0, p1], egui::Stroke::new(2.6_f32, col));
                    }
                }
            }
        }
        GizmoTool::Select => {}
    }
}

fn ortho_basis(n: Vec3) -> (Vec3, Vec3) {
    let up = if n.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let u = n.cross(up).normalize_or_zero();
    let v = n.cross(u).normalize_or_zero();
    (u, v)
}

fn dist_point_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-5 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

struct GpuMesh {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    index_count: i32,
    material_idx: Option<usize>,
}

pub struct GlRenderer {
    program: glow::Program,
    line_program: glow::Program,
    floor_program: glow::Program,
    grid_vao: glow::VertexArray,
    grid_vbo: glow::Buffer,
    grid_vertex_count: i32,
    floor_vao: glow::VertexArray,
    floor_vbo: glow::Buffer,
    meshes: Vec<Vec<GpuMesh>>,
    textures: Vec<glow::Texture>,
}

impl GlRenderer {
    pub fn new(gl: &glow::Context) -> Self {
        unsafe {
            let program = compile_program(gl, MESH_VS, MESH_FS);
            let line_program = compile_program(gl, LINE_VS, LINE_FS);
            let floor_program = compile_program(gl, FLOOR_VS, FLOOR_FS);

            let (grid_vao, grid_vbo, grid_vertex_count) = build_grid(gl);
            let (floor_vao, floor_vbo) = build_floor(gl);

            Self {
                program,
                line_program,
                floor_program,
                grid_vao,
                grid_vbo,
                grid_vertex_count,
                floor_vao,
                floor_vbo,
                meshes: Vec::new(),
                textures: Vec::new(),
            }
        }
    }

    pub fn upload_scene(&mut self, gl: &glow::Context, scene: &mut LoadedScene) {
        unsafe {
            for prims in self.meshes.drain(..) {
                for gm in prims {
                    gl.delete_vertex_array(gm.vao);
                    gl.delete_buffer(gm.vbo);
                    gl.delete_buffer(gm.ebo);
                }
            }
            for tex in self.textures.drain(..) {
                gl.delete_texture(tex);
            }

            for tex in &scene.textures {
                let id = gl.create_texture().unwrap();
                gl.bind_texture(glow::TEXTURE_2D, Some(id));
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR_MIPMAP_LINEAR as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::LINEAR as i32,
                );
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    tex.width as i32,
                    tex.height as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&tex.rgba)),
                );
                gl.generate_mipmap(glow::TEXTURE_2D);
                self.textures.push(id);
            }

            for mesh_prims in &scene.meshes {
                let mut gpu_prims = Vec::new();
                for prim in mesh_prims {
                    gpu_prims.push(upload_prim(gl, prim));
                }
                self.meshes.push(gpu_prims);
            }
        }
        scene.dirty_gpu = false;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        gl: &glow::Context,
        scene: Option<&LoadedScene>,
        cam: &OrbitCamera,
        aspect: f32,
        selected_node: Option<usize>,
        show_grid: bool,
        show_floor: bool,
        show_shadows: bool,
        wire_overlay: bool,
        shading: ShadingMode,
        bg: [f32; 3],
        clear_alpha: f32,
        light: &RenderLightSettings,
    ) {
        let vp = cam.view_proj(aspect);
        let eye = cam.eye();
        let wireframe = shading == ShadingMode::Wireframe;
        let ldir = light.direction();
        let fdir = light.fill_direction();
        let rdir = light.rim_direction();

        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.clear_color(bg[0], bg[1], bg[2], clear_alpha);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

            if (show_floor || show_shadows) && clear_alpha > 0.01 && !wireframe {
                let (sc_cx, sc_cy, sc_r, floor_z) = if let Some(sc) = scene {
                    let c = (sc.bounds_min + sc.bounds_max) * 0.5;
                    let r = ((sc.bounds_max.x - sc.bounds_min.x)
                        .hypot(sc.bounds_max.y - sc.bounds_min.y)
                        * 0.55)
                        .max(0.5);
                    (c.x, c.y, r, sc.bounds_min.z.min(0.0) - 0.004)
                } else {
                    (0.0, 0.0, 1.0, -0.004)
                };
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
                gl.use_program(Some(self.floor_program));
                let f_vp = gl.get_uniform_location(self.floor_program, "u_vp");
                let f_eye = gl.get_uniform_location(self.floor_program, "u_eye");
                let f_bg = gl.get_uniform_location(self.floor_program, "u_bg");
                let f_sh = gl.get_uniform_location(self.floor_program, "u_shadow");
                let f_fz = gl.get_uniform_location(self.floor_program, "u_floor_z");
                let f_flags = gl.get_uniform_location(self.floor_program, "u_flags");
                gl.uniform_matrix_4_f32_slice(f_vp.as_ref(), false, &vp.to_cols_array());
                gl.uniform_3_f32(f_eye.as_ref(), eye.x, eye.y, eye.z);
                gl.uniform_3_f32(f_bg.as_ref(), bg[0], bg[1], bg[2]);
                gl.uniform_3_f32(f_sh.as_ref(), sc_cx, sc_cy, sc_r);
                gl.uniform_1_f32(f_fz.as_ref(), floor_z);
                gl.uniform_2_f32(
                    f_flags.as_ref(),
                    if show_floor { 1.0 } else { 0.0 },
                    if show_shadows { 1.0 } else { 0.0 },
                );
                gl.bind_vertex_array(Some(self.floor_vao));
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }

            if show_grid && shading != ShadingMode::Rendered {
                gl.use_program(Some(self.line_program));
                let loc_vp = gl.get_uniform_location(self.line_program, "u_vp");
                gl.uniform_matrix_4_f32_slice(loc_vp.as_ref(), false, &vp.to_cols_array());
                gl.bind_vertex_array(Some(self.grid_vao));
                gl.draw_arrays(glow::LINES, 0, self.grid_vertex_count);
            }

            let Some(scene) = scene else { return };

            gl.use_program(Some(self.program));
            let loc_vp = gl.get_uniform_location(self.program, "u_vp");
            let loc_model = gl.get_uniform_location(self.program, "u_model");
            let loc_eye = gl.get_uniform_location(self.program, "u_eye");
            let loc_base = gl.get_uniform_location(self.program, "u_base_color");
            let loc_emissive = gl.get_uniform_location(self.program, "u_emissive");
            let loc_pbr = gl.get_uniform_location(self.program, "u_pbr");
            let loc_extra = gl.get_uniform_location(self.program, "u_shader_extra");
            let loc_light_dir = gl.get_uniform_location(self.program, "u_light_dir");
            let loc_light_col = gl.get_uniform_location(self.program, "u_light_col");
            let loc_fill_dir = gl.get_uniform_location(self.program, "u_fill_dir");
            let loc_fill_col = gl.get_uniform_location(self.program, "u_fill_col");
            let loc_rim_dir = gl.get_uniform_location(self.program, "u_rim_dir");
            let loc_rim_col = gl.get_uniform_location(self.program, "u_rim_col");
            let loc_pt0_pos = gl.get_uniform_location(self.program, "u_pt0_pos");
            let loc_pt0_col = gl.get_uniform_location(self.program, "u_pt0_col");
            let loc_pt1_pos = gl.get_uniform_location(self.program, "u_pt1_pos");
            let loc_pt1_col = gl.get_uniform_location(self.program, "u_pt1_col");
            let loc_env = gl.get_uniform_location(self.program, "u_env");
            let loc_sel = gl.get_uniform_location(self.program, "u_selected");
            let loc_has_tex = gl.get_uniform_location(self.program, "u_has_tex");
            let loc_outline = gl.get_uniform_location(self.program, "u_outline_extrude");
            let loc_sketch = gl.get_uniform_location(self.program, "u_sketch_mode");

            gl.uniform_matrix_4_f32_slice(loc_vp.as_ref(), false, &vp.to_cols_array());
            gl.uniform_3_f32(loc_eye.as_ref(), eye.x, eye.y, eye.z);
            gl.uniform_3_f32(loc_light_dir.as_ref(), ldir.x, ldir.y, ldir.z);
            gl.uniform_4_f32(
                loc_light_col.as_ref(),
                light.color[0],
                light.color[1],
                light.color[2],
                light.intensity,
            );
            gl.uniform_3_f32(loc_fill_dir.as_ref(), fdir.x, fdir.y, fdir.z);
            gl.uniform_4_f32(
                loc_fill_col.as_ref(),
                light.fill_color[0],
                light.fill_color[1],
                light.fill_color[2],
                light.fill_intensity,
            );
            gl.uniform_3_f32(loc_rim_dir.as_ref(), rdir.x, rdir.y, rdir.z);
            gl.uniform_4_f32(
                loc_rim_col.as_ref(),
                light.rim_color[0],
                light.rim_color[1],
                light.rim_color[2],
                light.rim_intensity,
            );
            let p0 = &light.point_lights[0];
            gl.uniform_4_f32(loc_pt0_pos.as_ref(), p0.pos[0], p0.pos[1], p0.pos[2], p0.range);
            gl.uniform_4_f32(
                loc_pt0_col.as_ref(),
                p0.color[0],
                p0.color[1],
                p0.color[2],
                if p0.enabled { p0.intensity } else { 0.0 },
            );
            let p1 = &light.point_lights[1];
            gl.uniform_4_f32(loc_pt1_pos.as_ref(), p1.pos[0], p1.pos[1], p1.pos[2], p1.range);
            gl.uniform_4_f32(
                loc_pt1_col.as_ref(),
                p1.color[0],
                p1.color[1],
                p1.color[2],
                if p1.enabled { p1.intensity } else { 0.0 },
            );
            let env_mult = if shading == ShadingMode::Rendered {
                light.env_reflection * 1.45
            } else {
                light.env_reflection
            };
            gl.uniform_2_f32(loc_env.as_ref(), env_mult, light.ambient);

            if wireframe {
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::LINE);
            } else {
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
            }

            let is_sketch = shading == ShadingMode::Sketch;
            if is_sketch {
                let diag = (scene.bounds_max - scene.bounds_min).length().max(0.5);
                let outline_ext = diag * 0.0055;
                gl.enable(glow::CULL_FACE);
                gl.cull_face(glow::FRONT);
                gl.uniform_1_f32(loc_outline.as_ref(), outline_ext);
                gl.uniform_1_f32(loc_sketch.as_ref(), 2.0);
                gl.uniform_1_f32(loc_sel.as_ref(), 0.0);
                gl.uniform_1_i32(loc_has_tex.as_ref(), 0);
                for node in &scene.nodes {
                    if !node.visible || node.deleted {
                        continue;
                    }
                    let Some(mi) = node.mesh_idx else { continue };
                    let Some(gpu_prims) = self.meshes.get(mi) else { continue };
                    gl.uniform_matrix_4_f32_slice(
                        loc_model.as_ref(),
                        false,
                        &node.world_matrix.to_cols_array(),
                    );
                    for gm in gpu_prims {
                        gl.bind_vertex_array(Some(gm.vao));
                        gl.draw_elements(glow::TRIANGLES, gm.index_count, glow::UNSIGNED_INT, 0);
                    }
                }
                gl.disable(glow::CULL_FACE);
            }

            gl.uniform_1_f32(loc_outline.as_ref(), 0.0);
            gl.uniform_1_f32(loc_sketch.as_ref(), if is_sketch { 1.0 } else { 0.0 });

            for (ni, node) in scene.nodes.iter().enumerate() {
                if !node.visible || node.deleted {
                    continue;
                }
                let Some(mi) = node.mesh_idx else { continue };
                let Some(gpu_prims) = self.meshes.get(mi) else {
                    continue;
                };
                gl.uniform_matrix_4_f32_slice(
                    loc_model.as_ref(),
                    false,
                    &node.world_matrix.to_cols_array(),
                );
                let is_sel = selected_node
                    .map(|s| s == ni || is_descendant_of(scene, ni, s))
                    .unwrap_or(false)
                    && shading != ShadingMode::Rendered;
                gl.uniform_1_f32(loc_sel.as_ref(), if is_sel { 1.0 } else { 0.0 });

                for gm in gpu_prims {
                    let mat = gm.material_idx.and_then(|idx| scene.materials.get(idx));
                    let (base, metallic, rough, specular, clearcoat, rim, reflect, emissive, tex_idx) =
                        match (shading, mat) {
                            (ShadingMode::Solid, _) => (
                                [0.72, 0.74, 0.77, 1.0],
                                0.0,
                                0.55,
                                0.5,
                                0.0,
                                0.0,
                                0.15,
                                [0.0; 3],
                                None,
                            ),
                            (_, Some(m)) => (
                                m.base_color,
                                m.metallic,
                                m.roughness,
                                m.specular,
                                m.clearcoat,
                                m.rim_strength,
                                m.reflect_boost,
                                [
                                    m.emissive[0] * m.emissive_strength,
                                    m.emissive[1] * m.emissive_strength,
                                    m.emissive[2] * m.emissive_strength,
                                ],
                                m.texture_idx,
                            ),
                            (_, None) => (
                                [0.78, 0.78, 0.80, 1.0],
                                0.0,
                                0.5,
                                0.5,
                                0.0,
                                0.0,
                                0.25,
                                [0.0; 3],
                                None,
                            ),
                        };

                    gl.uniform_4_f32(loc_base.as_ref(), base[0], base[1], base[2], base[3]);
                    gl.uniform_3_f32(loc_emissive.as_ref(), emissive[0], emissive[1], emissive[2]);
                    gl.uniform_2_f32(loc_pbr.as_ref(), metallic, rough);
                    gl.uniform_4_f32(loc_extra.as_ref(), specular, clearcoat, rim, reflect);

                    if let Some(ti) = tex_idx.and_then(|i| self.textures.get(i)) {
                        gl.active_texture(glow::TEXTURE0);
                        gl.bind_texture(glow::TEXTURE_2D, Some(*ti));
                        gl.uniform_1_i32(loc_has_tex.as_ref(), 1);
                    } else {
                        gl.uniform_1_i32(loc_has_tex.as_ref(), 0);
                    }

                    gl.bind_vertex_array(Some(gm.vao));
                    gl.draw_elements(glow::TRIANGLES, gm.index_count, glow::UNSIGNED_INT, 0);
                }
            }

            gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);

            if wire_overlay && !wireframe {
                gl.enable(glow::POLYGON_OFFSET_LINE);
                gl.polygon_offset(-1.0, -1.0);
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::LINE);
                gl.uniform_1_f32(loc_sketch.as_ref(), 2.0);
                gl.uniform_1_f32(loc_sel.as_ref(), 0.0);
                gl.uniform_1_i32(loc_has_tex.as_ref(), 0);
                for node in &scene.nodes {
                    if !node.visible || node.deleted {
                        continue;
                    }
                    let Some(mi) = node.mesh_idx else { continue };
                    let Some(gpu_prims) = self.meshes.get(mi) else { continue };
                    gl.uniform_matrix_4_f32_slice(
                        loc_model.as_ref(),
                        false,
                        &node.world_matrix.to_cols_array(),
                    );
                    for gm in gpu_prims {
                        gl.bind_vertex_array(Some(gm.vao));
                        gl.draw_elements(glow::TRIANGLES, gm.index_count, glow::UNSIGNED_INT, 0);
                    }
                }
                gl.disable(glow::POLYGON_OFFSET_LINE);
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
            }

            gl.bind_vertex_array(None);
        }
    }
}

fn is_descendant_of(scene: &LoadedScene, mut node: usize, ancestor: usize) -> bool {
    while let Some(p) = scene.nodes.get(node).and_then(|n| n.parent) {
        if p == ancestor {
            return true;
        }
        node = p;
    }
    false
}

unsafe fn upload_prim(gl: &glow::Context, prim: &CpuPrimitive) -> GpuMesh {
    let mut interleaved = Vec::with_capacity(prim.positions.len() * 8);
    for i in 0..prim.positions.len() {
        let p = prim.positions[i];
        let n = prim.normals[i];
        let uv = prim.uvs[i];
        interleaved.extend_from_slice(&[p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1]]);
    }

    let vao = gl.create_vertex_array().unwrap();
    let vbo = gl.create_buffer().unwrap();
    let ebo = gl.create_buffer().unwrap();

    gl.bind_vertex_array(Some(vao));

    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let v_bytes = std::slice::from_raw_parts(
        interleaved.as_ptr() as *const u8,
        interleaved.len() * std::mem::size_of::<f32>(),
    );
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, v_bytes, glow::STATIC_DRAW);

    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
    let i_bytes = std::slice::from_raw_parts(
        prim.indices.as_ptr() as *const u8,
        prim.indices.len() * std::mem::size_of::<u32>(),
    );
    gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, i_bytes, glow::STATIC_DRAW);

    let stride = 8 * std::mem::size_of::<f32>() as i32;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(
        1,
        3,
        glow::FLOAT,
        false,
        stride,
        3 * std::mem::size_of::<f32>() as i32,
    );
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_f32(
        2,
        2,
        glow::FLOAT,
        false,
        stride,
        6 * std::mem::size_of::<f32>() as i32,
    );

    gl.bind_vertex_array(None);

    GpuMesh {
        vao,
        vbo,
        ebo,
        index_count: prim.indices.len() as i32,
        material_idx: prim.material_idx,
    }
}

unsafe fn build_grid(gl: &glow::Context) -> (glow::VertexArray, glow::Buffer, i32) {
    let mut data: Vec<f32> = Vec::new();
    let half = 20;
    for i in -half..=half {
        let f = i as f32;
        if i == 0 {
            continue;
        }
        let c = if i % 5 == 0 { 0.34 } else { 0.27 };
        data.extend_from_slice(&[f, -half as f32, 0.0, c, c, c]);
        data.extend_from_slice(&[f, half as f32, 0.0, c, c, c]);
        data.extend_from_slice(&[-half as f32, f, 0.0, c, c, c]);
        data.extend_from_slice(&[half as f32, f, 0.0, c, c, c]);
    }
    // X axis (red), Y axis (green), Z axis (blue)
    data.extend_from_slice(&[-half as f32, 0.0, 0.0, 0.78, 0.24, 0.24]);
    data.extend_from_slice(&[half as f32, 0.0, 0.0, 0.78, 0.24, 0.24]);
    data.extend_from_slice(&[0.0, -half as f32, 0.0, 0.28, 0.72, 0.28]);
    data.extend_from_slice(&[0.0, half as f32, 0.0, 0.28, 0.72, 0.28]);
    data.extend_from_slice(&[0.0, 0.0, 0.0, 0.28, 0.48, 0.88]);
    data.extend_from_slice(&[0.0, 0.0, 4.0, 0.28, 0.48, 0.88]);

    let count = (data.len() / 6) as i32;
    let vao = gl.create_vertex_array().unwrap();
    let vbo = gl.create_buffer().unwrap();
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let bytes = std::slice::from_raw_parts(
        data.as_ptr() as *const u8,
        data.len() * std::mem::size_of::<f32>(),
    );
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
    let stride = 6 * std::mem::size_of::<f32>() as i32;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(
        1,
        3,
        glow::FLOAT,
        false,
        stride,
        3 * std::mem::size_of::<f32>() as i32,
    );
    gl.bind_vertex_array(None);
    (vao, vbo, count)
}

unsafe fn compile_program(gl: &glow::Context, vs_src: &str, fs_src: &str) -> glow::Program {
    let vs = gl.create_shader(glow::VERTEX_SHADER).unwrap();
    gl.shader_source(vs, vs_src);
    gl.compile_shader(vs);

    let fs = gl.create_shader(glow::FRAGMENT_SHADER).unwrap();
    gl.shader_source(fs, fs_src);
    gl.compile_shader(fs);

    let prog = gl.create_program().unwrap();
    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    prog
}

const MESH_VS: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in vec3 a_norm;
layout (location = 2) in vec2 a_uv;

uniform mat4 u_vp;
uniform mat4 u_model;
uniform float u_outline_extrude;

out vec3 v_world_pos;
out vec3 v_norm;
out vec2 v_uv;

void main() {
    vec3 local_pos = a_pos + normalize(a_norm) * u_outline_extrude;
    vec4 wp = u_model * vec4(local_pos, 1.0);
    v_world_pos = wp.xyz;
    v_norm = mat3(transpose(inverse(u_model))) * a_norm;
    v_uv = a_uv;
    gl_Position = u_vp * wp;
}
"#;

const MESH_FS: &str = r#"#version 330 core
in vec3 v_world_pos;
in vec3 v_norm;
in vec2 v_uv;

uniform vec3 u_eye;
uniform vec4 u_base_color;
uniform vec3 u_emissive;
uniform vec2 u_pbr;
uniform vec4 u_shader_extra; // x=specular, y=clearcoat, z=rim, w=reflect_boost
uniform vec3 u_light_dir;
uniform vec4 u_light_col;    // rgb + intensity
uniform vec3 u_fill_dir;
uniform vec4 u_fill_col;     // rgb + intensity
uniform vec3 u_rim_dir;
uniform vec4 u_rim_col;      // rgb + intensity
uniform vec4 u_pt0_pos;      // xyz + range
uniform vec4 u_pt0_col;      // rgb + intensity
uniform vec4 u_pt1_pos;      // xyz + range
uniform vec4 u_pt1_col;      // rgb + intensity
uniform vec2 u_env;          // x=env_reflection, y=ambient
uniform float u_selected;
uniform int u_has_tex;
uniform sampler2D u_tex;
uniform float u_sketch_mode; // 0=PBR, 1=Toon/Sketch, 2=Ink Outline Pass

out vec4 frag_color;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

void main() {
    if (u_sketch_mode > 1.5) {
        frag_color = vec4(0.10, 0.12, 0.16, 1.0);
        return;
    }
    vec3 N = normalize(v_norm);
    vec3 V = normalize(u_eye - v_world_pos);
    vec3 L = normalize(u_light_dir);
    vec3 H = normalize(L + V);
    vec3 R = reflect(-V, N);

    vec3 albedo = u_base_color.rgb;
    if (u_has_tex == 1) {
        albedo *= texture(u_tex, v_uv).rgb;
    }

    float metallic = u_pbr.x;
    float rough = clamp(u_pbr.y, 0.05, 1.0);
    float spec_amt = u_shader_extra.x;
    float clearcoat = u_shader_extra.y;
    float rim_str = u_shader_extra.z;
    float refl_boost = u_shader_extra.w;

    float diff = max(dot(N, L), 0.0);
    float hemi = 0.5 + 0.5 * N.z;
    vec3 env_sky = mix(vec3(0.14, 0.16, 0.20), vec3(0.55, 0.62, 0.72), 0.5 + 0.5 * R.z);
    vec3 ambient = mix(vec3(0.16, 0.17, 0.20), vec3(0.48, 0.52, 0.58), hemi) * albedo * (0.6 + u_env.y);

    float shininess = mix(160.0, 6.0, rough);
    float spec_pow = pow(max(dot(N, H), 0.0), shininess);
    vec3 spec_col = mix(vec3(0.08 * spec_amt), albedo, metallic);

    // Clearcoat sharp highlight
    float coat_pow = pow(max(dot(N, H), 0.0), 180.0) * clearcoat;

    // Fresnel / environment reflection
    float fresnel = pow(1.0 - max(dot(N, V), 0.0), 3.0);
    vec3 env_refl = env_sky * mix(0.06, 0.85, metallic) * (u_env.x + refl_boost) * (0.35 + 0.65 * fresnel);

    vec3 key = (albedo * (1.0 - metallic * 0.55) * diff + spec_col * spec_pow * (0.5 + spec_amt)) * u_light_col.rgb * u_light_col.a;
    float fdiff = max(dot(N, normalize(u_fill_dir)), 0.0);
    vec3 fill = albedo * (1.0 - metallic * 0.5) * fdiff * u_fill_col.rgb * u_fill_col.a;
    vec3 RL = normalize(u_rim_dir);
    float rdiff = max(dot(N, RL), 0.0);
    vec3 rim_light = (albedo * rdiff * 0.4 + vec3(pow(max(dot(N, normalize(RL + V)), 0.0), shininess)) * 0.6) * u_rim_col.rgb * u_rim_col.a * (0.35 + 0.65 * fresnel);

    vec3 pts = vec3(0.0);
    if (u_pt0_col.a > 0.001) {
        vec3 to0 = u_pt0_pos.xyz - v_world_pos;
        float d0 = length(to0);
        float att0 = clamp(1.0 - d0 / max(u_pt0_pos.w, 0.1), 0.0, 1.0);
        att0 = att0 * att0;
        vec3 L0 = to0 / max(d0, 0.0001);
        float ndl0 = max(dot(N, L0), 0.0);
        float sp0 = pow(max(dot(N, normalize(L0 + V)), 0.0), shininess);
        pts += (albedo * (1.0 - metallic * 0.5) * ndl0 + spec_col * sp0) * u_pt0_col.rgb * u_pt0_col.a * att0;
    }
    if (u_pt1_col.a > 0.001) {
        vec3 to1 = u_pt1_pos.xyz - v_world_pos;
        float d1 = length(to1);
        float att1 = clamp(1.0 - d1 / max(u_pt1_pos.w, 0.1), 0.0, 1.0);
        att1 = att1 * att1;
        vec3 L1 = to1 / max(d1, 0.0001);
        float ndl1 = max(dot(N, L1), 0.0);
        float sp1 = pow(max(dot(N, normalize(L1 + V)), 0.0), shininess);
        pts += (albedo * (1.0 - metallic * 0.5) * ndl1 + spec_col * sp1) * u_pt1_col.rgb * u_pt1_col.a * att1;
    }

    vec3 color = ambient + key + fill + rim_light + pts + env_refl + vec3(coat_pow) * u_light_col.rgb + env_sky * fresnel * rim_str + u_emissive;

    if (u_sketch_mode > 0.5) {
        // 4-band Cel / Toon quantization + stylized specular + hand-painted paper grain + shadow hatching
        float ndotl = dot(N, L);
        float band = ndotl > 0.60 ? 1.12 : (ndotl > 0.22 ? 0.90 : (ndotl > -0.15 ? 0.70 : 0.50));
        float toon_spec = smoothstep(0.88, 0.94, max(dot(N, H), 0.0)) * (1.0 - rough * 0.7) * 0.35;
        vec3 shadow_tint = ndotl < -0.15 ? vec3(0.84, 0.88, 0.98) : vec3(1.0);
        float grain = (hash21(floor(gl_FragCoord.xy * 0.5)) - 0.5) * 0.045;
        float hatch = 1.0;
        if (ndotl < -0.10) {
            float line1 = abs(sin((gl_FragCoord.x + gl_FragCoord.y) * 0.42));
            hatch = mix(0.84, 1.0, smoothstep(0.12, 0.32, line1));
        }
        float ink_rim = smoothstep(0.64, 0.90, 1.0 - max(dot(N, V), 0.0));
        color = (albedo * band * shadow_tint * hatch + vec3(toon_spec + grain)) * u_light_col.rgb + u_emissive;
        color = mix(color, vec3(0.08, 0.10, 0.14), ink_rim * 0.72);
    }

    if (u_selected > 0.5) {
        float rim = 1.0 - max(dot(N, V), 0.0);
        color = mix(color, vec3(0.95, 0.55, 0.16), 0.20 + 0.45 * pow(rim, 2.0));
    }

    // Reinhard-ish soft tone + sRGB gamma
    color = color / (color + vec3(0.85));
    color = pow(max(color, vec3(0.0)), vec3(1.0 / 2.2));
    frag_color = vec4(color, u_base_color.a);
}
"#;

const LINE_VS: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in vec3 a_col;
uniform mat4 u_vp;
out vec3 v_col;
void main() {
    v_col = a_col;
    gl_Position = u_vp * vec4(a_pos, 1.0);
}
"#;

const LINE_FS: &str = r#"#version 330 core
in vec3 v_col;
out vec4 frag_color;
void main() {
    frag_color = vec4(v_col, 1.0);
}
"#;


unsafe fn build_floor(gl: &glow::Context) -> (glow::VertexArray, glow::Buffer) {
    let s = 40.0f32;
    let verts: [f32; 12] = [-s, -s, s, -s, s, s, -s, -s, s, s, -s, s];
    let vao = gl.create_vertex_array().unwrap();
    let vbo = gl.create_buffer().unwrap();
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let bytes = std::slice::from_raw_parts(
        verts.as_ptr() as *const u8,
        verts.len() * std::mem::size_of::<f32>(),
    );
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 2 * std::mem::size_of::<f32>() as i32, 0);
    gl.bind_vertex_array(None);
    (vao, vbo)
}

const FLOOR_VS: &str = r#"#version 330 core
layout (location = 0) in vec2 a_xy;
uniform mat4 u_vp;
uniform float u_floor_z;
out vec3 v_world;
void main() {
    vec3 wp = vec3(a_xy.x, a_xy.y, u_floor_z);
    v_world = wp;
    gl_Position = u_vp * vec4(wp, 1.0);
}
"#;

const FLOOR_FS: &str = r#"#version 330 core
in vec3 v_world;
uniform vec3 u_eye;
uniform vec3 u_bg;
uniform vec3 u_shadow; // xy=center, z=radius
uniform vec2 u_flags;  // x=show_floor, y=show_shadows
out vec4 frag_color;
void main() {
    float dist_cam = length(v_world.xy - u_shadow.xy);
    float fade = 1.0 - smoothstep(u_shadow.z * 2.5, u_shadow.z * 9.0, dist_cam);
    float sh_d = length(v_world.xy - u_shadow.xy) / max(u_shadow.z, 0.2);
    float shadow = mix(1.0, smoothstep(0.15, 1.35, sh_d), 0.58 * u_flags.y);
    vec3 floor_col = mix(u_bg * 0.85, u_bg * 1.15 + vec3(0.03), 0.5) * shadow;
    float alpha = max(u_flags.x * 0.65 * fade, (1.0 - shadow) * 0.85);
    if (alpha < 0.005) discard;
    frag_color = vec4(floor_col, alpha);
}
"#;
