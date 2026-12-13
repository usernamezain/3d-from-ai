#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod history;
mod io_formats;
mod project;
mod scene;
mod viewport;

use config::{AppConfig, ModelLibrary};
use eframe::egui;
use glam::{EulerRot, Quat, Vec3};
use history::{Command, NodeTransform, UndoStack};
use scene::{LoadedScene, ShaderPreset, Text3DProps};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use viewport::{
    compute_axis_drag_amount, compute_ring_drag_angle, draw_gizmo_egui, hit_test_gizmo, GizmoAxis,
    GizmoTool, GlRenderer, OrbitCamera, RenderLightSettings, ShadingMode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppMode {
    View,
    Edit,
    Render,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PropTab {
    Transform,
    Text,
    Material,
    LightRender,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModalOp {
    Grab,
    Rotate,
    Scale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AxisLock {
    None,
    X,
    Y,
    Z,
}

struct ModalTransform {
    op: ModalOp,
    axis: AxisLock,
    node_idx: usize,
    start_mouse: egui::Pos2,
    initial: NodeTransform,
}

struct GizmoDrag {
    tool: GizmoTool,
    axis: GizmoAxis,
    node_idx: usize,
    start_mouse: egui::Pos2,
    initial: NodeTransform,
}

struct SequenceExportState {
    folder: PathBuf,
    total_frames: usize,
    current_frame: usize,
    is_turntable: bool,
    start_yaw: f32,
}

struct MiniBlenderApp {
    workspace_root: PathBuf,
    config_path: PathBuf,
    library_path: PathBuf,
    config: AppConfig,
    library: ModelLibrary,
    new_folder_input: String,
    lib_filter: String,
    outliner_filter: String,

    scene: Option<LoadedScene>,
    selected_node: Option<usize>,
    prop_tab: PropTab,
    history: UndoStack,
    camera: OrbitCamera,
    gl_renderer: Arc<Mutex<Option<GlRenderer>>>,

    // Drag edit snapshot for properties panel
    edit_snapshot: Option<(usize, NodeTransform)>,
    modal: Option<ModalTransform>,
    gizmo_drag: Option<GizmoDrag>,

    // Modes & Tool Options
    mode: AppMode,
    active_tool: GizmoTool,
    shading: ShadingMode,
    snap_enabled: bool,
    snap_move: f32,
    snap_rot: f32,
    snap_scale: f32,
    gizmo_scale: f32,
    group_locked: bool,
    append_on_click: bool,
    turntable: bool,
    show_floor: bool,
    show_shadows: bool,
    wire_overlay: bool,
    bg_preset: String,
    transparent_png: bool,
    isolated_saved: Option<Vec<bool>>,
    renaming_node: Option<(usize, String)>,
    pending_png_capture: Option<PathBuf>,
    sequence_export: Option<SequenceExportState>,
    light: RenderLightSettings,
    custom_shaders: Vec<ShaderPreset>,
    new_shader_name: String,
    shaders_path: PathBuf,

    // Animation playback
    active_clip: usize,
    anim_time: f32,
    playing: bool,
    playback_speed: f32,
    pingpong_dir: f32,
    cam_anim_enabled: bool,

    // UI dialogs & status
    show_prefs: bool,
    show_library_panel: bool,
    show_keyframe_editor: bool,
    keyframe_filter: u8,
    status_msg: String,
}

impl MiniBlenderApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let workspace_root = detect_workspace_root();
        let config_path = workspace_root.join("mini-blender-config.json");
        let library_path = workspace_root.join("library.json");
        let shaders_path = workspace_root.join("custom_shaders.json");
        let config = AppConfig::load_or_create(&config_path);
        let library = ModelLibrary::load_or_scan(&library_path, &workspace_root);
        let custom_shaders: Vec<ShaderPreset> = std::fs::read_to_string(&shaders_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        apply_blender_style(&cc.egui_ctx, &config);

        let gl_renderer = if let Some(gl) = &cc.gl {
            Arc::new(Mutex::new(Some(GlRenderer::new(gl))))
        } else {
            Arc::new(Mutex::new(None))
        };

        let mut app = Self {
            workspace_root,
            config_path,
            library_path,
            config,
            library,
            new_folder_input: String::new(),
            lib_filter: String::new(),
            outliner_filter: String::new(),
            scene: None,
            selected_node: None,
            prop_tab: PropTab::Transform,
            history: UndoStack::default(),
            camera: OrbitCamera::default(),
            gl_renderer,
            edit_snapshot: None,
            modal: None,
            gizmo_drag: None,
            mode: AppMode::Edit,
            active_tool: GizmoTool::Move,
            shading: ShadingMode::Material,
            snap_enabled: false,
            snap_move: 0.25,
            snap_rot: 15.0,
            snap_scale: 0.1,
            gizmo_scale: 1.0,
            group_locked: false,
            append_on_click: false,
            turntable: false,
            show_floor: false,
            show_shadows: true,
            wire_overlay: false,
            bg_preset: "Studio Dark".into(),
            transparent_png: false,
            isolated_saved: None,
            renaming_node: None,
            pending_png_capture: None,
            sequence_export: None,
            light: RenderLightSettings::default(),
            custom_shaders,
            new_shader_name: "MyCustomShader".into(),
            shaders_path,
            active_clip: 0,
            anim_time: 0.0,
            playing: false,
            playback_speed: 1.0,
            pingpong_dir: 1.0,
            cam_anim_enabled: false,
            show_prefs: false,
            show_library_panel: true,
            show_keyframe_editor: false,
            keyframe_filter: 0,
            status_msg: "Ready — select a model from the Library".into(),
        };

        if let Some(first) = app.library.entries.first().cloned() {
            app.load_model_path(&first.glb_path, false);
        }
        app
    }

    fn load_model_path(&mut self, path_str: &str, append: bool) {
        let p = PathBuf::from(path_str);
        if p.extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("mbproj"))
            .unwrap_or(false)
        {
            match project::load_project(&p) {
                Ok((sc, cam, light, vp)) => {
                    self.camera = cam;
                    self.light = light;
                    self.bg_preset = vp.bg_preset;
                    self.config.theme.bg_viewport = vp.bg_color;
                    self.config.theme.show_grid = vp.show_grid;
                    self.show_floor = vp.show_floor;
                    self.show_shadows = vp.show_shadows;
                    self.snap_enabled = vp.snap_enabled;
                    self.snap_move = vp.snap_move;
                    self.snap_rot = vp.snap_rot;
                    self.snap_scale = vp.snap_scale;
                    self.selected_node = sc.roots.first().copied();
                    self.history.clear();
                    self.modal = None;
                    self.gizmo_drag = None;
                    self.active_clip = 0;
                    self.anim_time = 0.0;
                    self.playing = false;
                    self.status_msg = format!("Loaded project '{}'", sc.name);
                    self.scene = Some(sc);
                }
                Err(e) => self.status_msg = e,
            }
            return;
        }
        if append {
            if let Some(sc) = &mut self.scene {
                let is_gltf = p
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"))
                    .unwrap_or(false);
                if is_gltf {
                    match sc.append_gltf(&p) {
                        Ok(new_root) => {
                            self.camera.frame_bounds(sc.bounds_min, sc.bounds_max);
                            self.selected_node = Some(new_root);
                            self.status_msg = format!(
                                "Appended '{}' ({} total parts)",
                                sc.nodes[new_root].name,
                                sc.nodes.len()
                            );
                            return;
                        }
                        Err(e) => {
                            self.status_msg = e;
                            return;
                        }
                    }
                }
            }
        }
        match io_formats::load_any_model(&p) {
            Ok(mut sc) => {
                sc.update_world_matrices();
                sc.recompute_bounds();
                self.camera.frame_bounds(sc.bounds_min, sc.bounds_max);
                self.selected_node = sc.roots.first().copied();
                self.history.clear();
                self.modal = None;
                self.gizmo_drag = None;
                self.active_clip = 0;
                self.anim_time = 0.0;
                self.playing = !sc.animations.is_empty();
                self.status_msg = format!(
                    "Loaded '{}' ({} parts, {} anims)",
                    sc.name,
                    sc.nodes.len(),
                    sc.animations.len()
                );
                self.scene = Some(sc);
            }
            Err(e) => {
                self.status_msg = e;
            }
        }
    }

    fn apply_undo(&mut self) {
        let Some(cmd) = self.history.undo.pop() else {
            return;
        };
        if let Some(sc) = &mut self.scene {
            match &cmd {
                Command::TransformNode {
                    node_idx, before, ..
                } => {
                    if let Some(n) = sc.nodes.get_mut(*node_idx) {
                        n.user_translation = before.translation;
                        n.user_rotation = before.rotation;
                        n.user_scale = before.scale;
                        sc.update_world_matrices();
                    }
                }
                Command::SetVisibility {
                    node_idx, before, ..
                } => {
                    if let Some(n) = sc.nodes.get_mut(*node_idx) {
                        n.visible = *before;
                    }
                }
                Command::SetMaterialColor {
                    mat_idx, before, ..
                } => {
                    if let Some(m) = sc.materials.get_mut(*mat_idx) {
                        m.base_color = *before;
                    }
                }
                Command::SetDeleted {
                    node_indices,
                    deleted,
                    ..
                } => {
                    for &ni in node_indices {
                        if let Some(n) = sc.nodes.get_mut(ni) {
                            n.deleted = !*deleted;
                        }
                    }
                    sc.update_world_matrices();
                    sc.recompute_bounds();
                }
                Command::RenameNode {
                    node_idx, before, ..
                } => {
                    if let Some(n) = sc.nodes.get_mut(*node_idx) {
                        n.name = before.clone();
                    }
                }
            }
            self.status_msg = format!("Undo: {}", cmd.label());
        }
        self.history.redo.push(cmd);
    }

    fn apply_redo(&mut self) {
        let Some(cmd) = self.history.redo.pop() else {
            return;
        };
        if let Some(sc) = &mut self.scene {
            match &cmd {
                Command::TransformNode {
                    node_idx, after, ..
                } => {
                    if let Some(n) = sc.nodes.get_mut(*node_idx) {
                        n.user_translation = after.translation;
                        n.user_rotation = after.rotation;
                        n.user_scale = after.scale;
                        sc.update_world_matrices();
                    }
                }
                Command::SetVisibility {
                    node_idx, after, ..
                } => {
                    if let Some(n) = sc.nodes.get_mut(*node_idx) {
                        n.visible = *after;
                    }
                }
                Command::SetMaterialColor { mat_idx, after, .. } => {
                    if let Some(m) = sc.materials.get_mut(*mat_idx) {
                        m.base_color = *after;
                    }
                }
                Command::SetDeleted {
                    node_indices,
                    deleted,
                    ..
                } => {
                    for &ni in node_indices {
                        if let Some(n) = sc.nodes.get_mut(ni) {
                            n.deleted = *deleted;
                        }
                    }
                    sc.update_world_matrices();
                    sc.recompute_bounds();
                }
                Command::RenameNode {
                    node_idx, after, ..
                } => {
                    if let Some(n) = sc.nodes.get_mut(*node_idx) {
                        n.name = after.clone();
                    }
                }
            }
            self.status_msg = format!("Redo: {}", cmd.label());
        }
        self.history.undo.push(cmd);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }

        // Cycle View -> Edit -> Render Mode with Tab
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            self.mode = match self.mode {
                AppMode::View => AppMode::Edit,
                AppMode::Edit => AppMode::Render,
                AppMode::Render => AppMode::View,
            };
            if self.mode == AppMode::Render {
                self.shading = ShadingMode::Rendered;
                self.prop_tab = PropTab::LightRender;
            } else if self.shading == ShadingMode::Rendered {
                self.shading = ShadingMode::Material;
            }
            self.modal = None;
            self.gizmo_drag = None;
            self.status_msg = format!("Switched to {:?} Mode", self.mode);
            return;
        }

        // Undo / Redo (Edit Mode only)
        if self.mode == AppMode::Edit {
            let undo_pressed = ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z));
            let redo_pressed = ctx.input(|i| {
                (i.modifiers.ctrl && i.key_pressed(egui::Key::Y))
                    || (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Z))
            });
            if undo_pressed {
                self.apply_undo();
                return;
            }
            if redo_pressed {
                self.apply_redo();
                return;
            }
        }

        // Modal transform active
        if let Some(mut modal) = self.modal.take() {
            let mut keep = true;
            ctx.input(|i| {
                if i.key_pressed(egui::Key::X) {
                    modal.axis = if modal.axis == AxisLock::X { AxisLock::None } else { AxisLock::X };
                } else if i.key_pressed(egui::Key::Y) {
                    modal.axis = if modal.axis == AxisLock::Y { AxisLock::None } else { AxisLock::Y };
                } else if i.key_pressed(egui::Key::Z) {
                    modal.axis = if modal.axis == AxisLock::Z { AxisLock::None } else { AxisLock::Z };
                }

                if i.key_pressed(egui::Key::Escape) || i.pointer.secondary_clicked() {
                    if let Some(sc) = &mut self.scene {
                        if let Some(n) = sc.nodes.get_mut(modal.node_idx) {
                            n.user_translation = modal.initial.translation;
                            n.user_rotation = modal.initial.rotation;
                            n.user_scale = modal.initial.scale;
                            sc.update_world_matrices();
                        }
                    }
                    self.status_msg = "Transform cancelled".into();
                    keep = false;
                } else if i.key_pressed(egui::Key::Enter) || i.pointer.primary_clicked() {
                    if let Some(sc) = &self.scene {
                        if let Some(n) = sc.nodes.get(modal.node_idx) {
                            let after = NodeTransform {
                                translation: n.user_translation,
                                rotation: n.user_rotation,
                                scale: n.user_scale,
                            };
                            let label = format!("{:?} {}", modal.op, n.name);
                            self.history.push(Command::TransformNode {
                                node_idx: modal.node_idx,
                                label,
                                before: modal.initial.clone(),
                                after,
                            });
                            self.status_msg = format!("Confirmed {:?} on {}", modal.op, n.name);
                        }
                    }
                    keep = false;
                } else if let Some(pos) = i.pointer.hover_pos() {
                    let delta = pos - modal.start_mouse;
                    if let Some(sc) = &mut self.scene {
                        if let Some(n) = sc.nodes.get_mut(modal.node_idx) {
                            match modal.op {
                                ModalOp::Grab => {
                                    let speed = self.camera.distance * 0.0025;
                                    let d = match modal.axis {
                                        AxisLock::None => Vec3::new(delta.x * speed, -delta.y * speed, 0.0),
                                        AxisLock::X => Vec3::new(delta.x * speed, 0.0, 0.0),
                                        AxisLock::Y => Vec3::new(0.0, -delta.y * speed, 0.0),
                                        AxisLock::Z => Vec3::new(0.0, 0.0, -delta.y * speed),
                                    };
                                    n.user_translation = modal.initial.translation + d;
                                }
                                ModalOp::Rotate => {
                                    let ang = delta.x * 0.015;
                                    let q = match modal.axis {
                                        AxisLock::None | AxisLock::Z => Quat::from_rotation_z(ang),
                                        AxisLock::X => Quat::from_rotation_x(ang),
                                        AxisLock::Y => Quat::from_rotation_y(ang),
                                    };
                                    n.user_rotation = (q * modal.initial.rotation).normalize();
                                }
                                ModalOp::Scale => {
                                    let f = (1.0 + delta.x * 0.006).clamp(0.05, 10.0);
                                    let sv = match modal.axis {
                                        AxisLock::None => Vec3::splat(f),
                                        AxisLock::X => Vec3::new(f, 1.0, 1.0),
                                        AxisLock::Y => Vec3::new(1.0, f, 1.0),
                                        AxisLock::Z => Vec3::new(1.0, 1.0, f),
                                    };
                                    n.user_scale = modal.initial.scale * sv;
                                }
                            }
                            sc.update_world_matrices();
                        }
                    }
                }
            });
            if keep {
                self.modal = Some(modal);
            }
            return;
        }

        // Dynamic shortcuts from config.keymap
        let km = self.config.keymap.clone();
        if self.mode == AppMode::Edit && shortcut_pressed(ctx, &km.grab) {
            self.active_tool = GizmoTool::Move;
            self.start_modal(ctx, ModalOp::Grab);
        } else if self.mode == AppMode::Edit && shortcut_pressed(ctx, &km.rotate) {
            self.active_tool = GizmoTool::Rotate;
            self.start_modal(ctx, ModalOp::Rotate);
        } else if self.mode == AppMode::Edit && shortcut_pressed(ctx, &km.scale) {
            self.active_tool = GizmoTool::Scale;
            self.start_modal(ctx, ModalOp::Scale);
        } else if self.mode == AppMode::Edit && shortcut_pressed(ctx, &km.unhide_all) {
            if let Some(sc) = &mut self.scene {
                for n in &mut sc.nodes {
                    n.visible = true;
                }
                self.status_msg = "Unhid all parts".into();
            }
        } else if self.mode == AppMode::Edit && shortcut_pressed(ctx, &km.hide) {
            if let (Some(sc), Some(ni)) = (&mut self.scene, self.selected_node) {
                if let Some(n) = sc.nodes.get_mut(ni) {
                    let before = n.visible;
                    n.visible = false;
                    let name = n.name.clone();
                    self.history.push(Command::SetVisibility {
                        node_idx: ni,
                        label: format!("Hide {name}"),
                        before,
                        after: false,
                    });
                    self.status_msg = format!("Hid {name}");
                }
            }
        } else if self.mode == AppMode::Edit && ctx.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::D)) {
            self.duplicate_selected();
        } else if self.mode == AppMode::Edit && ctx.input(|i| i.key_pressed(egui::Key::X) || i.key_pressed(egui::Key::Delete)) {
            self.delete_selected();
        } else if self.mode == AppMode::Edit && ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            if let (Some(sc), Some(ni)) = (&self.scene, self.selected_node) {
                if let Some(n) = sc.nodes.get(ni) {
                    self.renaming_node = Some((ni, n.name.clone()));
                }
            }
        } else if ctx.input(|i| i.key_pressed(egui::Key::Slash)) {
            self.toggle_isolate();
        } else if self.mode == AppMode::Edit && ctx.input(|i| i.key_pressed(egui::Key::I)) {
            if let (Some(sc), Some(ni)) = (&mut self.scene, self.selected_node) {
                sc.insert_keyframe(self.active_clip, ni, self.anim_time);
                self.status_msg = format!("Inserted keyframe at {:.2}s for '{}'", self.anim_time, sc.nodes[ni].name);
            }
        } else if shortcut_pressed(ctx, &km.frame_all) {
            if let Some(sc) = &self.scene {
                self.camera.frame_bounds(sc.bounds_min, sc.bounds_max);
            }
        } else if shortcut_pressed(ctx, &km.toggle_play) {
            self.playing = !self.playing;
        } else if shortcut_pressed(ctx, &km.toggle_grid) {
            self.config.theme.show_grid = !self.config.theme.show_grid;
        } else if shortcut_pressed(ctx, &km.toggle_wireframe) {
            self.shading = if self.shading == ShadingMode::Wireframe {
                ShadingMode::Material
            } else {
                ShadingMode::Wireframe
            };
        } else if ctx.input(|i| i.key_pressed(egui::Key::Num1)) {
            self.camera.yaw = -std::f32::consts::FRAC_PI_2;
            self.camera.pitch = 0.05;
        } else if ctx.input(|i| i.key_pressed(egui::Key::Num3)) {
            self.camera.yaw = 0.0;
            self.camera.pitch = 0.05;
        } else if ctx.input(|i| i.key_pressed(egui::Key::Num7)) {
            self.camera.yaw = -std::f32::consts::FRAC_PI_2;
            self.camera.pitch = 1.50;
        } else if ctx.input(|i| i.key_pressed(egui::Key::Num0)) {
            self.camera.yaw = 0.65;
            self.camera.pitch = 0.45;
        }
    }

    fn start_modal(&mut self, ctx: &egui::Context, op: ModalOp) {
        let Some(ni) = self.selected_node else { return };
        let Some(sc) = &self.scene else { return };
        let Some(n) = sc.nodes.get(ni) else { return };
        let start_mouse = ctx
            .input(|i| i.pointer.hover_pos())
            .unwrap_or(egui::pos2(0.0, 0.0));
        self.modal = Some(ModalTransform {
            op,
            axis: AxisLock::None,
            node_idx: ni,
            start_mouse,
            initial: NodeTransform {
                translation: n.user_translation,
                rotation: n.user_rotation,
                scale: n.user_scale,
            },
        });
        self.status_msg = format!("{:?} '{}' — press X/Y/Z to lock axis, Click/Enter to confirm, Esc to cancel", op, n.name);
    }

    fn open_model_dialog(&mut self, append: bool) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("glTF Binary / glTF (Priority)", &["glb", "gltf"])
            .add_filter(
                "All 3D Models & Projects",
                &["glb", "gltf", "obj", "stl", "ply", "off", "mbproj"],
            )
            .add_filter("Wavefront OBJ", &["obj"])
            .add_filter("STL Mesh", &["stl"])
            .add_filter("PLY / OFF", &["ply", "off"])
            .add_filter("Mini-Blender Project", &["mbproj"])
            .pick_file()
        {
            if let Some(parent) = path.parent() {
                self.library
                    .add_folder(parent.to_string_lossy().to_string(), &self.library_path);
            }
            self.load_model_path(&path.to_string_lossy(), append);
        }
    }

    fn add_folder_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.add_and_load_path(&folder.to_string_lossy());
        }
    }

    fn add_and_load_path(&mut self, raw: &str) {
        let trimmed = raw.trim().trim_matches('"');
        if trimmed.is_empty() {
            return;
        }
        let p = PathBuf::from(trimmed);
        let append = self.append_on_click;
        if p.is_file() {
            if let Some(parent) = p.parent() {
                self.library
                    .add_folder(parent.to_string_lossy().to_string(), &self.library_path);
            }
            self.load_model_path(&p.to_string_lossy(), append);
        } else if p.is_dir() {
            let folder_str = p.to_string_lossy().to_string();
            self.library.add_folder(folder_str.clone(), &self.library_path);
            let first_in_folder = self
                .library
                .entries
                .iter()
                .find(|e| e.folder_path.starts_with(&folder_str))
                .map(|e| e.glb_path.clone());
            if let Some(glb) = first_in_folder {
                self.load_model_path(&glb, append);
            } else {
                self.status_msg = format!("Added folder '{folder_str}' (no .glb/.gltf found yet)");
            }
        } else {
            self.status_msg = format!("Path not found: {trimmed}");
        }
    }

    fn save_model_dialog(&mut self) {
        let Some(sc) = &self.scene else {
            self.status_msg = "No model loaded to save".into();
            return;
        };
        let default_dir = self.workspace_root.join("mini blender models");
        let _ = std::fs::create_dir_all(&default_dir);
        if let Some(dst) = rfd::FileDialog::new()
            .set_directory(&default_dir)
            .add_filter("glTF Binary (.glb) — Recommended", &["glb"])
            .add_filter("Wavefront OBJ (.obj + .mtl)", &["obj"])
            .add_filter("Binary STL (.stl)", &["stl"])
            .add_filter("Stanford PLY (.ply)", &["ply"])
            .set_file_name(format!("{}_modified.glb", sc.name))
            .save_file()
        {
            let res = if dst
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("mbproj"))
                .unwrap_or(false)
            {
                project::save_project(
                    &dst,
                    sc,
                    &self.camera,
                    &self.light,
                    self.current_viewport_settings(),
                )
            } else {
                io_formats::export_any_model(sc, &dst)
            };
            match res {
                Ok(_) => {
                    if let Some(parent) = dst.parent() {
                        self.library
                            .add_folder(parent.to_string_lossy().to_string(), &self.library_path);
                    }
                    self.status_msg = format!("Saved/Exported scene to '{}'", dst.display());
                }
                Err(e) => {
                    self.status_msg = format!("Export failed: {e}");
                }
            }
        }
    }

    fn current_viewport_settings(&self) -> project::ProjectViewportSettings {
        project::ProjectViewportSettings {
            bg_preset: self.bg_preset.clone(),
            bg_color: self.config.theme.bg_viewport,
            show_grid: self.config.theme.show_grid,
            show_floor: self.show_floor,
            show_shadows: self.show_shadows,
            snap_enabled: self.snap_enabled,
            snap_move: self.snap_move,
            snap_rot: self.snap_rot,
            snap_scale: self.snap_scale,
        }
    }

    fn save_project_dialog(&mut self) {
        let Some(sc) = &self.scene else {
            self.status_msg = "No scene loaded to save project".into();
            return;
        };
        let default_dir = self.workspace_root.join("mini blender models");
        let _ = std::fs::create_dir_all(&default_dir);
        if let Some(dst) = rfd::FileDialog::new()
            .set_directory(&default_dir)
            .add_filter("Mini-Blender Project", &["mbproj"])
            .set_file_name(format!("{}.mbproj", sc.name))
            .save_file()
        {
            match project::save_project(
                &dst,
                sc,
                &self.camera,
                &self.light,
                self.current_viewport_settings(),
            ) {
                Ok(_) => self.status_msg = format!("Saved project '{}'", dst.display()),
                Err(e) => self.status_msg = format!("Project save failed: {e}"),
            }
        }
    }

    fn open_project_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Mini-Blender Project", &["mbproj"])
            .pick_file()
        {
            self.load_model_path(&path.to_string_lossy(), false);
        }
    }

    fn start_sequence_export_dialog(&mut self, is_turntable: bool) {
        if self.scene.is_none() {
            self.status_msg = "Load a model first to export frames".into();
            return;
        }
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            let total_frames = if is_turntable { 36 } else { 48 };
            self.playing = false;
            self.turntable = false;
            self.sequence_export = Some(SequenceExportState {
                folder,
                total_frames,
                current_frame: 0,
                is_turntable,
                start_yaw: self.camera.yaw,
            });
            self.status_msg = format!("Exporting {total_frames} PNG frames...");
        }
    }

    fn capture_png_dialog(&mut self) {
        if let Some(dst) = rfd::FileDialog::new()
            .add_filter("PNG Image", &["png"])
            .set_file_name("render_snapshot.png")
            .save_file()
        {
            self.pending_png_capture = Some(dst);
        }
    }

    fn duplicate_selected(&mut self) {
        let Some(ni) = self.selected_node else { return };
        let Some(sc) = &mut self.scene else { return };
        if let Some(new_root) = sc.duplicate_subtree(ni) {
            let indices = sc.collect_subtree(new_root);
            let name = sc.nodes[new_root].name.clone();
            self.history.push(Command::SetDeleted {
                node_indices: indices,
                label: format!("Duplicate {name}"),
                deleted: false,
            });
            self.selected_node = Some(new_root);
            self.status_msg = format!("Duplicated '{name}'");
        }
    }

    fn mirror_selected(&mut self, axis: u8) {
        let Some(ni) = self.selected_node else { return };
        let Some(sc) = &mut self.scene else { return };
        let before = NodeTransform {
            translation: sc.nodes[ni].user_translation,
            rotation: sc.nodes[ni].user_rotation,
            scale: sc.nodes[ni].user_scale,
        };
        let n = &mut sc.nodes[ni];
        match axis {
            0 => n.user_scale.x = -n.user_scale.x,
            1 => n.user_scale.y = -n.user_scale.y,
            _ => n.user_scale.z = -n.user_scale.z,
        }
        sc.update_world_matrices();
        sc.recompute_bounds();
        let after = NodeTransform {
            translation: sc.nodes[ni].user_translation,
            rotation: sc.nodes[ni].user_rotation,
            scale: sc.nodes[ni].user_scale,
        };
        let axis_name = ["X", "Y", "Z"][axis.min(2) as usize];
        let name = sc.nodes[ni].name.clone();
        self.history.push(Command::TransformNode {
            node_idx: ni,
            label: format!("Mirror {axis_name} {name}"),
            before,
            after,
        });
        self.status_msg = format!("Mirrored '{name}' on {axis_name}");
    }

    fn delete_selected(&mut self) {
        let Some(ni) = self.selected_node else { return };
        let Some(sc) = &mut self.scene else { return };
        let indices = sc.collect_subtree(ni);
        let name = sc.nodes[ni].name.clone();
        for &i in &indices {
            sc.nodes[i].deleted = true;
        }
        sc.update_world_matrices();
        sc.recompute_bounds();
        self.history.push(Command::SetDeleted {
            node_indices: indices,
            label: format!("Delete {name}"),
            deleted: true,
        });
        self.selected_node = sc.roots.iter().copied().find(|&r| !sc.nodes[r].deleted);
        self.status_msg = format!("Deleted '{name}'");
    }

    fn drop_to_floor(&mut self) {
        let Some(ni) = self.selected_node else { return };
        let Some(sc) = &mut self.scene else { return };
        if let Some((min_v, _)) = sc.subtree_bounds(ni) {
            let before = NodeTransform {
                translation: sc.nodes[ni].user_translation,
                rotation: sc.nodes[ni].user_rotation,
                scale: sc.nodes[ni].user_scale,
            };
            sc.nodes[ni].user_translation.z -= min_v.z;
            sc.update_world_matrices();
            sc.recompute_bounds();
            let after = NodeTransform {
                translation: sc.nodes[ni].user_translation,
                rotation: sc.nodes[ni].user_rotation,
                scale: sc.nodes[ni].user_scale,
            };
            let name = sc.nodes[ni].name.clone();
            self.history.push(Command::TransformNode {
                node_idx: ni,
                label: format!("Drop {name} to Floor"),
                before,
                after,
            });
            self.status_msg = format!("Dropped '{name}' to Z=0");
        }
    }

    fn center_xy(&mut self) {
        let Some(ni) = self.selected_node else { return };
        let Some(sc) = &mut self.scene else { return };
        if let Some((min_v, max_v)) = sc.subtree_bounds(ni) {
            let center = (min_v + max_v) * 0.5;
            let before = NodeTransform {
                translation: sc.nodes[ni].user_translation,
                rotation: sc.nodes[ni].user_rotation,
                scale: sc.nodes[ni].user_scale,
            };
            sc.nodes[ni].user_translation.x -= center.x;
            sc.nodes[ni].user_translation.y -= center.y;
            sc.update_world_matrices();
            sc.recompute_bounds();
            let after = NodeTransform {
                translation: sc.nodes[ni].user_translation,
                rotation: sc.nodes[ni].user_rotation,
                scale: sc.nodes[ni].user_scale,
            };
            let name = sc.nodes[ni].name.clone();
            self.history.push(Command::TransformNode {
                node_idx: ni,
                label: format!("Center {name} XY"),
                before,
                after,
            });
            self.status_msg = format!("Centered '{name}' at X=0, Y=0");
        }
    }

    fn toggle_isolate(&mut self) {
        let Some(sc) = &mut self.scene else { return };
        if let Some(saved) = self.isolated_saved.take() {
            for (i, vis) in saved.into_iter().enumerate() {
                if let Some(n) = sc.nodes.get_mut(i) {
                    n.visible = vis;
                }
            }
            self.status_msg = "Exited Isolate View".into();
        } else if let Some(ni) = self.selected_node {
            let saved: Vec<bool> = sc.nodes.iter().map(|n| n.visible).collect();
            let keep = sc.collect_subtree(ni);
            for (i, n) in sc.nodes.iter_mut().enumerate() {
                n.visible = keep.contains(&i);
            }
            self.isolated_saved = Some(saved);
            self.status_msg = format!("Isolated '{}'", sc.nodes[ni].name);
        }
    }

    fn add_primitive(&mut self, kind: &str) {
        if self.scene.is_none() {
            self.scene = Some(LoadedScene {
                name: "NewScene".into(),
                path: String::new(),
                nodes: Vec::new(),
                roots: Vec::new(),
                meshes: Vec::new(),
                materials: Vec::new(),
                textures: Vec::new(),
                animations: Vec::new(),
                bounds_min: Vec3::splat(-1.0),
                bounds_max: Vec3::splat(1.0),
                dirty_gpu: true,
            });
        }
        if let Some(sc) = &mut self.scene {
            let ni = sc.add_primitive(kind);
            let name = sc.nodes[ni].name.clone();
            self.history.push(Command::SetDeleted {
                node_indices: vec![ni],
                label: format!("Add {name}"),
                deleted: false,
            });
            self.selected_node = Some(ni);
            self.status_msg = format!("Added primitive '{name}'");
        }
    }

    fn add_text3d_obj(&mut self) {
        if self.scene.is_none() {
            self.scene = Some(LoadedScene {
                name: "NewScene".into(),
                path: String::new(),
                nodes: Vec::new(),
                roots: Vec::new(),
                meshes: Vec::new(),
                materials: Vec::new(),
                textures: Vec::new(),
                animations: Vec::new(),
                bounds_min: Vec3::splat(-1.0),
                bounds_max: Vec3::splat(1.0),
                dirty_gpu: true,
            });
        }
        if let Some(sc) = &mut self.scene {
            let ni = sc.add_text3d(Text3DProps::default());
            let name = sc.nodes[ni].name.clone();
            self.history.push(Command::SetDeleted {
                node_indices: vec![ni],
                label: format!("Add {name}"),
                deleted: false,
            });
            self.selected_node = Some(ni);
            self.prop_tab = PropTab::Text;
            self.status_msg = format!("Added 3D Text '{name}' — edit in Text tab");
        }
    }
}

impl eframe::App for MiniBlenderApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Upload pending scene to GPU
        if let Some(sc) = &mut self.scene {
            if sc.dirty_gpu {
                if let Some(gl) = frame.gl() {
                    if let Ok(mut guard) = self.gl_renderer.lock() {
                        if let Some(r) = guard.as_mut() {
                            r.upload_scene(gl, sc);
                        }
                    }
                }
            }
        }

        // Advance animation, turntable & sequence export
        if let Some(seq) = &mut self.sequence_export {
            if seq.current_frame < seq.total_frames {
                if seq.is_turntable {
                    let frac = seq.current_frame as f32 / seq.total_frames as f32;
                    self.camera.yaw = seq.start_yaw + frac * std::f32::consts::TAU;
                } else if let Some(sc) = &mut self.scene {
                    if !sc.animations.is_empty() {
                        let idx = self.active_clip.min(sc.animations.len() - 1);
                        let dur = sc.animations[idx].duration.max(0.01);
                        let t = (seq.current_frame as f32 / (seq.total_frames.saturating_sub(1).max(1) as f32)) * dur;
                        self.anim_time = t;
                        sc.apply_animation(idx, t);
                        if self.cam_anim_enabled {
                            if let Some(ck) = sc.sample_camera_keyframe(idx, t) {
                                self.camera.target = Vec3::from(ck.target);
                                self.camera.yaw = ck.yaw;
                                self.camera.pitch = ck.pitch;
                                self.camera.distance = ck.distance;
                                self.camera.fov_deg = ck.fov_deg;
                            }
                        }
                    }
                }
                let out_path = seq.folder.join(format!("frame_{:04}.png", seq.current_frame + 1));
                self.pending_png_capture = Some(out_path);
                seq.current_frame += 1;
                ctx.request_repaint();
            } else {
                let done_folder = seq.folder.display().to_string();
                let count = seq.total_frames;
                self.sequence_export = None;
                self.status_msg = format!("Exported {count} PNG frames to '{done_folder}'");
            }
        }
        if self.turntable {
            let dt = ctx.input(|i| i.unstable_dt).min(0.1);
            self.camera.yaw += dt * 0.55;
            ctx.request_repaint();
        }
        if self.playing {
            if let Some(sc) = &mut self.scene {
                if !sc.animations.is_empty() {
                    let dt = ctx.input(|i| i.unstable_dt).min(0.1);
                    let idx = self.active_clip.min(sc.animations.len() - 1);
                    let dur = sc.animations[idx].duration.max(0.01);
                    let mode = sc.animations[idx].play_mode;
                    match mode {
                        scene::PlayMode::Loop => {
                            self.anim_time = (self.anim_time + dt * self.playback_speed).rem_euclid(dur);
                        }
                        scene::PlayMode::Once => {
                            self.anim_time += dt * self.playback_speed;
                            if self.anim_time >= dur {
                                self.anim_time = dur;
                                self.playing = false;
                            }
                        }
                        scene::PlayMode::PingPong => {
                            self.anim_time += dt * self.playback_speed * self.pingpong_dir;
                            if self.anim_time >= dur {
                                self.anim_time = dur;
                                self.pingpong_dir = -1.0;
                            } else if self.anim_time <= 0.0 {
                                self.anim_time = 0.0;
                                self.pingpong_dir = 1.0;
                            }
                        }
                    }
                    sc.apply_animation(idx, self.anim_time);
                    if self.cam_anim_enabled {
                        if let Some(ck) = sc.sample_camera_keyframe(idx, self.anim_time) {
                            self.camera.target = Vec3::from(ck.target);
                            self.camera.yaw = ck.yaw;
                            self.camera.pitch = ck.pitch;
                            self.camera.distance = ck.distance;
                            self.camera.fov_deg = ck.fov_deg;
                        }
                    }
                    ctx.request_repaint();
                }
            }
        }

        self.handle_shortcuts(ctx);

        // Top Blender-style Header Bar
        if ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::O)) {
            self.open_model_dialog(false);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::O)) {
            self.open_model_dialog(true);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_model_dialog();
        }

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Mini-Blender");
                ui.separator();
                ui.menu_button("File", |ui| {
                    if ui.button("Open / Load Model (.glb/.obj/.stl/.ply)... (Ctrl+O)").clicked() {
                        ui.close_menu();
                        self.open_model_dialog(false);
                    }
                    if ui.button("Append Model to Scene... (Ctrl+Shift+O)").clicked() {
                        ui.close_menu();
                        self.open_model_dialog(true);
                    }
                    if ui.button("Save / Export Model (.glb/.obj/.stl/.ply)... (Ctrl+S)").clicked() {
                        ui.close_menu();
                        self.save_model_dialog();
                    }
                    ui.separator();
                    if ui.button("Open Project (.mbproj)...").clicked() {
                        ui.close_menu();
                        self.open_project_dialog();
                    }
                    if ui.button("Save Project (.mbproj)...").clicked() {
                        ui.close_menu();
                        self.save_project_dialog();
                    }
                    ui.separator();
                    if ui.button("Save Render Snapshot (.png)...").clicked() {
                        ui.close_menu();
                        self.capture_png_dialog();
                    }
                    if ui.button("Export 360° Turntable Frames (.png)...").clicked() {
                        ui.close_menu();
                        self.start_sequence_export_dialog(true);
                    }
                    if ui.button("Export Animation Frames (.png)...").clicked() {
                        ui.close_menu();
                        self.start_sequence_export_dialog(false);
                    }
                    ui.separator();
                    if ui.button("Add Library Folder...").clicked() {
                        ui.close_menu();
                        self.add_folder_dialog();
                    }
                    if ui.button("Rescan Library Folders").clicked() {
                        self.library.rescan();
                        ui.close_menu();
                    }
                    if ui.button("Reload Current Model").clicked() {
                        if let Some(sc) = &self.scene {
                            let p = sc.path.clone();
                            self.load_model_path(&p, false);
                        }
                        ui.close_menu();
                    }
                });
                let mut lib_pick: Option<(String, bool)> = None;
                ui.menu_button("Model Library", |ui| {
                    ui.checkbox(&mut self.show_library_panel, "Show Library Sidebar");
                    ui.checkbox(&mut self.append_on_click, "+ Append Mode (Multi-Model)");
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for entry in &self.library.entries {
                            let sel = self
                                .scene
                                .as_ref()
                                .map(|s| s.path == entry.glb_path)
                                .unwrap_or(false);
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(sel, format!("[{}] {}", entry.category, entry.name))
                                    .clicked()
                                {
                                    lib_pick = Some((entry.glb_path.clone(), self.append_on_click));
                                    ui.close_menu();
                                }
                                if ui.small_button("+").on_hover_text("Append to scene").clicked() {
                                    lib_pick = Some((entry.glb_path.clone(), true));
                                    ui.close_menu();
                                }
                            });
                        }
                    });
                });
                if let Some((p, app)) = lib_pick {
                    self.load_model_path(&p, app);
                }
                ui.add_enabled_ui(self.mode == AppMode::Edit, |ui| {
                    ui.menu_button("Add", |ui| {
                        for shape in [
                            "Cube",
                            "Sphere",
                            "Icosphere",
                            "Cylinder",
                            "Cone",
                            "Torus",
                            "Plane",
                            "Pyramid",
                            "Prism",
                            "Capsule",
                            "Ring",
                            "Arch",
                            "Stairs",
                        ] {
                            if ui.button(shape).clicked() {
                                self.add_primitive(shape);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("3D Text").clicked() {
                            self.add_text3d_obj();
                            ui.close_menu();
                        }
                    });
                });
                ui.menu_button("Edit", |ui| {
                    if ui.add_enabled(!self.history.undo.is_empty(), egui::Button::new("Undo (Ctrl+Z)")).clicked() {
                        self.apply_undo();
                        ui.close_menu();
                    }
                    if ui.add_enabled(!self.history.redo.is_empty(), egui::Button::new("Redo (Ctrl+Y)")).clicked() {
                        self.apply_redo();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.add_enabled(self.mode == AppMode::Edit && self.selected_node.is_some(), egui::Button::new("Duplicate (Shift+D)")).clicked() {
                        self.duplicate_selected();
                        ui.close_menu();
                    }
                    ui.menu_button("Mirror Selected", |ui| {
                        if ui.button("Mirror X").clicked() {
                            self.mirror_selected(0);
                            ui.close_menu();
                        }
                        if ui.button("Mirror Y").clicked() {
                            self.mirror_selected(1);
                            ui.close_menu();
                        }
                        if ui.button("Mirror Z").clicked() {
                            self.mirror_selected(2);
                            ui.close_menu();
                        }
                    });
                    if ui.add_enabled(self.mode == AppMode::Edit && self.selected_node.is_some(), egui::Button::new("Drop to Floor (Z=0)")).clicked() {
                        self.drop_to_floor();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Keymap & UI Preferences...").clicked() {
                        self.show_prefs = true;
                        ui.close_menu();
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui.button(format!("Frame All ({})", self.config.keymap.frame_all)).clicked() {
                        if let Some(sc) = &self.scene {
                            self.camera.frame_bounds(sc.bounds_min, sc.bounds_max);
                        }
                        ui.close_menu();
                    }
                    ui.checkbox(&mut self.config.theme.show_grid, "Show Floor Grid");
                    ui.checkbox(&mut self.config.theme.wireframe, "Wireframe Mode");
                });

                ui.separator();
                if ui.add_enabled(!self.history.undo.is_empty(), egui::Button::new("⟲ Undo")).clicked() {
                    self.apply_undo();
                }
                if ui.add_enabled(!self.history.redo.is_empty(), egui::Button::new("⟳ Redo")).clicked() {
                    self.apply_redo();
                }
                ui.separator();
                if let Some(sc) = &self.scene {
                    ui.label(format!("Scene: {} ({} parts)", sc.name, sc.nodes.len()));
                }
            });
        });

        // Second Bar: Blender-style Quick-Access Tool Bar (Mode, Group Lock, Tools, Shading, Views)
        egui::TopBottomPanel::top("tool_bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                // View vs Edit vs Render Mode
                if ui.selectable_label(self.mode == AppMode::View, "👁 View Mode")
                    .on_hover_text("Read-only inspection mode (Tab)")
                    .clicked()
                {
                    self.mode = AppMode::View;
                    if self.shading == ShadingMode::Rendered {
                        self.shading = ShadingMode::Material;
                    }
                }
                if ui.selectable_label(self.mode == AppMode::Edit, "✏ Edit Mode")
                    .on_hover_text("Enable 3D gizmos, transforms, and material editing (Tab)")
                    .clicked()
                {
                    self.mode = AppMode::Edit;
                    if self.shading == ShadingMode::Rendered {
                        self.shading = ShadingMode::Material;
                    }
                }
                if ui.selectable_label(self.mode == AppMode::Render, "💡 Render Mode")
                    .on_hover_text("Built-in studio lighting & reflective render mode (Tab)")
                    .clicked()
                {
                    self.mode = AppMode::Render;
                    self.shading = ShadingMode::Rendered;
                    self.prop_tab = PropTab::LightRender;
                }
                ui.separator();

                // Group Selection Lock
                let grp_lbl = if self.group_locked { "🔒 Group Locked" } else { "🔓 Part Select" };
                if ui.selectable_label(self.group_locked, grp_lbl)
                    .on_hover_text("Locked: clicking any mesh selects its whole Model Group; Unlocked: selects clicked part")
                    .clicked()
                {
                    self.group_locked = !self.group_locked;
                    if self.group_locked {
                        if let (Some(sc), Some(ni)) = (&self.scene, self.selected_node) {
                            self.selected_node = Some(sc.root_group_of(ni));
                        }
                    }
                }
                ui.separator();

                // Active Transform Tools (enabled in Edit Mode)
                ui.add_enabled_ui(self.mode == AppMode::Edit, |ui| {
                    ui.selectable_value(&mut self.active_tool, GizmoTool::Select, "Select");
                    ui.selectable_value(&mut self.active_tool, GizmoTool::Move, "✥ Move (G)");
                    ui.selectable_value(&mut self.active_tool, GizmoTool::Rotate, "↻ Rotate (R)");
                    ui.selectable_value(&mut self.active_tool, GizmoTool::Scale, "⤢ Scale (S)");
                    ui.separator();
                    ui.checkbox(&mut self.snap_enabled, "🧲 Snap");
                    ui.add(
                        egui::DragValue::new(&mut self.gizmo_scale)
                            .range(0.5..=2.5)
                            .speed(0.05)
                            .prefix("Gizmo:")
                            .suffix("x"),
                    );
                    ui.separator();
                    if ui.small_button("Duplicate").on_hover_text("Shift+D").clicked() {
                        self.duplicate_selected();
                    }
                    if ui.small_button("Delete").on_hover_text("X / Del").clicked() {
                        self.delete_selected();
                    }
                    if ui.small_button("Floor").on_hover_text("Drop selected to Z=0").clicked() {
                        self.drop_to_floor();
                    }
                    if ui.small_button("T Text").on_hover_text("Add 3D Text object").clicked() {
                        self.add_text3d_obj();
                    }
                });

                ui.separator();
                ui.toggle_value(&mut self.turntable, "🔄 Turntable")
                    .on_hover_text("Auto-orbit turntable");
                ui.separator();
                // Shading Modes (Blender 4-ball style)
                ui.label("Shading:");
                ui.selectable_value(&mut self.shading, ShadingMode::Wireframe, "Wire");
                ui.selectable_value(&mut self.shading, ShadingMode::Solid, "Solid");
                ui.selectable_value(&mut self.shading, ShadingMode::Material, "Material");
                ui.selectable_value(&mut self.shading, ShadingMode::Rendered, "Rendered");
                ui.selectable_value(&mut self.shading, ShadingMode::Sketch, "✏ Sketch")
                    .on_hover_text("Hand-drawn cel/toon shading with ink outlines and pen hatching");
                ui.toggle_value(&mut self.wire_overlay, "🕸 Tris")
                    .on_hover_text("Overlay triangle wireframe on shaded mesh");
            });
        });

        // Bottom Timeline & Status Bar
        egui::TopBottomPanel::bottom("timeline_bar")
            .min_height(self.config.theme.bottom_panel_height)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let has_anims = self
                        .scene
                        .as_ref()
                        .map(|s| !s.animations.is_empty())
                        .unwrap_or(false);

                    if ui
                        .add_enabled(
                            has_anims,
                            egui::Button::new(if self.playing { "⏸ Pause" } else { "▶ Play" }),
                        )
                        .clicked()
                    {
                        self.playing = !self.playing;
                    }

                    if let Some(sc) = &mut self.scene {
                        if sc.animations.is_empty() {
                            if ui
                                .add_enabled(self.mode == AppMode::Edit, egui::Button::new("◆ + Key (I)"))
                                .on_hover_text("Create transform keyframe at current time")
                                .clicked()
                            {
                                if let Some(ni) = self.selected_node {
                                    sc.insert_keyframe(self.active_clip, ni, self.anim_time);
                                    self.status_msg = format!("Inserted keyframe at {:.2}s", self.anim_time);
                                }
                            }
                            if ui
                                .add_enabled(self.mode == AppMode::Edit, egui::Button::new("🎨 +Color"))
                                .on_hover_text("Create color/material keyframe at current time")
                                .clicked()
                            {
                                if let Some(ni) = self.selected_node {
                                    let mat_i = sc.nodes.get(ni)
                                        .and_then(|n| n.mesh_idx)
                                        .and_then(|mi| sc.meshes.get(mi))
                                        .and_then(|prims| prims.first())
                                        .and_then(|p| p.material_idx);
                                    if let Some(m_idx) = mat_i {
                                        sc.insert_material_keyframe(self.active_clip, m_idx, self.anim_time);
                                        self.status_msg = format!("Keyframed color/material at {:.2}s", self.anim_time);
                                    }
                                }
                            }
                            ui.label("No keyframes yet — press I or 🎨 +Color to animate!");
                        } else if let Some(clip) = sc.animations.get_mut(self.active_clip) {
                            let mut dur = clip.duration;
                            let mut t = self.anim_time.rem_euclid(dur.max(0.01));
                            if ui
                                .add(egui::Slider::new(&mut t, 0.0..=dur).text("Time(s)"))
                                .changed()
                            {
                                self.playing = false;
                                self.anim_time = t;
                                sc.apply_animation(self.active_clip, t);
                            }
                            if ui
                                .add(
                                    egui::DragValue::new(&mut dur)
                                        .range(0.5..=30.0)
                                        .speed(0.1)
                                        .prefix("Dur:")
                                        .suffix("s"),
                                )
                                .changed()
                            {
                                sc.animations[self.active_clip].duration = dur;
                            }
                            ui.add(
                                egui::DragValue::new(&mut self.playback_speed)
                                    .range(0.1..=4.0)
                                    .speed(0.05)
                                    .prefix("Spd:")
                                    .suffix("x"),
                            );
                            let mut smooth = sc.animations[self.active_clip].smoothstep;
                            if ui.checkbox(&mut smooth, "Smooth").changed() {
                                sc.animations[self.active_clip].smoothstep = smooth;
                                sc.apply_animation(self.active_clip, self.anim_time);
                            }
                            let pm = sc.animations[self.active_clip].play_mode;
                            let pm_lbl = match pm {
                                scene::PlayMode::Loop => "🔁 Loop",
                                scene::PlayMode::Once => "➡ Once",
                                scene::PlayMode::PingPong => "↔ Bounce",
                            };
                            if ui.small_button(pm_lbl).on_hover_text("Cycle playback mode").clicked() {
                                sc.animations[self.active_clip].play_mode = match pm {
                                    scene::PlayMode::Loop => scene::PlayMode::Once,
                                    scene::PlayMode::Once => scene::PlayMode::PingPong,
                                    scene::PlayMode::PingPong => scene::PlayMode::Loop,
                                };
                            }
                            if ui.small_button("📷 +Cam").on_hover_text("Keyframe camera at current time").clicked() {
                                sc.insert_camera_keyframe(
                                    self.active_clip,
                                    scene::CameraKeyframe {
                                        time: self.anim_time,
                                        target: self.camera.target.into(),
                                        yaw: self.camera.yaw,
                                        pitch: self.camera.pitch,
                                        distance: self.camera.distance,
                                        fov_deg: self.camera.fov_deg,
                                    },
                                );
                                self.cam_anim_enabled = true;
                                self.status_msg = format!("Keyframed Camera at {:.2}s", self.anim_time);
                            }
                            ui.checkbox(&mut self.cam_anim_enabled, "CamAnim");

                            if self.mode == AppMode::Edit {
                                if let Some(ni) = self.selected_node {
                                    if ui.small_button("◆ +Key (I)").clicked() {
                                        sc.insert_keyframe(self.active_clip, ni, self.anim_time);
                                        self.status_msg = format!("Keyframed '{}' at {:.2}s", sc.nodes[ni].name, self.anim_time);
                                    }
                                    if ui.small_button("🎨 +Mat").on_hover_text("Keyframe selected part material/emissive").clicked() {
                                        let mat_i = sc.nodes.get(ni)
                                            .and_then(|n| n.mesh_idx)
                                            .and_then(|mi| sc.meshes.get(mi))
                                            .and_then(|prims| prims.first())
                                            .and_then(|p| p.material_idx);
                                        if let Some(m_idx) = mat_i {
                                            sc.insert_material_keyframe(self.active_clip, m_idx, self.anim_time);
                                            self.status_msg = format!("Keyframed material at {:.2}s", self.anim_time);
                                        }
                                    }
                                    if ui.small_button("✕ Del Key").clicked() {
                                        sc.delete_keyframe(self.active_clip, ni, self.anim_time);
                                        self.status_msg = format!("Deleted keyframe near {:.2}s", self.anim_time);
                                    }
                                    let ktimes = sc.keyframe_times(self.active_clip, ni);
                                    let mut jump_t: Option<f32> = None;
                                    for kt in ktimes {
                                        if ui.small_button(format!("◆{kt:.2}")).clicked() {
                                            jump_t = Some(kt);
                                        }
                                    }
                                    if let Some(jt) = jump_t {
                                        self.playing = false;
                                        self.anim_time = jt;
                                        sc.apply_animation(self.active_clip, jt);
                                    }
                                }
                            }
                        }
                    }
                    if ui.toggle_value(&mut self.show_keyframe_editor, "📊 Keyframes").on_hover_text("Show/Hide Bottom Keyframe Editor").clicked() {}
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.small(&self.status_msg);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("➕").on_hover_text("Zoom In").clicked() {
                            self.camera.zoom(140.0);
                        }
                        if ui.small_button("➖").on_hover_text("Zoom Out").clicked() {
                            self.camera.zoom(-140.0);
                        }
                        if ui.small_button("⌂ Frame").on_hover_text("Frame All (F)").clicked() {
                            if let Some(sc) = &self.scene {
                                self.camera.frame_bounds(sc.bounds_min, sc.bounds_max);
                            }
                        }
                        ui.separator();
                        if ui.small_button("Iso").on_hover_text("Key 0").clicked() {
                            self.camera.yaw = 0.65;
                            self.camera.pitch = 0.45;
                        }
                        if ui.small_button("Top").on_hover_text("Key 7").clicked() {
                            self.camera.yaw = -std::f32::consts::FRAC_PI_2;
                            self.camera.pitch = 1.50;
                        }
                        if ui.small_button("Right").on_hover_text("Key 3").clicked() {
                            self.camera.yaw = 0.0;
                            self.camera.pitch = 0.05;
                        }
                        if ui.small_button("Front").on_hover_text("Key 1").clicked() {
                            self.camera.yaw = -std::f32::consts::FRAC_PI_2;
                            self.camera.pitch = 0.05;
                        }
                        ui.small("View:");
                    });
                });
            });

        if self.show_keyframe_editor {
            self.draw_keyframe_editor_panel(ctx);
        }

        // Left Panel: Model Library (Saved Folder Paths)
        if self.show_library_panel {
            egui::SidePanel::left("library_panel")
                .default_width(self.config.theme.left_panel_width)
                .min_width(180.0)
                .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(6.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Model Library");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Open...").on_hover_text("Open a .glb/.gltf file").clicked() {
                                self.open_model_dialog(self.append_on_click);
                            }
                        });
                    });
                    ui.checkbox(&mut self.append_on_click, "+ Append to Scene (Multi-Model)")
                        .on_hover_text("When checked, clicking a model adds it alongside existing models");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.lib_filter)
                                .hint_text("Filter models...")
                                .desired_width(145.0),
                        );
                        if ui.button("↻").on_hover_text("Rescan folders").clicked() {
                            self.library.rescan();
                        }
                    });

                    ui.add_space(4.0);
                    let mut to_load: Option<(String, bool)> = None;
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        let filter_lc = self.lib_filter.to_lowercase();
                        for entry in &self.library.entries {
                            if !filter_lc.is_empty()
                                && !entry.name.to_lowercase().contains(&filter_lc)
                                && !entry.category.to_lowercase().contains(&filter_lc)
                            {
                                continue;
                            }
                            let selected = self
                                .scene
                                .as_ref()
                                .map(|s| s.path == entry.glb_path)
                                .unwrap_or(false);
                            let label = format!("[{}] {}", entry.category, entry.name);
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(selected, label)
                                    .on_hover_text(&entry.folder_path)
                                    .clicked()
                                {
                                    to_load = Some((entry.glb_path.clone(), self.append_on_click));
                                }
                                if ui.small_button("+").on_hover_text("Append model to scene").clicked() {
                                    to_load = Some((entry.glb_path.clone(), true));
                                }
                            });
                        }
                    });
                    if let Some((p, app)) = to_load {
                        self.load_model_path(&p, app);
                    }

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.strong("Saved Paths");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Browse...").clicked() {
                                self.add_folder_dialog();
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_folder_input)
                                .hint_text("Paste folder or .glb path...")
                                .desired_width(135.0),
                        );
                        if ui.button("Add & Load").clicked() {
                            let f = std::mem::take(&mut self.new_folder_input);
                            self.add_and_load_path(&f);
                        }
                    });
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for f in &self.library.saved_folders {
                            ui.small(f);
                        }
                    });
                });
        }

        // Right Panel: Outliner (Layers) + Properties (Transform / Material / History)
        egui::SidePanel::right("right_panel")
            .default_width(self.config.theme.right_panel_width)
            .min_width(240.0)
            .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(6.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Outliner");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let iso_lbl = if self.isolated_saved.is_some() { "Un-Isolate (/)" } else { "Isolate (/)" };
                        if ui.small_button(iso_lbl).clicked() {
                            self.toggle_isolate();
                        }
                    });
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.outliner_filter)
                        .hint_text("Search parts...")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(2.0);

                let mut vis_toggles: Vec<(usize, bool, String)> = Vec::new();
                let mut exp_toggles: Vec<usize> = Vec::new();
                let mut rename_commit: Option<(usize, String)> = None;
                egui::ScrollArea::vertical()
                    .id_salt("outliner_scroll")
                    .max_height(210.0)
                    .show(ui, |ui| {
                        if let Some(sc) = &self.scene {
                            let filter = self.outliner_filter.to_lowercase();
                            let roots = sc.roots.clone();
                            for r in roots {
                                draw_outliner_node(
                                    ui,
                                    sc,
                                    r,
                                    0,
                                    &filter,
                                    &mut self.selected_node,
                                    &mut vis_toggles,
                                    &mut exp_toggles,
                                    &mut self.renaming_node,
                                    &mut rename_commit,
                                );
                            }
                        } else {
                            ui.label("No scene loaded.");
                        }
                    });

                for ei in exp_toggles {
                    if let Some(sc) = &mut self.scene {
                        if let Some(n) = sc.nodes.get_mut(ei) {
                            n.expanded = !n.expanded;
                        }
                    }
                }
                if let Some((ri, new_name)) = rename_commit {
                    if let Some(sc) = &mut self.scene {
                        if let Some(n) = sc.nodes.get_mut(ri) {
                            let before = n.name.clone();
                            let trimmed = new_name.trim().to_string();
                            if !trimmed.is_empty() && trimmed != before {
                                n.name = trimmed.clone();
                                self.history.push(Command::RenameNode {
                                    node_idx: ri,
                                    label: format!("Rename {before} -> {trimmed}"),
                                    before,
                                    after: trimmed,
                                });
                            }
                        }
                    }
                    self.renaming_node = None;
                }

                for (ni, new_vis, name) in vis_toggles {
                    if self.mode == AppMode::Edit {
                        if let Some(sc) = &mut self.scene {
                            if let Some(n) = sc.nodes.get_mut(ni) {
                                let before = n.visible;
                                n.visible = new_vis;
                                self.history.push(Command::SetVisibility {
                                    node_idx: ni,
                                    label: format!("Toggle {name}"),
                                    before,
                                    after: new_vis,
                                });
                            }
                        }
                    } else {
                        self.status_msg = "Switch to Edit Mode (Tab) to hide/show parts".into();
                    }
                }

                if self.group_locked {
                    if let (Some(sc), Some(ni)) = (&self.scene, self.selected_node) {
                        self.selected_node = Some(sc.root_group_of(ni));
                    }
                }

                ui.separator();
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.prop_tab, PropTab::Transform, "Transform");
                    ui.selectable_value(&mut self.prop_tab, PropTab::Text, "Text");
                    ui.selectable_value(&mut self.prop_tab, PropTab::Material, "Shader");
                    ui.selectable_value(&mut self.prop_tab, PropTab::LightRender, "Render");
                    ui.selectable_value(&mut self.prop_tab, PropTab::History, "History");
                });
                ui.separator();

                match self.prop_tab {
                    PropTab::Transform => self.draw_transform_props(ui),
                    PropTab::Text => self.draw_text_props(ui),
                    PropTab::Material => self.draw_material_props(ui),
                    PropTab::LightRender => self.draw_light_render_props(ui),
                    PropTab::History => self.draw_history_props(ui),
                }
            });

        // Center 3D Viewport
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());

                let gizmo_center = self
                    .scene
                    .as_ref()
                    .and_then(|sc| self.selected_node.map(|ni| sc.node_world_center(ni)));

                // Start 3D gizmo drag in Edit Mode if pointer pressed on an axis handle
                if self.mode == AppMode::Edit && self.modal.is_none() && self.gizmo_drag.is_none() {
                    if resp.drag_started_by(egui::PointerButton::Primary) {
                        if let (Some(center), Some(ni), Some(pos)) = (
                            gizmo_center,
                            self.selected_node,
                            ctx.input(|i| i.pointer.press_origin()),
                        ) {
                            if let Some(axis) = hit_test_gizmo(
                                &self.camera,
                                rect,
                                center,
                                self.active_tool,
                                self.gizmo_scale,
                                pos,
                            ) {
                                if let Some(sc) = &self.scene {
                                    if let Some(n) = sc.nodes.get(ni) {
                                        self.gizmo_drag = Some(GizmoDrag {
                                            tool: self.active_tool,
                                            axis,
                                            node_idx: ni,
                                            start_mouse: pos,
                                            initial: NodeTransform {
                                                translation: n.user_translation,
                                                rotation: n.user_rotation,
                                                scale: n.user_scale,
                                            },
                                        });
                                    }
                                }
                            }
                        }
                    }
                }

                // Active 3D gizmo drag
                if let Some(drag) = &self.gizmo_drag {
                    if ctx.input(|i| i.pointer.primary_down()) {
                        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                            let delta = pos - drag.start_mouse;
                            if let Some(sc) = &mut self.scene {
                                if let Some(n) = sc.nodes.get_mut(drag.node_idx) {
                                    match drag.tool {
                                        GizmoTool::Move => {
                                            let amt = compute_axis_drag_amount(
                                                &self.camera,
                                                rect,
                                                gizmo_center.unwrap_or(Vec3::ZERO),
                                                drag.axis,
                                                delta,
                                            );
                                            let snapped = if self.snap_enabled {
                                                (amt * 10.0).round() / 10.0
                                            } else {
                                                amt
                                            };
                                            let dir = match drag.axis {
                                                GizmoAxis::X => Vec3::X,
                                                GizmoAxis::Y => Vec3::Y,
                                                GizmoAxis::Z => Vec3::Z,
                                            };
                                            n.user_translation = drag.initial.translation + dir * snapped;
                                        }
                                        GizmoTool::Rotate => {
                                            let mut rad = compute_ring_drag_angle(
                                                &self.camera,
                                                rect,
                                                gizmo_center.unwrap_or(Vec3::ZERO),
                                                drag.axis,
                                                drag.start_mouse,
                                                delta,
                                            );
                                            if self.snap_enabled {
                                                let deg = (rad.to_degrees() / 15.0).round() * 15.0;
                                                rad = deg.to_radians();
                                            }
                                            let q = match drag.axis {
                                                GizmoAxis::X => Quat::from_rotation_x(rad),
                                                GizmoAxis::Y => Quat::from_rotation_y(rad),
                                                GizmoAxis::Z => Quat::from_rotation_z(rad),
                                            };
                                            n.user_rotation = (q * drag.initial.rotation).normalize();
                                        }
                                        GizmoTool::Scale => {
                                            let raw = compute_axis_drag_amount(
                                                &self.camera,
                                                rect,
                                                gizmo_center.unwrap_or(Vec3::ZERO),
                                                drag.axis,
                                                delta,
                                            );
                                            let mut f = (1.0 + raw * 0.8).clamp(0.05, 10.0);
                                            if self.snap_enabled {
                                                f = (f * 10.0).round() / 10.0;
                                            }
                                            let sv = match drag.axis {
                                                GizmoAxis::X => Vec3::new(f, 1.0, 1.0),
                                                GizmoAxis::Y => Vec3::new(1.0, f, 1.0),
                                                GizmoAxis::Z => Vec3::new(1.0, 1.0, f),
                                            };
                                            n.user_scale = drag.initial.scale * sv;
                                        }
                                        GizmoTool::Select => {}
                                    }
                                    sc.update_world_matrices();
                                }
                            }
                        }
                    } else if let Some(done) = self.gizmo_drag.take() {
                        if let Some(sc) = &self.scene {
                            if let Some(n) = sc.nodes.get(done.node_idx) {
                                let after = NodeTransform {
                                    translation: n.user_translation,
                                    rotation: n.user_rotation,
                                    scale: n.user_scale,
                                };
                                self.history.push(Command::TransformNode {
                                    node_idx: done.node_idx,
                                    label: format!("{:?} {:?} {}", done.tool, done.axis, n.name),
                                    before: done.initial,
                                    after,
                                });
                            }
                        }
                    }
                } else if resp.dragged() && self.modal.is_none() {
                    // Blender + Trackpad/Mousepad-friendly camera controls
                    let delta = resp.drag_delta();
                    let mods = ctx.input(|i| i.modifiers);
                    let mid = ctx.input(|i| i.pointer.middle_down());
                    let pri = ctx.input(|i| i.pointer.primary_down());
                    let sec = ctx.input(|i| i.pointer.secondary_down());
                    if sec || ((pri || mid) && mods.shift) {
                        self.camera.pan(delta.x, delta.y);
                    } else if pri || mid {
                        self.camera.orbit(delta.x, delta.y);
                    }
                }
                if resp.hovered() {
                    let scroll = ctx.input(|i| {
                        if i.smooth_scroll_delta.y.abs() > 0.01 {
                            i.smooth_scroll_delta.y
                        } else {
                            i.raw_scroll_delta.y
                        }
                    });
                    if scroll.abs() > 0.01 {
                        self.camera.zoom(scroll * 3.0);
                    }
                }

                // Click-to-select part (or whole Group when Group Locked) in 3D viewport
                if resp.clicked_by(egui::PointerButton::Primary) && self.modal.is_none() {
                    if let (Some(pos), Some(sc)) = (resp.interact_pointer_pos(), &self.scene) {
                        let hit_gizmo = self.mode == AppMode::Edit
                            && gizmo_center
                                .and_then(|c| {
                                    hit_test_gizmo(
                                        &self.camera,
                                        rect,
                                        c,
                                        self.active_tool,
                                        self.gizmo_scale,
                                        pos,
                                    )
                                })
                                .is_some();
                        if !hit_gizmo {
                            let (ro, rd) = self.camera.screen_to_ray(pos, rect);
                            if let Some(hit_ni) = sc.pick_node(ro, rd) {
                                let target_ni = if self.group_locked {
                                    sc.root_group_of(hit_ni)
                                } else {
                                    hit_ni
                                };
                                self.selected_node = Some(target_ni);
                                self.status_msg = format!(
                                    "Selected {} '{}'",
                                    if self.group_locked { "Group" } else { "Part" },
                                    sc.nodes[target_ni].name
                                );
                            }
                        }
                    }
                }

                let renderer_arc = Arc::clone(&self.gl_renderer);
                let scene_ptr = self.scene.as_ref().map(|s| s as *const LoadedScene as usize);
                let cam_snap = OrbitCamera {
                    target: self.camera.target,
                    yaw: self.camera.yaw,
                    pitch: self.camera.pitch,
                    distance: self.camera.distance,
                    fov_deg: self.camera.fov_deg,
                };
                let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
                let sel = self.selected_node;
                let show_grid = self.config.theme.show_grid;
                let show_floor = self.show_floor;
                let show_shadows = self.show_shadows;
                let wire_overlay = self.wire_overlay;
                let shading = self.shading;
                let bg = match self.bg_preset.as_str() {
                    "Warm Sunset" => [0.24, 0.16, 0.14],
                    "Cool Studio" => [0.14, 0.19, 0.26],
                    "Blueprint" => [0.06, 0.14, 0.28],
                    "Light Clay" => [0.76, 0.77, 0.79],
                    _ => {
                        if self.mode == AppMode::Render {
                            [0.08, 0.09, 0.11]
                        } else {
                            self.config.theme.bg_viewport
                        }
                    }
                };
                let png_cap = self.pending_png_capture.take();
                let clear_alpha = if self.bg_preset == "Transparent"
                    || (png_cap.is_some() && self.transparent_png)
                {
                    0.0
                } else {
                    1.0
                };
                let light_snap = self.light;
                let ppp = ctx.pixels_per_point();

                let cb = egui::PaintCallback {
                    rect,
                    callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                        let gl = painter.gl();
                        if let Ok(guard) = renderer_arc.lock() {
                            if let Some(r) = guard.as_ref() {
                                let sc_opt = scene_ptr.map(|ptr| unsafe { &*(ptr as *const LoadedScene) });
                                r.paint(
                                    gl,
                                    sc_opt,
                                    &cam_snap,
                                    aspect,
                                    sel,
                                    show_grid,
                                    show_floor,
                                    show_shadows,
                                    wire_overlay,
                                    shading,
                                    bg,
                                    clear_alpha,
                                    &light_snap,
                                );
                                if let Some(ref png_path) = png_cap {
                                    use eframe::glow::HasContext;
                                    let x = (rect.left() * ppp) as i32;
                                    let y = (info.screen_size_px[1] as f32 - rect.bottom() * ppp) as i32;
                                    let w = (rect.width() * ppp).max(1.0) as i32;
                                    let h = (rect.height() * ppp).max(1.0) as i32;
                                    let mut buf = vec![0u8; (w * h * 4) as usize];
                                    unsafe {
                                        gl.read_pixels(
                                            x.max(0),
                                            y.max(0),
                                            w,
                                            h,
                                            eframe::glow::RGBA,
                                            eframe::glow::UNSIGNED_BYTE,
                                            eframe::glow::PixelPackData::Slice(Some(&mut buf)),
                                        );
                                    }
                                    // Flip vertically from OpenGL bottom-up
                                    let row_bytes = (w * 4) as usize;
                                    let mut flipped = vec![0u8; buf.len()];
                                    for row in 0..(h as usize) {
                                        let src_off = (h as usize - 1 - row) * row_bytes;
                                        let dst_off = row * row_bytes;
                                        flipped[dst_off..dst_off + row_bytes]
                                            .copy_from_slice(&buf[src_off..src_off + row_bytes]);
                                    }
                                    let _ = image::save_buffer(
                                        png_path,
                                        &flipped,
                                        w as u32,
                                        h as u32,
                                        image::ColorType::Rgba8,
                                    );
                                }
                            }
                        }
                    })),
                };
                ui.painter().add(cb);

                // Draw 3D Transform Gizmo overlay in Edit Mode
                if self.mode == AppMode::Edit {
                    if let Some(center) = gizmo_center {
                        let active_ax = self.gizmo_drag.as_ref().map(|d| d.axis).or_else(|| {
                            ctx.input(|i| i.pointer.hover_pos()).and_then(|hp| {
                                hit_test_gizmo(
                                    &self.camera,
                                    rect,
                                    center,
                                    self.active_tool,
                                    self.gizmo_scale,
                                    hp,
                                )
                            })
                        });
                        draw_gizmo_egui(
                            ui.painter(),
                            &self.camera,
                            rect,
                            center,
                            self.active_tool,
                            self.gizmo_scale,
                            active_ax,
                        );
                    }
                }

                // Top-left Blender Stats HUD
                if let Some(sc) = &self.scene {
                    let (verts, tris) = sc.stats();
                    let mode_str = match self.mode {
                        AppMode::View => "VIEW (LOCKED)",
                        AppMode::Edit => "EDIT",
                        AppMode::Render => "RENDER",
                    };
                    ui.painter().text(
                        egui::pos2(rect.left() + 10.0, rect.top() + 10.0),
                        egui::Align2::LEFT_TOP,
                        format!("{mode_str} | Parts: {} | Verts: {verts} | Tris: {tris}", sc.nodes.len()),
                        egui::FontId::proportional(12.0),
                        egui::Color32::from_rgba_unmultiplied(230, 230, 230, 200),
                    );
                }
            });

        // Preferences / Keymap Modal (non-hardcoded UI/UX)
        if self.show_prefs {
            self.draw_preferences_window(ctx);
        }
    }
}

impl MiniBlenderApp {
    fn draw_transform_props(&mut self, ui: &mut egui::Ui) {
        if self.mode == AppMode::View {
            ui.colored_label(
                egui::Color32::from_rgb(235, 180, 75),
                "View Mode (Read-Only) — Switch to Edit Mode (Tab) to transform.",
            );
        }
        let Some(ni) = self.selected_node else {
            ui.label("Select a part in the Outliner.");
            return;
        };
        let is_edit = self.mode == AppMode::Edit;
        let mut do_drop = false;
        let mut do_center = false;
        {
            let Some(sc) = &mut self.scene else { return };
            if ni >= sc.nodes.len() {
                return;
            }

            ui.strong(format!("Part: {}", sc.nodes[ni].name));
            ui.add_enabled_ui(is_edit, |ui| {
                let cur_parent = sc.nodes[ni].parent;
                let parent_label = cur_parent
                    .and_then(|p| sc.nodes.get(p))
                    .map(|n| n.name.clone())
                    .unwrap_or_else(|| "None (Root)".into());
                let subtree = sc.collect_subtree(ni);
                let mut new_parent_pick: Option<Option<usize>> = None;
                ui.horizontal(|ui| {
                    ui.label("Parent:");
                    egui::ComboBox::from_id_salt(("parent_pick", ni))
                        .selected_text(parent_label)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(cur_parent.is_none(), "None (Root)").clicked() {
                                new_parent_pick = Some(None);
                            }
                            for (pi, pn) in sc.nodes.iter().enumerate() {
                                if pn.deleted || subtree.contains(&pi) {
                                    continue;
                                }
                                if ui.selectable_label(cur_parent == Some(pi), &pn.name).clicked() {
                                    new_parent_pick = Some(Some(pi));
                                }
                            }
                        });
                });
                if let Some(np) = new_parent_pick {
                    sc.set_parent(ni, np);
                }
            });
            let mut changed = false;
            let mut dragging = false;

            let mut t = sc.nodes[ni].user_translation;
            ui.add_enabled_ui(is_edit, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Location (m)");
                    if ui.small_button("Reset").on_hover_text("Reset Position only").clicked() {
                        t = Vec3::ZERO;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    let rx = ui.add(egui::DragValue::new(&mut t.x).speed(0.02).prefix("X:"));
                    let ry = ui.add(egui::DragValue::new(&mut t.y).speed(0.02).prefix("Y:"));
                    let rz = ui.add(egui::DragValue::new(&mut t.z).speed(0.02).prefix("Z:"));
                    changed |= rx.changed() || ry.changed() || rz.changed();
                    dragging |= rx.dragged() || ry.dragged() || rz.dragged();
                });

                let (mut rx_deg, mut ry_deg, mut rz_deg) = sc.nodes[ni].user_rotation.to_euler(EulerRot::XYZ);
                rx_deg = rx_deg.to_degrees();
                ry_deg = ry_deg.to_degrees();
                rz_deg = rz_deg.to_degrees();
                ui.horizontal(|ui| {
                    ui.label("Rotation (deg)");
                    if ui.small_button("Reset").on_hover_text("Reset Rotation only").clicked() {
                        sc.nodes[ni].user_rotation = Quat::IDENTITY;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    let a = ui.add(egui::DragValue::new(&mut rx_deg).speed(1.0).prefix("X:"));
                    let b = ui.add(egui::DragValue::new(&mut ry_deg).speed(1.0).prefix("Y:"));
                    let c = ui.add(egui::DragValue::new(&mut rz_deg).speed(1.0).prefix("Z:"));
                    if a.changed() || b.changed() || c.changed() {
                        sc.nodes[ni].user_rotation = Quat::from_euler(
                            EulerRot::XYZ,
                            rx_deg.to_radians(),
                            ry_deg.to_radians(),
                            rz_deg.to_radians(),
                        );
                        changed = true;
                    }
                    dragging |= a.dragged() || b.dragged() || c.dragged();
                });

                let mut s = sc.nodes[ni].user_scale;
                ui.horizontal(|ui| {
                    ui.label("Scale");
                    if ui.small_button("Reset").on_hover_text("Reset Scale only").clicked() {
                        s = Vec3::ONE;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    let sx = ui.add(egui::DragValue::new(&mut s.x).speed(0.02).range(0.05..=20.0).prefix("X:"));
                    let sy = ui.add(egui::DragValue::new(&mut s.y).speed(0.02).range(0.05..=20.0).prefix("Y:"));
                    let sz = ui.add(egui::DragValue::new(&mut s.z).speed(0.02).range(0.05..=20.0).prefix("Z:"));
                    changed |= sx.changed() || sy.changed() || sz.changed();
                    dragging |= sx.dragged() || sy.dragged() || sz.dragged();
                });

                ui.add_space(4.0);
                ui.label("Rotation / Scale Pivot:");
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Pivot → Center").on_hover_text("Rotate & scale in-place around part center").clicked() {
                        sc.set_pivot_to_center(ni);
                    }
                    if ui.small_button("Pivot → Origin").on_hover_text("Rotate & scale around (0,0,0)").clicked() {
                        sc.reset_pivot_to_origin(ni);
                    }
                });

                ui.separator();
                let (pv, pt) = sc.node_stats(ni);
                let (sv, st) = sc.stats();
                ui.strong(format!("Mesh Topology ({pv} verts, {pt} tris)"));
                ui.small(format!("Scene Total: {sv} verts, {st} tris"));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button("🔺 Subdivide (4×)")
                        .on_hover_text("Loop Subdivision: splits each triangle into 4 smooth triangles while keeping sharp creases")
                        .clicked()
                    {
                        sc.subdivide_node(ni, true, 40.0);
                        let (_, nt) = sc.node_stats(ni);
                        self.status_msg = format!("Subdivided '{}' -> {} tris", sc.nodes[ni].name, nt);
                    }
                    if ui
                        .small_button("🔺 Flat Split (4×)")
                        .on_hover_text("Subdivide triangles 4× without smoothing curvature")
                        .clicked()
                    {
                        sc.subdivide_node(ni, false, 40.0);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("✨ Smooth").on_hover_text("Compute crease-aware smooth normals (40°)").clicked() {
                        sc.smooth_node_normals(ni, 40.0);
                        self.status_msg = format!("Smoothed normals on '{}'", sc.nodes[ni].name);
                    }
                    if ui.small_button("◇ Flat").on_hover_text("Use flat faceted triangle normals").clicked() {
                        sc.flatten_node_normals(ni);
                    }
                    if ui
                        .small_button("🔺 Subdivide All")
                        .on_hover_text("Apply Loop Subdivision (4× tris) to every part in the scene")
                        .clicked()
                    {
                        let count = sc.nodes.len();
                        for idx in 0..count {
                            if !sc.nodes[idx].deleted {
                                sc.subdivide_node(idx, true, 40.0);
                            }
                        }
                        let (_, tot_t) = sc.stats();
                        self.status_msg = format!("Subdivided all parts -> {tot_t} total tris");
                    }
                });

                if dragging && self.edit_snapshot.is_none() {
                    self.edit_snapshot = Some((
                        ni,
                        NodeTransform {
                            translation: sc.nodes[ni].user_translation,
                            rotation: sc.nodes[ni].user_rotation,
                            scale: sc.nodes[ni].user_scale,
                        },
                    ));
                }

                if changed {
                    sc.nodes[ni].user_translation = t;
                    sc.nodes[ni].user_scale = s;
                    sc.update_world_matrices();
                }

                if !dragging {
                    if let Some((snap_idx, before)) = self.edit_snapshot.take() {
                        if snap_idx == ni {
                            let after = NodeTransform {
                                translation: sc.nodes[ni].user_translation,
                                rotation: sc.nodes[ni].user_rotation,
                                scale: sc.nodes[ni].user_scale,
                            };
                            self.history.push(Command::TransformNode {
                                node_idx: ni,
                                label: format!("Transform {}", sc.nodes[ni].name),
                                before,
                                after,
                            });
                        }
                    }
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Drop to Floor (Z=0)").clicked() {
                        do_drop = true;
                    }
                    if ui.small_button("Center XY").clicked() {
                        do_center = true;
                    }
                });
                ui.add_space(4.0);
                if ui.button("Reset Part Transform").clicked() {
                    let before = NodeTransform {
                        translation: sc.nodes[ni].user_translation,
                        rotation: sc.nodes[ni].user_rotation,
                        scale: sc.nodes[ni].user_scale,
                    };
                    sc.nodes[ni].user_translation = Vec3::ZERO;
                    sc.nodes[ni].user_rotation = Quat::IDENTITY;
                    sc.nodes[ni].user_scale = Vec3::ONE;
                    let name = sc.nodes[ni].name.clone();
                    sc.update_world_matrices();
                    self.history.push(Command::TransformNode {
                        node_idx: ni,
                        label: format!("Reset {name}"),
                        before,
                        after: NodeTransform {
                            translation: Vec3::ZERO,
                            rotation: Quat::IDENTITY,
                            scale: Vec3::ONE,
                        },
                    });
                }
            });
        }
        if do_drop {
            self.drop_to_floor();
        }
        if do_center {
            self.center_xy();
        }
    }

    fn draw_text_props(&mut self, ui: &mut egui::Ui) {
        if self.mode == AppMode::View {
            ui.colored_label(
                egui::Color32::from_rgb(235, 180, 75),
                "View Mode (Read-Only) — Switch to Edit Mode (Tab) to edit 3D Text.",
            );
        }
        let Some(ni) = self.selected_node else {
            ui.label("Select a 3D Text object (or click 'T Text' to create one).");
            return;
        };
        let is_edit = self.mode == AppMode::Edit;
        let Some(sc) = &mut self.scene else { return };
        if sc.nodes.get(ni).and_then(|n| n.text_props.as_ref()).is_none() {
            ui.label("Selected part is not a 3D Text object.");
            if is_edit && ui.button("Add New 3D Text").clicked() {
                let new_ni = sc.add_text3d(Text3DProps::default());
                self.selected_node = Some(new_ni);
            }
            return;
        }

        let mut changed = false;
        ui.add_enabled_ui(is_edit, |ui| {
            let props = sc.nodes[ni].text_props.as_mut().unwrap();
            ui.strong("3D Text Properties");
            ui.label("Text:");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut props.text)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
            changed |= ui
                .add(egui::Slider::new(&mut props.size, 0.1..=5.0).text("Font Size"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut props.depth, 0.02..=2.0).text("Extrude Depth"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut props.letter_spacing, 0.8..=2.5).text("Spacing"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut props.bold, 0.5..=1.4).text("Thickness"))
                .changed();
            ui.horizontal(|ui| {
                ui.label("Align:");
                changed |= ui.selectable_value(&mut props.align, 0, "Left").changed();
                changed |= ui.selectable_value(&mut props.align, 1, "Center").changed();
                changed |= ui.selectable_value(&mut props.align, 2, "Right").changed();
            });
        });

        if changed {
            let short: String = sc.nodes[ni]
                .text_props
                .as_ref()
                .unwrap()
                .text
                .chars()
                .take(12)
                .collect();
            sc.nodes[ni].name = format!("Text3D_{short}");
            sc.rebuild_text3d(ni);
            sc.set_pivot_to_center(ni);
        }
    }

    fn draw_material_props(&mut self, ui: &mut egui::Ui) {
        if self.mode == AppMode::View {
            ui.colored_label(
                egui::Color32::from_rgb(235, 180, 75),
                "View Mode (Read-Only) — Switch to Edit Mode (Tab) to edit materials.",
            );
        }
        let Some(ni) = self.selected_node else {
            ui.label("Select a part to inspect its material.");
            return;
        };
        let is_edit = self.mode == AppMode::Edit;
        let Some(sc) = &mut self.scene else { return };
        let Some(mi) = sc.nodes.get(ni).and_then(|n| n.mesh_idx) else {
            ui.label("Selected node has no mesh.");
            return;
        };
        let mat_idx = sc.meshes.get(mi).and_then(|p| p.first()).and_then(|p| p.material_idx);
        let Some(mid) = mat_idx else {
            ui.label("Default material (no PBR material assigned).");
            return;
        };
        let Some(mat) = sc.materials.get_mut(mid) else {
            return;
        };

        let mut do_key_mat = false;
        ui.strong(format!("Principled BSDF: {}", mat.name));
        ui.add_enabled_ui(is_edit, |ui| {
            let before = mat.base_color;
            let mut rgb = [mat.base_color[0], mat.base_color[1], mat.base_color[2]];
            ui.horizontal(|ui| {
                ui.label("Base Color:");
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    mat.base_color = [rgb[0], rgb[1], rgb[2], before[3]];
                    let after = mat.base_color;
                    let mname = mat.name.clone();
                    self.history.push(Command::SetMaterialColor {
                        mat_idx: mid,
                        label: format!("Color {mname}"),
                        before,
                        after,
                    });
                }
                if ui
                    .small_button(format!("🎨 Key @ {:.2}s", self.anim_time))
                    .on_hover_text("Keyframe Base Color, Emission, Metallic & Roughness at current timeline time")
                    .clicked()
                {
                    do_key_mat = true;
                }
            });
            ui.add(egui::Slider::new(&mut mat.base_color[3], 0.05..=1.0).text("Alpha"));
            ui.add(egui::Slider::new(&mut mat.metallic, 0.0..=1.0).text("Metallic"));
            ui.add(egui::Slider::new(&mut mat.roughness, 0.05..=1.0).text("Roughness"));
            ui.add(egui::Slider::new(&mut mat.specular, 0.0..=2.0).text("Specular"));
            ui.add(egui::Slider::new(&mut mat.clearcoat, 0.0..=1.0).text("Clearcoat"));
            ui.add(egui::Slider::new(&mut mat.rim_strength, 0.0..=2.0).text("Rim / Fresnel"));
            ui.add(egui::Slider::new(&mut mat.reflect_boost, 0.0..=1.5).text("Reflection"));

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Emission:");
                ui.color_edit_button_rgb(&mut mat.emissive);
            });
            ui.add(egui::Slider::new(&mut mat.emissive_strength, 0.0..=4.0).text("Emit Strength"));

            ui.separator();
            ui.label("Quick Presets:");
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Plastic").clicked() {
                    mat.metallic = 0.0;
                    mat.roughness = 0.35;
                    mat.clearcoat = 0.2;
                    mat.base_color[3] = 1.0;
                }
                if ui.small_button("Steel").clicked() {
                    mat.metallic = 0.92;
                    mat.roughness = 0.22;
                    mat.reflect_boost = 0.6;
                    mat.base_color = [0.70, 0.74, 0.78, 1.0];
                }
                if ui.small_button("Gold").clicked() {
                    mat.metallic = 0.95;
                    mat.roughness = 0.18;
                    mat.reflect_boost = 0.7;
                    mat.base_color = [0.96, 0.76, 0.24, 1.0];
                }
                if ui.small_button("Glass").clicked() {
                    mat.metallic = 0.05;
                    mat.roughness = 0.06;
                    mat.clearcoat = 0.9;
                    mat.base_color[3] = 0.45;
                }
                if ui.small_button("Glow").clicked() {
                    mat.emissive = [rgb[0], rgb[1], rgb[2]];
                    mat.emissive_strength = 2.0;
                }
            });

            ui.separator();
            ui.strong("Custom Shaders (Save & Export)");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_shader_name)
                        .hint_text("Shader name...")
                        .desired_width(115.0),
                );
                if ui.button("Save").clicked() {
                    let sname = self.new_shader_name.trim();
                    if !sname.is_empty() {
                        let preset = mat.to_preset(sname);
                        self.custom_shaders.retain(|p| p.name != preset.name);
                        self.custom_shaders.push(preset);
                        if let Ok(json) = serde_json::to_string_pretty(&self.custom_shaders) {
                            let _ = std::fs::write(&self.shaders_path, json);
                        }
                        self.status_msg = format!("Saved custom shader '{sname}'");
                    }
                }
                if ui.button("Export...").clicked() {
                    let preset = mat.to_preset(if self.new_shader_name.trim().is_empty() {
                        &mat.name
                    } else {
                        self.new_shader_name.trim()
                    });
                    if let Some(dst) = rfd::FileDialog::new()
                        .add_filter("Shader JSON", &["json"])
                        .set_file_name(format!("{}.shader.json", preset.name))
                        .save_file()
                    {
                        if let Ok(json) = serde_json::to_string_pretty(&preset) {
                            let _ = std::fs::write(&dst, json);
                            self.status_msg = format!("Exported shader to '{}'", dst.display());
                        }
                    }
                }
            });
            if !self.custom_shaders.is_empty() {
                let mut apply_idx: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, sp) in self.custom_shaders.iter().enumerate() {
                        if ui.small_button(&sp.name).clicked() {
                            apply_idx = Some(i);
                        }
                    }
                });
                if let Some(i) = apply_idx {
                    mat.apply_preset(&self.custom_shaders[i]);
                    self.status_msg = format!("Applied shader '{}'", self.custom_shaders[i].name);
                }
            }
            if mat.texture_idx.is_some() {
                ui.add_space(4.0);
                ui.small("Texture: Embedded glTF texture active");
            }
        });
        if do_key_mat {
            sc.insert_material_keyframe(self.active_clip, mid, self.anim_time);
            self.status_msg = format!("Keyframed color/material at {:.2}s", self.anim_time);
        }
    }

    fn draw_light_render_props(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.strong("Environment & Floor");
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.show_floor, "Studio Floor");
                ui.checkbox(&mut self.show_shadows, "Soft Shadow");
            });
            ui.horizontal(|ui| {
                ui.label("Sky:");
                egui::ComboBox::from_id_salt("sky_preset")
                    .selected_text(&self.bg_preset)
                    .show_ui(ui, |ui| {
                        for p in [
                            "Studio Dark",
                            "Warm Sunset",
                            "Cool Studio",
                            "Blueprint",
                            "Light Clay",
                            "Transparent",
                        ] {
                            ui.selectable_value(&mut self.bg_preset, p.to_string(), p);
                        }
                    });
            });

            ui.separator();
            ui.strong("Key Sun Light");
            ui.add(egui::Slider::new(&mut self.light.azimuth_deg, 0.0..=360.0).text("Azimuth"));
            ui.add(egui::Slider::new(&mut self.light.elevation_deg, 5.0..=88.0).text("Elevation"));
            ui.add(egui::Slider::new(&mut self.light.intensity, 0.0..=3.5).text("Power"));
            ui.horizontal(|ui| {
                ui.label("Key Color:");
                ui.color_edit_button_rgb(&mut self.light.color);
            });

            ui.separator();
            ui.strong("Fill Light");
            ui.add(egui::Slider::new(&mut self.light.fill_azimuth_deg, 0.0..=360.0).text("Fill Azimuth"));
            ui.add(egui::Slider::new(&mut self.light.fill_elevation_deg, 5.0..=88.0).text("Fill Elev"));
            ui.add(egui::Slider::new(&mut self.light.fill_intensity, 0.0..=2.5).text("Fill Power"));
            ui.horizontal(|ui| {
                ui.label("Fill Color:");
                ui.color_edit_button_rgb(&mut self.light.fill_color);
            });

            ui.separator();
            ui.strong("Rim Backlight");
            ui.add(egui::Slider::new(&mut self.light.rim_azimuth_deg, 0.0..=360.0).text("Rim Azimuth"));
            ui.add(egui::Slider::new(&mut self.light.rim_elevation_deg, 5.0..=88.0).text("Rim Elev"));
            ui.add(egui::Slider::new(&mut self.light.rim_intensity, 0.0..=2.5).text("Rim Power"));
            ui.horizontal(|ui| {
                ui.label("Rim Color:");
                ui.color_edit_button_rgb(&mut self.light.rim_color);
            });

            ui.separator();
            ui.strong("Point Lights (Movable)");
            for i in 0..2 {
                let pt = &mut self.light.point_lights[i];
                ui.horizontal(|ui| {
                    ui.checkbox(&mut pt.enabled, format!("Point {}", i + 1));
                    ui.color_edit_button_rgb(&mut pt.color);
                    ui.add(egui::DragValue::new(&mut pt.intensity).range(0.0..=10.0).speed(0.1).prefix("P:"));
                    ui.add(egui::DragValue::new(&mut pt.range).range(0.5..=30.0).speed(0.2).prefix("R:"));
                });
                if pt.enabled {
                    ui.horizontal(|ui| {
                        ui.label("Pos:");
                        ui.add(egui::DragValue::new(&mut pt.pos[0]).speed(0.1).prefix("X:"));
                        ui.add(egui::DragValue::new(&mut pt.pos[1]).speed(0.1).prefix("Y:"));
                        ui.add(egui::DragValue::new(&mut pt.pos[2]).speed(0.1).prefix("Z:"));
                    });
                }
            }

            ui.separator();
            ui.add(egui::Slider::new(&mut self.light.env_reflection, 0.0..=1.5).text("Env Reflect"));
            ui.add(egui::Slider::new(&mut self.light.ambient, 0.0..=1.0).text("Ambient"));

            ui.separator();
            ui.label("Lighting Presets:");
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Studio").clicked() {
                    self.light = RenderLightSettings::default();
                }
                if ui.small_button("Golden Hour").clicked() {
                    self.light = RenderLightSettings {
                        azimuth_deg: 38.0,
                        elevation_deg: 16.0,
                        intensity: 1.8,
                        color: [1.0, 0.78, 0.52],
                        fill_azimuth_deg: 220.0,
                        fill_elevation_deg: 24.0,
                        fill_intensity: 0.45,
                        fill_color: [0.55, 0.70, 1.0],
                        env_reflection: 0.65,
                        ambient: 0.25,
                        ..RenderLightSettings::default()
                    };
                }
                if ui.small_button("Moonlight").clicked() {
                    self.light = RenderLightSettings {
                        azimuth_deg: 210.0,
                        elevation_deg: 42.0,
                        intensity: 1.1,
                        color: [0.62, 0.76, 1.0],
                        fill_azimuth_deg: 35.0,
                        fill_elevation_deg: 20.0,
                        fill_intensity: 0.35,
                        fill_color: [0.40, 0.52, 0.85],
                        env_reflection: 0.55,
                        ambient: 0.16,
                        ..RenderLightSettings::default()
                    };
                }
            });

            ui.separator();
            ui.strong("Render Export");
            ui.checkbox(&mut self.transparent_png, "Transparent PNG Background");
            if ui.button("📷 Save Render Snapshot (.png)...").clicked() {
                self.capture_png_dialog();
            }
            ui.horizontal(|ui| {
                if ui.button("🔄 Export 360° Turntable").clicked() {
                    self.start_sequence_export_dialog(true);
                }
                if ui.button("🎞 Export Anim Frames").clicked() {
                    self.start_sequence_export_dialog(false);
                }
            });
        });
    }

    fn draw_keyframe_editor_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("keyframe_editor_panel")
            .resizable(true)
            .min_height(140.0)
            .default_height(210.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("📊 Keyframe Editor (Dope Sheet & Properties)");
                    ui.separator();
                    ui.selectable_value(&mut self.keyframe_filter, 0, "All");
                    ui.selectable_value(&mut self.keyframe_filter, 1, "Transforms");
                    ui.selectable_value(&mut self.keyframe_filter, 2, "Colors / Materials");
                    ui.selectable_value(&mut self.keyframe_filter, 3, "Camera");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕ Hide").clicked() {
                            self.show_keyframe_editor = false;
                        }
                    });
                });
                ui.separator();

                let Some(sc) = &mut self.scene else {
                    ui.label("No scene loaded.");
                    return;
                };
                if sc.animations.is_empty() {
                    ui.label("No keyframes yet. Select a part and press I (transform) or 🎨 Key (color) to add one.");
                    return;
                }
                let clip_idx = self.active_clip.min(sc.animations.len() - 1);
                let mut need_reapply = false;
                let mut jump_to: Option<f32> = None;
                let mut del_node_key: Option<(usize, f32)> = None;
                let mut del_mat_key: Option<(usize, usize)> = None;
                let mut del_cam_key: Option<usize> = None;

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let clip = &mut sc.animations[clip_idx];
                    let dur = clip.duration;

                    // 1. Transform Keyframes
                    if self.keyframe_filter == 0 || self.keyframe_filter == 1 {
                        if !clip.channels.is_empty() {
                            ui.strong("Transform Keyframes");
                        }
                        for ch in &mut clip.channels {
                            let node_name = sc
                                .nodes
                                .get(ch.node_idx)
                                .map(|n| n.name.as_str())
                                .unwrap_or("Node");
                            let kind = match ch.values {
                                scene::ChannelValues::Translations(_) => "Pos",
                                scene::ChannelValues::Rotations(_) => "Rot",
                                scene::ChannelValues::Scales(_) => "Scale",
                            };
                            ui.push_id((ch.node_idx, kind), |ui| {
                                egui::CollapsingHeader::new(format!(
                                    "{node_name} — {kind} ({} keys)",
                                    ch.times.len()
                                ))
                                .default_open(true)
                                .show(ui, |ui| {
                                    for ki in 0..ch.times.len() {
                                        let kt = ch.times[ki];
                                        ui.horizontal(|ui| {
                                            if ui.small_button(format!("▶ {kt:.2}s")).clicked() {
                                                jump_to = Some(kt);
                                            }
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut ch.times[ki])
                                                        .range(0.0..=dur.max(30.0))
                                                        .speed(0.02)
                                                        .prefix("t:")
                                                        .suffix("s"),
                                                )
                                                .changed()
                                            {
                                                need_reapply = true;
                                            }
                                            match &mut ch.values {
                                                scene::ChannelValues::Translations(v) if ki < v.len() => {
                                                    let mut p = v[ki];
                                                    let cx = ui.add(egui::DragValue::new(&mut p.x).speed(0.02).prefix("X:")).changed();
                                                    let cy = ui.add(egui::DragValue::new(&mut p.y).speed(0.02).prefix("Y:")).changed();
                                                    let cz = ui.add(egui::DragValue::new(&mut p.z).speed(0.02).prefix("Z:")).changed();
                                                    if cx || cy || cz {
                                                        v[ki] = p;
                                                        need_reapply = true;
                                                    }
                                                }
                                                scene::ChannelValues::Rotations(v) if ki < v.len() => {
                                                    let (rx, ry, rz) = v[ki].to_euler(EulerRot::XYZ);
                                                    let (mut dx, mut dy, mut dz) =
                                                        (rx.to_degrees(), ry.to_degrees(), rz.to_degrees());
                                                    let cx = ui.add(egui::DragValue::new(&mut dx).speed(1.0).prefix("RX:").suffix("°")).changed();
                                                    let cy = ui.add(egui::DragValue::new(&mut dy).speed(1.0).prefix("RY:").suffix("°")).changed();
                                                    let cz = ui.add(egui::DragValue::new(&mut dz).speed(1.0).prefix("RZ:").suffix("°")).changed();
                                                    if cx || cy || cz {
                                                        v[ki] = Quat::from_euler(
                                                            EulerRot::XYZ,
                                                            dx.to_radians(),
                                                            dy.to_radians(),
                                                            dz.to_radians(),
                                                        );
                                                        need_reapply = true;
                                                    }
                                                }
                                                scene::ChannelValues::Scales(v) if ki < v.len() => {
                                                    let mut s = v[ki];
                                                    let cx = ui.add(egui::DragValue::new(&mut s.x).speed(0.02).prefix("SX:")).changed();
                                                    let cy = ui.add(egui::DragValue::new(&mut s.y).speed(0.02).prefix("SY:")).changed();
                                                    let cz = ui.add(egui::DragValue::new(&mut s.z).speed(0.02).prefix("SZ:")).changed();
                                                    if cx || cy || cz {
                                                        v[ki] = s;
                                                        need_reapply = true;
                                                    }
                                                }
                                                _ => {}
                                            }
                                            if ui.small_button("🗑").on_hover_text("Delete keyframe").clicked() {
                                                del_node_key = Some((ch.node_idx, kt));
                                            }
                                        });
                                    }
                                });
                            });
                        }
                    }

                    // 2. Color / Material Keyframes
                    if self.keyframe_filter == 0 || self.keyframe_filter == 2 {
                        if !clip.material_keys.is_empty() {
                            ui.separator();
                            ui.strong("Color & Material Keyframes");
                        }
                        for mk in &mut clip.material_keys {
                            let mname = sc
                                .materials
                                .get(mk.mat_idx)
                                .map(|m| m.name.as_str())
                                .unwrap_or("Material");
                            ui.push_id(("mat_kf", mk.mat_idx), |ui| {
                                egui::CollapsingHeader::new(format!(
                                    "🎨 {mname} ({} keys)",
                                    mk.times.len()
                                ))
                                .default_open(true)
                                .show(ui, |ui| {
                                    for ki in 0..mk.times.len() {
                                        let kt = mk.times[ki];
                                        ui.horizontal(|ui| {
                                            if ui.small_button(format!("▶ {kt:.2}s")).clicked() {
                                                jump_to = Some(kt);
                                            }
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut mk.times[ki])
                                                        .range(0.0..=dur.max(30.0))
                                                        .speed(0.02)
                                                        .prefix("t:")
                                                        .suffix("s"),
                                                )
                                                .changed()
                                            {
                                                need_reapply = true;
                                            }
                                            if ki < mk.base_colors.len() {
                                                let mut rgb = [
                                                    mk.base_colors[ki][0],
                                                    mk.base_colors[ki][1],
                                                    mk.base_colors[ki][2],
                                                ];
                                                ui.label("Color:");
                                                if ui.color_edit_button_rgb(&mut rgb).changed() {
                                                    mk.base_colors[ki][0] = rgb[0];
                                                    mk.base_colors[ki][1] = rgb[1];
                                                    mk.base_colors[ki][2] = rgb[2];
                                                    need_reapply = true;
                                                }
                                                if ui
                                                    .add(
                                                        egui::DragValue::new(&mut mk.base_colors[ki][3])
                                                            .range(0.05..=1.0)
                                                            .speed(0.02)
                                                            .prefix("A:"),
                                                    )
                                                    .changed()
                                                {
                                                    need_reapply = true;
                                                }
                                            }
                                            if ki < mk.emissives.len() {
                                                ui.label("Emit:");
                                                if ui.color_edit_button_rgb(&mut mk.emissives[ki]).changed() {
                                                    need_reapply = true;
                                                }
                                            }
                                            if ki < mk.emissive_strengths.len()
                                                && ui
                                                    .add(
                                                        egui::DragValue::new(&mut mk.emissive_strengths[ki])
                                                            .range(0.0..=4.0)
                                                            .speed(0.05)
                                                            .prefix("ES:"),
                                                    )
                                                    .changed()
                                            {
                                                need_reapply = true;
                                            }
                                            if ki < mk.metallic.len()
                                                && ui
                                                    .add(
                                                        egui::DragValue::new(&mut mk.metallic[ki])
                                                            .range(0.0..=1.0)
                                                            .speed(0.02)
                                                            .prefix("M:"),
                                                    )
                                                    .changed()
                                            {
                                                need_reapply = true;
                                            }
                                            if ki < mk.roughness.len()
                                                && ui
                                                    .add(
                                                        egui::DragValue::new(&mut mk.roughness[ki])
                                                            .range(0.05..=1.0)
                                                            .speed(0.02)
                                                            .prefix("R:"),
                                                    )
                                                    .changed()
                                            {
                                                need_reapply = true;
                                            }
                                            if ui.small_button("🗑").on_hover_text("Delete color keyframe").clicked() {
                                                del_mat_key = Some((mk.mat_idx, ki));
                                            }
                                        });
                                    }
                                });
                            });
                        }
                    }

                    // 3. Camera Keyframes
                    if self.keyframe_filter == 0 || self.keyframe_filter == 3 {
                        if !clip.camera_keys.is_empty() {
                            ui.separator();
                            ui.strong(format!("📷 Camera Keyframes ({})", clip.camera_keys.len()));
                            for ki in 0..clip.camera_keys.len() {
                                let kt = clip.camera_keys[ki].time;
                                ui.horizontal(|ui| {
                                    if ui.small_button(format!("▶ {kt:.2}s")).clicked() {
                                        jump_to = Some(kt);
                                    }
                                    let ck = &mut clip.camera_keys[ki];
                                    need_reapply |= ui.add(egui::DragValue::new(&mut ck.time).range(0.0..=dur.max(30.0)).speed(0.02).prefix("t:").suffix("s")).changed();
                                    need_reapply |= ui.add(egui::DragValue::new(&mut ck.yaw).speed(0.02).prefix("Yaw:")).changed();
                                    need_reapply |= ui.add(egui::DragValue::new(&mut ck.pitch).range(-1.5..=1.5).speed(0.02).prefix("Pitch:")).changed();
                                    need_reapply |= ui.add(egui::DragValue::new(&mut ck.distance).range(0.2..=100.0).speed(0.1).prefix("Dist:")).changed();
                                    need_reapply |= ui.add(egui::DragValue::new(&mut ck.fov_deg).range(15.0..=90.0).speed(0.5).prefix("FOV:")).changed();
                                    if ui.small_button("🗑").on_hover_text("Delete camera keyframe").clicked() {
                                        del_cam_key = Some(ki);
                                    }
                                });
                            }
                        }
                    }
                });

                if let Some((ni, kt)) = del_node_key {
                    sc.delete_keyframe(clip_idx, ni, kt);
                    need_reapply = true;
                }
                if let Some((mid, ki)) = del_mat_key {
                    sc.delete_material_keyframe(clip_idx, mid, ki);
                    need_reapply = true;
                }
                if let Some(ki) = del_cam_key {
                    sc.delete_camera_keyframe(clip_idx, ki);
                    need_reapply = true;
                }
                if let Some(jt) = jump_to {
                    self.playing = false;
                    self.anim_time = jt;
                    need_reapply = true;
                }
                if need_reapply {
                    sc.apply_animation(clip_idx, self.anim_time);
                    if self.cam_anim_enabled {
                        if let Some(ck) = sc.sample_camera_keyframe(clip_idx, self.anim_time) {
                            self.camera.target = Vec3::from(ck.target);
                            self.camera.yaw = ck.yaw;
                            self.camera.pitch = ck.pitch;
                            self.camera.distance = ck.distance;
                            self.camera.fov_deg = ck.fov_deg;
                        }
                    }
                }
            });
    }

    fn draw_history_props(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.history.undo.is_empty(), egui::Button::new("Undo")).clicked() {
                self.apply_undo();
            }
            if ui.add_enabled(!self.history.redo.is_empty(), egui::Button::new("Redo")).clicked() {
                self.apply_redo();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for cmd in self.history.undo.iter().rev() {
                ui.small(format!("• {}", cmd.label()));
            }
        });
    }

    fn draw_preferences_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_prefs;
        egui::Window::new("Preferences (Keymap & Theme)")
            .open(&mut open)
            .resizable(true)
            .show(ctx, |ui| {
                ui.strong("Shortcut Keys (Editable)");
                let km = &mut self.config.keymap;
                egui::Grid::new("keymap_grid").num_columns(2).show(ui, |ui| {
                    ui.label("Move / Grab:"); ui.text_edit_singleline(&mut km.grab); ui.end_row();
                    ui.label("Rotate:"); ui.text_edit_singleline(&mut km.rotate); ui.end_row();
                    ui.label("Scale:"); ui.text_edit_singleline(&mut km.scale); ui.end_row();
                    ui.label("Hide Part:"); ui.text_edit_singleline(&mut km.hide); ui.end_row();
                    ui.label("Unhide All:"); ui.text_edit_singleline(&mut km.unhide_all); ui.end_row();
                    ui.label("Frame All:"); ui.text_edit_singleline(&mut km.frame_all); ui.end_row();
                    ui.label("Play / Pause:"); ui.text_edit_singleline(&mut km.toggle_play); ui.end_row();
                    ui.label("Wireframe:"); ui.text_edit_singleline(&mut km.toggle_wireframe); ui.end_row();
                });
                ui.separator();
                ui.strong("Viewport Background");
                ui.color_edit_button_rgb(&mut self.config.theme.bg_viewport);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Save Config").clicked() {
                        self.config.save(&self.config_path);
                        self.status_msg = "Saved mini-blender-config.json".into();
                    }
                    if ui.button("Reset Defaults").clicked() {
                        self.config = AppConfig::default();
                        self.config.save(&self.config_path);
                    }
                });
            });
        self.show_prefs = open;
    }
}

fn draw_outliner_node(
    ui: &mut egui::Ui,
    sc: &LoadedScene,
    idx: usize,
    depth: usize,
    filter: &str,
    selected: &mut Option<usize>,
    vis_toggles: &mut Vec<(usize, bool, String)>,
    exp_toggles: &mut Vec<usize>,
    renaming: &mut Option<(usize, String)>,
    rename_commit: &mut Option<(usize, String)>,
) {
    let node = &sc.nodes[idx];
    if node.deleted {
        return;
    }
    let has_children = node.children.iter().any(|&c| !sc.nodes[c].deleted);
    let matches = filter.is_empty() || node.name.to_lowercase().contains(filter);
    if matches {
        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 10.0);
            if has_children {
                let arrow = if node.expanded { "▾" } else { "▸" };
                if ui.small_button(arrow).clicked() {
                    exp_toggles.push(idx);
                }
            } else {
                ui.add_space(16.0);
            }
            let eye = if node.visible { "👁" } else { "🚫" };
            if ui.small_button(eye).clicked() {
                vis_toggles.push((idx, !node.visible, node.name.clone()));
            }
            let is_renaming = renaming.as_ref().map(|(ri, _)| *ri == idx).unwrap_or(false);
            if is_renaming {
                if let Some((_, buf)) = renaming.as_mut() {
                    let resp = ui.add(egui::TextEdit::singleline(buf).desired_width(110.0));
                    if resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        *rename_commit = Some((idx, buf.clone()));
                    }
                }
            } else {
                let is_sel = *selected == Some(idx);
                let icon = if node.mesh_idx.is_some() { "△" } else { "□" };
                let lbl = ui.selectable_label(is_sel, format!("{icon} {}", node.name));
                if lbl.double_clicked() {
                    *renaming = Some((idx, node.name.clone()));
                } else if lbl.clicked() {
                    *selected = Some(idx);
                }
            }
        });
    }
    if node.expanded || !filter.is_empty() {
        for &c in &node.children {
            draw_outliner_node(
                ui,
                sc,
                c,
                depth + 1,
                filter,
                selected,
                vis_toggles,
                exp_toggles,
                renaming,
                rename_commit,
            );
        }
    }
}

fn shortcut_pressed(ctx: &egui::Context, spec: &str) -> bool {
    let s = spec.trim();
    if s.is_empty() {
        return false;
    }
    let parts: Vec<&str> = s.split('+').map(|p| p.trim()).collect();
    let mut need_alt = false;
    let mut need_shift = false;
    let mut need_ctrl = false;
    let mut key_str = "";
    for p in parts {
        if p.eq_ignore_ascii_case("alt") {
            need_alt = true;
        } else if p.eq_ignore_ascii_case("shift") {
            need_shift = true;
        } else if p.eq_ignore_ascii_case("ctrl") {
            need_ctrl = true;
        } else {
            key_str = p;
        }
    }
    let Some(key) = parse_key(key_str) else {
        return false;
    };
    ctx.input(|i| {
        i.modifiers.alt == need_alt
            && i.modifiers.shift == need_shift
            && i.modifiers.ctrl == need_ctrl
            && i.key_pressed(key)
    })
}

fn parse_key(k: &str) -> Option<egui::Key> {
    match k.to_ascii_uppercase().as_str() {
        "A" => Some(egui::Key::A),
        "B" => Some(egui::Key::B),
        "C" => Some(egui::Key::C),
        "D" => Some(egui::Key::D),
        "E" => Some(egui::Key::E),
        "F" => Some(egui::Key::F),
        "G" => Some(egui::Key::G),
        "H" => Some(egui::Key::H),
        "I" => Some(egui::Key::I),
        "J" => Some(egui::Key::J),
        "K" => Some(egui::Key::K),
        "L" => Some(egui::Key::L),
        "M" => Some(egui::Key::M),
        "N" => Some(egui::Key::N),
        "O" => Some(egui::Key::O),
        "P" => Some(egui::Key::P),
        "Q" => Some(egui::Key::Q),
        "R" => Some(egui::Key::R),
        "S" => Some(egui::Key::S),
        "T" => Some(egui::Key::T),
        "U" => Some(egui::Key::U),
        "V" => Some(egui::Key::V),
        "W" => Some(egui::Key::W),
        "X" => Some(egui::Key::X),
        "Y" => Some(egui::Key::Y),
        "Z" => Some(egui::Key::Z),
        "SPACE" => Some(egui::Key::Space),
        _ => None,
    }
}

fn apply_blender_style(ctx: &egui::Context, cfg: &AppConfig) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(4.0, 3.0);
    style.spacing.window_margin = egui::Margin::same(4);
    style.spacing.button_padding = egui::vec2(5.0, 2.0);
    style.spacing.slider_width = 105.0;
    style.spacing.interact_size = egui::vec2(36.0, 18.0);
    style.visuals.window_fill = egui::Color32::from_rgb(40, 40, 40);
    style.visuals.panel_fill = egui::Color32::from_rgb(44, 44, 44);
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(29, 29, 29);
    let [r, g, b] = cfg.theme.accent_orange;
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(r, g, b);
    ctx.set_style(style);
}

fn detect_workspace_root() -> PathBuf {
    let has_project_folders = |p: &Path| -> bool {
        p.join("output models").exists()
            || p.join("mini blender models").exists()
            || p.join("images").exists()
    };
    if let Ok(cwd) = std::env::current_dir() {
        let mut cur = Some(cwd.as_path());
        for _ in 0..4 {
            if let Some(dir) = cur {
                if has_project_folders(dir) {
                    return dir.to_path_buf();
                }
                cur = dir.parent();
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..4 {
            if let Some(dir) = cur {
                if has_project_folders(dir) {
                    return dir.to_path_buf();
                }
                cur = dir.parent();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 840.0])
            .with_title("Mini-Blender — Lightweight 3D Studio"),
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native(
        "Mini-Blender",
        options,
        Box::new(|cc| Ok(Box::new(MiniBlenderApp::new(cc)))),
    )
}
