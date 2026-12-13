use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeymapConfig {
    pub grab: String,
    pub rotate: String,
    pub scale: String,
    pub hide: String,
    pub unhide_all: String,
    pub frame_all: String,
    pub toggle_play: String,
    pub toggle_grid: String,
    pub toggle_wireframe: String,
}

impl Default for KeymapConfig {
    fn default() -> Self {
        Self {
            grab: "G".into(),
            rotate: "R".into(),
            scale: "S".into(),
            hide: "H".into(),
            unhide_all: "Alt+H".into(),
            frame_all: "F".into(),
            toggle_play: "Space".into(),
            toggle_grid: "Shift+G".into(),
            toggle_wireframe: "Z".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiThemeConfig {
    pub bg_viewport: [f32; 3],
    pub accent_orange: [u8; 3],
    pub left_panel_width: f32,
    pub right_panel_width: f32,
    pub bottom_panel_height: f32,
    pub show_grid: bool,
    pub show_axes: bool,
    pub wireframe: bool,
}

impl Default for UiThemeConfig {
    fn default() -> Self {
        Self {
            bg_viewport: [0.22, 0.22, 0.23],
            accent_orange: [232, 132, 42],
            left_panel_width: 230.0,
            right_panel_width: 280.0,
            bottom_panel_height: 64.0,
            show_grid: true,
            show_axes: true,
            wireframe: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    pub keymap: KeymapConfig,
    pub theme: UiThemeConfig,
}

impl AppConfig {
    pub fn load_or_create(path: &Path) -> Self {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&text) {
                return cfg;
            }
        }
        let cfg = Self::default();
        cfg.save(path);
        cfg
    }

    pub fn save(&self, path: &Path) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelEntry {
    pub name: String,
    pub category: String,
    pub folder_path: String,
    pub glb_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelLibrary {
    pub saved_folders: Vec<String>,
    #[serde(skip)]
    pub entries: Vec<ModelEntry>,
}

impl ModelLibrary {
    pub fn load_or_scan(lib_path: &Path, workspace_root: &Path) -> Self {
        let mut lib = if let Ok(text) = fs::read_to_string(lib_path) {
            serde_json::from_str::<Self>(&text).unwrap_or_default()
        } else {
            Self::default()
        };

        let mut folder_set: BTreeSet<String> = lib
            .saved_folders
            .iter()
            .filter(|f| Path::new(f).exists())
            .cloned()
            .collect();
        for default_dir in ["output models", "mini blender models", "animated-results"] {
            let p = workspace_root.join(default_dir);
            if default_dir != "animated-results" && !p.exists() {
                let _ = fs::create_dir_all(&p);
            }
            if p.exists() {
                folder_set.insert(p.to_string_lossy().to_string());
            }
        }
        lib.saved_folders = folder_set.into_iter().collect();
        lib.rescan();
        lib.save(lib_path);
        lib
    }

    pub fn save(&self, lib_path: &Path) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(lib_path, json);
        }
    }

    pub fn add_folder(&mut self, folder: String, lib_path: &Path) {
        let trimmed = folder.trim().to_string();
        if !trimmed.is_empty() && !self.saved_folders.contains(&trimmed) {
            self.saved_folders.push(trimmed);
            self.rescan();
            self.save(lib_path);
        }
    }

    pub fn rescan(&mut self) {
        self.entries.clear();
        let mut seen_glbs = BTreeSet::new();
        for root_str in &self.saved_folders {
            let root = PathBuf::from(root_str);
            if !root.exists() {
                continue;
            }
            let category = root
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "custom".into());
            scan_dir_for_glb(&root, &category, &mut self.entries, &mut seen_glbs);
        }
        self.entries.sort_by(|a, b| {
            let pri = |p: &str| -> u8 {
                let lower = p.to_ascii_lowercase();
                if lower.ends_with(".glb") || lower.ends_with(".gltf") {
                    0
                } else {
                    1
                }
            };
            a.category
                .cmp(&b.category)
                .then(pri(&a.glb_path).cmp(&pri(&b.glb_path)))
                .then(a.name.cmp(&b.name))
        });
    }
}

fn scan_dir_for_glb(
    dir: &Path,
    category: &str,
    out: &mut Vec<ModelEntry>,
    seen: &mut BTreeSet<String>,
) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir_for_glb(&path, category, out, seen);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if crate::io_formats::is_supported_3d_ext(ext) {
                let glb_str = path.to_string_lossy().to_string();
                if seen.insert(glb_str.clone()) {
                    let folder_path = path
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let name = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "model".into());
                    out.push(ModelEntry {
                        name,
                        category: category.to_string(),
                        folder_path,
                        glb_path: glb_str,
                    });
                }
            }
        }
    }
}
