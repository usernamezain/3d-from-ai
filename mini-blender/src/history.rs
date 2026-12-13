use glam::{Quat, Vec3};

#[derive(Debug, Clone)]
pub struct NodeTransform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

#[derive(Debug, Clone)]
pub enum Command {
    TransformNode {
        node_idx: usize,
        label: String,
        before: NodeTransform,
        after: NodeTransform,
    },
    SetVisibility {
        node_idx: usize,
        label: String,
        before: bool,
        after: bool,
    },
    SetMaterialColor {
        mat_idx: usize,
        label: String,
        before: [f32; 4],
        after: [f32; 4],
    },
    SetDeleted {
        node_indices: Vec<usize>,
        label: String,
        deleted: bool,
    },
    RenameNode {
        node_idx: usize,
        label: String,
        before: String,
        after: String,
    },
}

impl Command {
    pub fn label(&self) -> &str {
        match self {
            Command::TransformNode { label, .. } => label,
            Command::SetVisibility { label, .. } => label,
            Command::SetMaterialColor { label, .. } => label,
            Command::SetDeleted { label, .. } => label,
            Command::RenameNode { label, .. } => label,
        }
    }
}

#[derive(Debug, Default)]
pub struct UndoStack {
    pub undo: Vec<Command>,
    pub redo: Vec<Command>,
}

impl UndoStack {
    pub fn push(&mut self, cmd: Command) {
        self.undo.push(cmd);
        self.redo.clear();
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}
