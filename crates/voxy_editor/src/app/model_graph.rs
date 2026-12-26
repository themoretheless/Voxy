//! Binding is an explicit, undoable scene edit. Copy the saved machine into
//! the component so builds do not depend on the graph file after admission.
use crate::{App, ModelAnimationGraph as Graph, ModelInstance, motion_file::MachineFile};
use std::path::Path;

impl App {
    pub(super) fn choose_graph_binding(&mut self) {
        let root = self.authoring.authoring_project.root();
        let directory = root.join("animations");
        let path = rfd::FileDialog::new()
            .set_directory(if directory.is_dir() {
                directory.as_path()
            } else {
                root
            })
            .set_title("Bind saved animation graph to selected model")
            .add_filter("State machine", &["json"])
            .pick_file();
        if let Some(path) = path {
            self.change_graph_binding(Some(&path));
        }
    }

    pub(super) fn change_graph_binding(&mut self, path: Option<&Path>) {
        self.build.graph_error = self.edit_graph_binding(path).err().map(|e| e.to_string());
        self.panel_cache = None;
        self.update_edit_title();
    }

    fn edit_graph_binding(
        &mut self,
        path: Option<&Path>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.check_model_edit()?;
        if self.model_relink.is_some()
            || self.model_relink_draft.is_some()
            || self.editor_file_status().is_some()
            || self.component_edit.is_some()
        {
            return Err("Finish the current edit before binding a graph.".into());
        }
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("Select a model first.")?;
        let mut document = self.authoring_document()?;
        let object = document
            .objects
            .get_mut(self.selected)
            .ok_or("Missing selected object.")?;
        if let Some(path) = path {
            let root = self.authoring.authoring_project.root();
            let relative = path
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .ok_or("Choose a graph in this project.")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let file = MachineFile::open(root, &relative)?;
            let mut binding = Graph::new(file.document()?)?;
            let id = &self
                .scene
                .component::<ModelInstance>(node)?
                .ok_or("Select a model first.")?
                .asset;
            let assets = self
                .catalog
                .snapshot(id)
                .ok_or("Wait for the model to load.")?;
            let model = assets
                .value()
                .animated
                .as_ref()
                .ok_or("Choose an animated model.")?;
            // Keep authored values with the same name and type when updating.
            if let Some(previous) = self.scene.component::<Graph>(node)? {
                for (key, value) in previous.parameters() {
                    if binding
                        .parameters()
                        .get(key)
                        .is_some_and(|v| std::mem::discriminant(v) == std::mem::discriminant(value))
                    {
                        binding.set(key, *value)?;
                    }
                }
            }
            binding.clone().bind(model)?;
            let value = serde_json::to_value(binding)?;
            if object.components.get(Graph::CODEC) == Some(&value) {
                return Ok(());
            }
            object.components.insert(Graph::CODEC.into(), value);
        } else if object.components.remove(Graph::CODEC).is_none() {
            return Err("The selected model has no graph.".into());
        }
        let next = self.validate_authoring_document(&document)?;
        self.authoring
            .history
            .as_mut()
            .ok_or("Missing authoring history.")?
            .commit(document, &self.authoring.authoring_project.registry)?;
        self.restore_authoring()?;
        self.authoring.next_object_id = next;
        Ok(())
    }
}
