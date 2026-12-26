//! Sizes of a model that was built from a part file.
//!
//! An edit only changes the wanted sizes in the scene undo store. The model
//! worker then builds the model again until the file matches, so undo and redo
//! need no code of their own.
use crate::audio_settings::PartSizesDraft;
use crate::prefab_authoring::model_insertion::ModelInput;
use crate::*;
use std::sync::Weak;
use voxy_part::{Record, Size};

/// What Play and closing answer meanwhile. It goes away with the last build.
pub(crate) const STILL_BUILDING: &str = "A part is still being built. Try again in a moment.";

type Changes = BTreeMap<String, f64>;

#[derive(Debug, Default)]
pub(crate) struct State {
    /// Models that this undo history changed.
    touched: BTreeMap<AssetId, Touched>,
    /// Models whose part file is newer than the model.
    outdated: BTreeSet<AssetId>,
    /// Sizes that could not be built, with the reason.
    errors: BTreeMap<AssetId, (Option<Changes>, String)>,
    /// The history version for which all models are known to match.
    settled: Option<voxy_scene::HistoryChangeToken>,
    seen: Option<Seen>,
}

#[derive(Debug)]
struct Touched {
    /// Sizes before the first edit, for when undo goes past it.
    before: Changes,
    /// What the undo history asks for now.
    asked: Changes,
    /// What the model has.
    built: Changes,
    /// Another program changed the model after these sizes were asked for, so
    /// the model decides until the next edit or undo.
    ignored: Option<Changes>,
}

impl Touched {
    fn wanted(&self) -> &Changes {
        if self.ignored.as_ref() == Some(&self.asked) {
            &self.built
        } else {
            &self.asked
        }
    }

    fn ask(&mut self, sizes: Changes) {
        if self.asked != sizes {
            self.asked = sizes;
            self.ignored = None;
        }
    }
}

/// The record of the selected model, read once for each version of the model.
#[derive(Debug)]
struct Seen {
    asset: AssetId,
    model: Weak<ImportedAsset<import::EditorAsset>>,
    record: Result<Option<Record>, String>,
    /// Whether to read the record again.
    stale: bool,
}

/// What the inspector shows. The rows are filled only while it shows them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct View {
    pub(crate) rows: Vec<Row>,
    pub(crate) building: bool,
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) size: Size,
    pub(crate) changed: bool,
}

/// Rows on one page of the inspector.
pub(crate) const PAGE: usize = 8;

fn key(asset: &AssetId) -> String {
    format!("part:{}", asset.0)
}

impl App {
    fn selected_model(&self) -> Option<AssetId> {
        if self.standalone
            || self.model_package.is_some()
            || !matches!(self.import_recipe, InputRecipe::Manifest(_))
        {
            return None;
        }
        let node = *self.instances.get(self.selected)?;
        let model = self.scene.component::<ModelInstance>(node).ok()??;
        Some(model.asset.clone())
    }

    /// Reads the record of the selected model if it is not known yet.
    pub(super) fn see_part(&mut self) {
        let Some(asset) = self.selected_model() else {
            self.authoring.parts.seen = None;
            return;
        };
        let model = self
            .catalog
            .snapshot(&asset)
            .map_or_else(Weak::new, |model| Arc::downgrade(&model));
        if self.authoring.parts.seen.as_ref().is_some_and(|seen| {
            !seen.stale && seen.asset == asset && Weak::ptr_eq(&seen.model, &model)
        }) {
            return;
        }
        let record = self
            .authoring
            .authoring_project
            .part_record(&asset)
            .map_err(|error| error.to_string());
        let building = self
            .model_relink
            .as_ref()
            .is_some_and(|job| job.rebuilds && job.asset == asset);
        let parts = &mut self.authoring.parts;
        if let Ok(Some(record)) = &record
            && let Some(touched) = parts.touched.get_mut(&asset)
            && touched.built != record.changes
            && !building
        {
            touched.built.clone_from(&record.changes);
            touched.ignored = Some(touched.asked.clone());
            parts.errors.remove(&asset);
        }
        let names = |record: &Result<Option<Record>, String>| -> Vec<String> {
            let sizes = record.iter().flatten().flat_map(|record| &record.sizes);
            sizes.map(|size| size.name.clone()).collect()
        };
        // An open field knows only its place in the list.
        let moved = parts
            .seen
            .as_ref()
            .is_some_and(|seen| seen.asset != asset || names(&seen.record) != names(&record));
        if moved && matches!(self.inspector, InspectorMode::PartSizes(_)) {
            self.field = None;
        }
        parts.seen = Some(Seen {
            asset,
            model,
            record,
            stale: false,
        });
    }

    fn selected_part(&mut self) -> Result<(AssetId, Record), EditorError> {
        self.see_part();
        let seen = self.authoring.parts.seen.as_ref();
        match seen.map(|seen| (&seen.asset, &seen.record)) {
            Some((asset, Ok(Some(record)))) => Ok((asset.clone(), record.clone())),
            Some((_, Err(error))) => Err(error.clone().into()),
            _ => Err("select a model that was built from a part file".into()),
        }
    }

    /// The sizes that the undo history asks for.
    fn wanted_sizes(&self, asset: &AssetId) -> Option<Changes> {
        let touched = self.authoring.parts.touched.get(asset)?;
        Some(touched.wanted().clone())
    }

    /// Shows what [`Self::see_part`] found.
    pub(super) fn part_view(&self) -> Option<View> {
        let seen = self.authoring.parts.seen.as_ref()?;
        let record = match &seen.record {
            Ok(None) => return None,
            Ok(Some(record)) => record,
            Err(error) => {
                return Some(View {
                    error: Some(error.clone()),
                    ..View::default()
                });
            }
        };
        if !matches!(self.inspector, InspectorMode::PartSizes(_)) {
            return Some(View::default());
        }
        let wanted = self.wanted_sizes(&seen.asset);
        let changes = wanted.as_ref().unwrap_or(&record.changes);
        let rows = record.sizes.iter().map(|size| {
            let change = changes.get(&size.name).copied();
            Row {
                size: Size {
                    value: change.unwrap_or(size.value),
                    ..size.clone()
                },
                changed: change.is_some(),
            }
        });
        Some(View {
            rows: rows.collect(),
            building: self
                .model_relink
                .as_ref()
                .is_some_and(|job| job.rebuilds && job.asset == seen.asset),
            error: None,
        })
    }

    /// Shows the sizes and picks up changes that were made to the part file.
    pub(super) fn open_part_sizes(&mut self, page: usize) -> Result<(), EditorError> {
        let parts = &mut self.authoring.parts;
        if let Some(seen) = &mut parts.seen {
            seen.stale = true;
        }
        // Opening again is also the way to retry.
        parts.errors.clear();
        parts.settled = None;
        self.see_part();
        let seen = self.authoring.parts.seen.as_ref();
        if seen.is_some_and(|seen| !matches!(seen.record, Ok(None))) {
            // Also with a broken record, since the import settings are there.
            self.inspector = InspectorMode::PartSizes(page);
            self.field = None;
        }
        let (asset, record) = self.selected_part()?;
        let project = &self.authoring.authoring_project;
        if !record.is_built_from(&project.part_source(&record)?)
            || project.part_was_interrupted(&asset, &record)?
        {
            self.authoring.parts.outdated.insert(asset);
        }
        Ok(())
    }

    fn edit_part_size(&mut self, index: usize, text: &str) -> Result<(), EditorError> {
        let (asset, record) = self.selected_part()?;
        if self.field.is_none() {
            return Err("the sizes of this part have just changed, choose one again".into());
        }
        let size = record.sizes.get(index).ok_or("missing part size")?;
        // Some keyboards have a comma for decimals.
        let value: f64 = text
            .trim()
            .replace(',', ".")
            .parse()
            .map_err(|_| format!("`{}` must be a number", size.name))?;
        size.check(value)?;
        let mut changes = self
            .wanted_sizes(&asset)
            .unwrap_or_else(|| record.changes.clone());
        changes.insert(size.name.clone(), value);
        self.want_sizes(asset, record, changes)
    }

    fn want_sizes(
        &mut self,
        asset: AssetId,
        record: Record,
        changes: Changes,
    ) -> Result<(), EditorError> {
        let parts = &self.authoring.parts;
        let before = parts
            .touched
            .get(&asset)
            .map_or(&record.changes, |touched| &touched.before);
        let draft = PartSizesDraft {
            part_sizes: changes.clone(),
            sizes_before: before.clone(),
        };
        self.commit_part_draft(key(&asset), draft)?;
        let parts = &mut self.authoring.parts;
        parts.errors.remove(&asset);
        // The same sizes again leave the history as it is, but are a new try.
        parts.settled = None;
        let touched = parts.touched.entry(asset).or_insert_with(|| Touched {
            before: record.changes.clone(),
            asked: Changes::new(),
            built: record.changes,
            ignored: None,
        });
        touched.asked = changes;
        touched.ignored = None;
        self.field = None;
        Ok(())
    }

    /// Takes the size from the part file again.
    pub(super) fn reset_field(&mut self, index: usize) -> Result<(), Box<dyn std::error::Error>> {
        if !matches!(self.inspector, InspectorMode::PartSizes(_)) {
            return self.reset_prefab_field(index);
        }
        let (asset, record) = self.selected_part()?;
        let size = record.sizes.get(index).ok_or("missing part size")?;
        let mut changes = self
            .wanted_sizes(&asset)
            .unwrap_or_else(|| record.changes.clone());
        changes.remove(&size.name);
        Ok(self.want_sizes(asset, record, changes)?)
    }

    /// Fields that belong to the files of a model or sound, not to the scene.
    pub(super) fn edit_resource_field(
        &mut self,
        index: usize,
        text: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if matches!(self.inspector, InspectorMode::PartSizes(_)) {
            return Ok(self.edit_part_size(index, text)?);
        }
        self.edit_audio_settings(index, text)
    }

    /// Takes over what the undo history asks for. A history that was opened
    /// from a file can name models that were not touched before.
    fn follow_history(&mut self) {
        let mut drafts = self.part_drafts();
        let parts = &mut self.authoring.parts;
        for (asset, touched) in &mut parts.touched {
            let draft = drafts.remove(&key(asset));
            touched.ask(draft.map_or_else(|| touched.before.clone(), |draft| draft.part_sizes));
        }
        for (key, draft) in drafts {
            let Some(asset) = key.strip_prefix("part:") else {
                continue;
            };
            let asset = AssetId(asset.into());
            let project = &self.authoring.authoring_project;
            // Without a record there is nothing to build again.
            if let Ok(Some(record)) = project.part_record(&asset) {
                let touched = Touched {
                    before: draft.sizes_before,
                    asked: draft.part_sizes,
                    built: record.changes,
                    ignored: None,
                };
                self.authoring.parts.touched.insert(asset, touched);
            }
        }
    }

    /// The next model that does not match its wanted sizes.
    fn next_part(&self) -> Option<(AssetId, Option<Changes>)> {
        let parts = &self.authoring.parts;
        let failed = |asset: &AssetId, changes: Option<&Changes>| {
            let error = parts.errors.get(asset);
            error.is_some_and(|(sizes, _)| sizes.as_ref() == changes)
        };
        for (asset, touched) in &parts.touched {
            let wanted = touched.wanted();
            if (*wanted != touched.built || parts.outdated.contains(asset))
                && !failed(asset, Some(wanted))
            {
                return Some((asset.clone(), Some(wanted.clone())));
            }
        }
        let mut rest = parts.outdated.iter();
        rest.find(|asset| !parts.touched.contains_key(*asset) && !failed(asset, None))
            .map(|asset| (asset.clone(), None))
    }

    /// Whether a part is being built or still waits for it.
    pub(crate) fn parts_are_building(&mut self) -> bool {
        self.poll_part_sizes();
        self.follow_history();
        self.model_relink.as_ref().is_some_and(|job| job.rebuilds) || self.next_part().is_some()
    }

    /// Whether Play has to wait, or its end.
    pub(super) fn models_are_changing(&mut self) -> bool {
        self.model_relink.is_some()
            || self.model_relink_draft.is_some()
            // Pressing again while the sound is prepared cancels the start.
            || (self.play.playing.is_none()
                && !self.audio.is_pending()
                && self.parts_are_building())
    }

    pub(super) fn why_play_waits(&self) -> &'static str {
        let other = self.model_relink.as_ref().is_some_and(|job| !job.rebuilds);
        if other || self.model_relink_draft.is_some() {
            "finish model relink before changing Play mode"
        } else {
            STILL_BUILDING
        }
    }

    /// Starts building the next model that does not match its wanted sizes.
    pub(super) fn poll_part_sizes(&mut self) {
        let version = self
            .authoring
            .history
            .as_ref()
            .map(SceneHistory::change_token);
        if self.authoring.parts.settled == version || !self.model_worker_is_free() {
            return;
        }
        self.follow_history();
        let Some((asset, changes)) = self.next_part() else {
            self.authoring.parts.settled = version;
            if self.edit_error.as_deref() == Some(STILL_BUILDING) {
                self.dismiss_edit_error();
            }
            return;
        };
        // A new request while the worker runs must not get lost.
        self.authoring.parts.outdated.remove(&asset);
        if let Err(error) = self.schedule_model(asset.clone(), ModelInput::Part(changes.clone())) {
            let failed = (changes, error.to_string());
            self.authoring.parts.errors.insert(asset, failed);
        }
    }

    pub(super) fn finish_part(
        &mut self,
        asset: &AssetId,
        changes: Option<Changes>,
        result: Result<(), String>,
    ) {
        let parts = &mut self.authoring.parts;
        parts.settled = None;
        self.panel_cache = None;
        if let Err(error) = result {
            if parts.outdated.contains(asset) {
                return; // The part file has changed since, so it is tried again.
            }
            parts.errors.insert(asset.clone(), (changes, error));
            return;
        }
        parts.errors.remove(asset);
        if let Some(seen) = &mut parts.seen {
            seen.stale = true;
        }
        if let (Some(touched), Some(changes)) = (parts.touched.get_mut(asset), changes) {
            touched.built = changes;
        }
        // The file watcher would notice too, but later.
        if self.catalog.status(asset).is_some()
            && let Err(error) = self.catalog.invalidate(std::slice::from_ref(asset))
        {
            eprintln!("PART RELOAD: {error}");
        }
        self.reload.insert(asset.clone());
    }

    pub(super) fn part_notice(&self) -> Option<panels::ResourceNotice> {
        if self.authoring.parts.errors.is_empty() {
            return None;
        }
        let asset = self.selected_model()?;
        let (changes, error) = self.authoring.parts.errors.get(&asset)?;
        if self.wanted_sizes(&asset) != *changes {
            return None;
        }
        Some(panels::ResourceNotice {
            lines: [
                "This part cannot be built".into(),
                error.chars().take(160).collect(),
                "The last good model stays. Correct the size or the part file.".into(),
            ],
            retry: false,
            relink: false,
            editing: false,
            recovery: false,
            discard_recovery: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_prefab_tests::Temp;
    use std::fs;
    use std::path::Path;

    // A plate with a hole. A hole that is too wide leaves no plate.
    const PLATE: &str = "\
let width = size(\"width\", 40, 20, 120)
let hole = size(\"hole\", 10, 2, 90)
let feet = count(\"feet\", 0, 0, 4)
part(\"plate\", \"#4a90d9\", block(width, 40, 5) | cut([cylinder(hole / 2, 20) | move(0, 0, 0 - 5)]))
if feet > 0 { part(\"feet\", \"#222222\", block(5, 5, feet)) }
";
    /// The place of the plate's right side in metres.
    fn half_width(app: &App, asset: &AssetId) -> f32 {
        let model = app.catalog.snapshot(asset).unwrap();
        let points = model.value().mesh.vertices().iter();
        points.map(|v| v.position[0]).fold(0., f32::max)
    }

    fn until(app: &mut App, what: &str, ready: impl Fn(&App) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !ready(app) {
            app.tick().unwrap();
            assert!(Instant::now() < deadline, "stuck: {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Waits until the worker has nothing left and the scene shows the result.
    fn settle(app: &mut App) {
        for _ in 0..3 {
            app.tick().unwrap();
        }
        until(app, "part", |app| {
            app.model_relink.is_none()
                && app.retired_model_relink.is_none()
                && app.reload.is_empty()
                && app.authoring.parts.outdated.is_empty()
        });
        until(app, "reload", |app| {
            app.imports
                .as_ref()
                .is_none_or(|imports| !imports.is_busy())
        });
        app.tick().unwrap();
    }

    fn enter(app: &mut App, index: usize, text: &str) -> Result<(), Box<dyn std::error::Error>> {
        app.panel_action(panels::Action::Field(index)).unwrap();
        app.field_key(KeyCode::Digit1, Some(text)).unwrap();
        app.field_key(KeyCode::Enter, None)
    }

    fn rows(app: &mut App) -> Vec<(String, f64, bool)> {
        app.see_part();
        let view = app.part_view().unwrap();
        assert_eq!(view.error, None);
        view.rows
            .into_iter()
            .map(|row| (row.size.name, row.size.value, row.changed))
            .collect()
    }

    fn with_plate(temp: &Temp) -> (App, AssetId, std::path::PathBuf) {
        let root = temp.0.join("project");
        let project = crate::project::create(&root, "Part").unwrap();
        let file = temp.0.join("Моя plate.r");
        fs::write(&file, PLATE).unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.add_model(ModelInput::File(file)).unwrap();
        settle(&mut app);
        assert_eq!(app.model_import_error, None);
        let asset = app.selected_model().unwrap();
        (app, asset, root)
    }

    fn close(app: &mut App) {
        app.stop_workers().unwrap();
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_size_changes_the_model_and_undo_brings_it_back() {
        let temp = Temp::new();
        let (mut app, asset, root) = with_plate(&temp);
        assert_eq!(app.inspector, InspectorMode::PartSizes(0));
        let first = fs::read(root.join("Моя-plate.glb")).unwrap();
        assert!(near(half_width(&app, &asset), 0.02));
        assert_eq!(rows(&mut app)[0], ("width".into(), 40., false));

        enter(&mut app, 0, "100,5").unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &asset), 0.05025));
        assert_eq!(rows(&mut app)[0], ("width".into(), 100.5, true));
        enter(&mut app, 1, "60").unwrap();
        settle(&mut app);

        // Two steps at once end before the first edit.
        app.edit_key(KeyCode::KeyZ).unwrap();
        app.edit_key(KeyCode::KeyZ).unwrap();
        settle(&mut app);
        assert_eq!(fs::read(root.join("Моя-plate.glb")).unwrap(), first);
        assert!(near(half_width(&app, &asset), 0.02));
        app.edit_key(KeyCode::KeyY).unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &asset), 0.05025));

        app.panel_action(panels::Action::ResetField(0)).unwrap();
        settle(&mut app);
        assert_eq!(rows(&mut app)[0], ("width".into(), 40., false));
        assert_eq!(fs::read(root.join("Моя-plate.glb")).unwrap(), first);
        close(&mut app);
    }

    #[test]
    fn a_size_that_does_not_work_keeps_the_last_good_model() {
        let temp = Temp::new();
        let (mut app, asset, root) = with_plate(&temp);
        let before = fs::read(root.join("Моя-plate.glb")).unwrap();
        for (index, text, message) in [
            (0, "500", "`width` must be from 20 to 120, not 500"),
            (0, "1-2", "`width` must be a number"),
            (0, "1e999", "`width` must be from 20 to 120, not inf"),
            (2, "1.5", "`feet` must be a whole number, not 1.5"),
        ] {
            let error = enter(&mut app, index, text).unwrap_err();
            assert_eq!(error.to_string(), message);
            app.field_key(KeyCode::Escape, None).unwrap();
        }
        assert!(app.part_notice().is_none());

        enter(&mut app, 1, "90").unwrap();
        settle(&mut app);
        let notice = app.part_notice().unwrap();
        assert!(notice.lines[1].contains("no material"), "{notice:?}");
        assert_eq!(rows(&mut app)[1], ("hole".into(), 90., true));
        assert_eq!(fs::read(root.join("Моя-plate.glb")).unwrap(), before);
        // It is not tried over and over.
        for _ in 0..5 {
            app.tick().unwrap();
            assert!(app.model_relink.is_none());
        }
        // A wider plate gives the same hole enough room.
        enter(&mut app, 0, "120").unwrap();
        settle(&mut app);
        assert!(app.part_notice().is_none());
        assert!(near(half_width(&app, &asset), 0.06));
        close(&mut app);
    }

    #[test]
    fn sizes_survive_saving_reloading_and_opening_again() {
        let temp = Temp::new();
        let (mut app, asset, root) = with_plate(&temp);
        enter(&mut app, 0, "80").unwrap();
        settle(&mut app);
        app.edit_key(KeyCode::F5).unwrap();
        app.edit_key(KeyCode::F9).unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &asset), 0.04));
        close(&mut app);

        let mut app = App::from_project(&root.join("project.voxy")).unwrap();
        settle(&mut app);
        let is_model = |node: &NodeId| {
            let model = app.scene.component::<ModelInstance>(*node);
            model.unwrap().is_some()
        };
        app.selected = app.instances.iter().position(is_model).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        assert_eq!(rows(&mut app)[0], ("width".into(), 80., true));
        assert!(near(half_width(&app, &asset), 0.04));

        // Another number of parts is fine for a model that is used whole.
        enter(&mut app, 2, "3").unwrap();
        settle(&mut app);
        assert!(app.part_notice().is_none());
        assert_eq!(app.catalog.snapshot(&asset).unwrap().value().nodes.len(), 2);

        // A change of the part file is picked up by opening the sizes again.
        let source = root.join("Моя-plate.r");
        fs::write(&source, PLATE.replace("40, 5)", "40, 6)")).unwrap();
        let old = fs::read(root.join("Моя-plate.glb")).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        settle(&mut app);
        assert_ne!(fs::read(root.join("Моя-plate.glb")).unwrap(), old);
        assert_eq!(rows(&mut app)[0], ("width".into(), 80., true));
        close(&mut app);
    }

    #[test]
    fn foreign_changes_and_other_parts_are_left_alone() {
        let temp = Temp::new();
        let (mut app, first, root) = with_plate(&temp);
        // The same file again is a part of its own.
        app.add_model(ModelInput::File(temp.0.join("Моя plate.r")))
            .unwrap();
        settle(&mut app);
        let second = app.selected_model().unwrap();
        assert_ne!(first, second);
        enter(&mut app, 0, "60").unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &first), 0.02));
        assert!(near(half_width(&app, &second), 0.03));

        let model = root.join("Моя-plate-2.glb");
        let other = "part(\"a\", \"#ffffff\", block(9, 9, 9))";
        let other = voxy_part::glb(&voxy_part::build(other, &[]).unwrap().parts);
        fs::write(&model, &other).unwrap();
        enter(&mut app, 0, "70").unwrap();
        settle(&mut app);
        let notice = app.part_notice().unwrap();
        assert!(notice.lines[1].contains("another program"), "{notice:?}");
        assert_eq!(fs::read(&model).unwrap(), other);
        close(&mut app);
    }

    #[test]
    fn a_new_try_and_a_reload_during_a_build_are_not_lost() {
        let temp = Temp::new();
        let (mut app, asset, root) = with_plate(&temp);
        enter(&mut app, 1, "90").unwrap();
        settle(&mut app);
        assert!(app.part_notice().is_some());
        // The same value again builds again and says again what is wrong.
        enter(&mut app, 1, "90").unwrap();
        app.tick().unwrap();
        assert!(app.model_relink.is_some());
        settle(&mut app);
        assert!(app.part_notice().is_some());
        enter(&mut app, 1, "10").unwrap();
        settle(&mut app);

        let source = root.join("Моя-plate.r");
        fs::write(&source, PLATE.replace("(width,", "(width * 2,")).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        app.tick().unwrap();
        assert!(app.model_relink.is_some());
        fs::write(&source, PLATE.replace("(width,", "(width * 3,")).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &asset), 0.06));
        close(&mut app);
    }

    #[test]
    fn closing_and_play_wait_for_a_size() {
        let temp = Temp::new();
        let (mut app, asset, _) = with_plate(&temp);
        app.save_authoring().unwrap();
        app.preserve_changes_on_close().unwrap();
        enter(&mut app, 0, "80").unwrap();
        // Nothing has started yet, but the size must not be forgotten.
        let error = app.toggle_play().unwrap_err();
        assert_eq!(error.to_string(), STILL_BUILDING);
        assert!(app.prepare_close().is_err());
        let notice = app.selected_model_notice().unwrap();
        assert_eq!(notice.lines[0], "Please wait");
        // After a failure there is no second chance to save the scene.
        app.preserve_changes_on_close().unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &asset), 0.04));
        assert!(app.edit_error.is_none());
        app.prepare_close().unwrap();
        // A size that does not work is no reason to stay open.
        enter(&mut app, 1, "90").unwrap();
        settle(&mut app);
        app.prepare_close().unwrap();
        close(&mut app);
    }

    #[test]
    fn a_model_restored_by_another_program_is_shown_and_can_be_edited() {
        let temp = Temp::new();
        let (mut app, asset, root) = with_plate(&temp);
        let files = ["Моя-plate.glb", "Моя-plate.glb.part.json"].map(|name| root.join(name));
        let old = files.each_ref().map(|file| fs::read(file).unwrap());
        enter(&mut app, 0, "80").unwrap();
        settle(&mut app);
        for (file, bytes) in files.iter().zip(&old) {
            fs::write(file, bytes).unwrap();
        }
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        settle(&mut app);
        assert_eq!(fs::read(&files[0]).unwrap(), old[0]);
        assert_eq!(rows(&mut app)[0], ("width".into(), 40., false));
        // The next edit starts from what the file has.
        enter(&mut app, 2, "2").unwrap();
        settle(&mut app);
        assert_eq!(rows(&mut app)[0], ("width".into(), 40., false));
        assert!(near(half_width(&app, &asset), 0.02));
        enter(&mut app, 0, "80").unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &asset), 0.04));

        // Also when the part file is new, the restored sizes stay.
        for (file, bytes) in files.iter().zip(&old) {
            fs::write(file, bytes).unwrap();
        }
        let text = PLATE.replace("40, 5)", "40, 6)");
        fs::write(root.join("Моя-plate.r"), text).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        settle(&mut app);
        settle(&mut app);
        assert_ne!(fs::read(&files[0]).unwrap(), old[0]);
        assert_eq!(rows(&mut app)[0], ("width".into(), 40., false));
        assert!(near(half_width(&app, &asset), 0.02));
        close(&mut app);
    }

    #[test]
    fn an_opened_history_still_reaches_the_sizes() {
        let temp = Temp::new();
        let (mut app, asset, _) = with_plate(&temp);
        enter(&mut app, 0, "80").unwrap();
        settle(&mut app);
        enter(&mut app, 0, "100").unwrap();
        settle(&mut app);
        // A snapshot brings the history back, but not what was built.
        app.authoring.parts = State::default();
        for (key, half) in [
            (KeyCode::KeyZ, 0.04),
            (KeyCode::KeyZ, 0.02),
            (KeyCode::KeyY, 0.04),
        ] {
            app.edit_key(key).unwrap();
            settle(&mut app);
            assert!(near(half_width(&app, &asset), half));
        }
        close(&mut app);
    }

    #[test]
    fn sizes_that_come_and_go_keep_their_place_and_value() {
        let temp = Temp::new();
        let (mut app, asset, root) = with_plate(&temp);
        let source = root.join("Моя-plate.r");
        let text = PLATE.replace(
            "let feet = count(\"feet\", 0, 0, 4)\n",
            "let feet = count(\"feet\", 0, 0, 4)\nif feet > 0 { size(\"foot\", 5, 1, 9) }\nlet high = size(\"high\", 5, 1, 9)\n",
        );
        fs::write(&source, text).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        settle(&mut app);
        assert_eq!(rows(&mut app)[3].0, "high");
        enter(&mut app, 2, "2").unwrap();
        // The field was opened for `high`, but `foot` takes its place.
        app.panel_action(panels::Action::Field(3)).unwrap();
        settle(&mut app);
        assert_eq!(rows(&mut app)[3].0, "foot");
        assert_eq!(app.field, None);
        enter(&mut app, 3, "8").unwrap();
        settle(&mut app);
        enter(&mut app, 2, "0").unwrap();
        settle(&mut app);
        assert!(app.part_notice().is_none());
        assert_eq!(rows(&mut app)[3].0, "high");
        enter(&mut app, 2, "1").unwrap();
        settle(&mut app);
        assert_eq!(rows(&mut app)[3], ("foot".into(), 8., true));
        assert!(near(half_width(&app, &asset), 0.02));
        close(&mut app);
    }

    #[test]
    fn an_interrupted_write_and_a_broken_record_can_be_repaired() {
        let temp = Temp::new();
        let (mut app, asset, root) = with_plate(&temp);
        let model = root.join("Моя-plate.glb");
        let record = root.join("Моя-plate.glb.part.json");
        let old = fs::read(&model).unwrap();
        enter(&mut app, 0, "80").unwrap();
        settle(&mut app);
        app.save_authoring().unwrap();
        close(&mut app);
        // The record was written, the model was not.
        fs::write(&model, &old).unwrap();
        let mut app = App::from_project(&root.join("project.voxy")).unwrap();
        settle(&mut app);
        let is_model = |node: &NodeId| {
            let model = app.scene.component::<ModelInstance>(*node);
            model.unwrap().is_some()
        };
        app.selected = app.instances.iter().position(is_model).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &asset), 0.04));

        let good = fs::read(&record).unwrap();
        fs::write(&record, "<<<<<<<").unwrap();
        app.inspector = InspectorMode::Transform;
        assert!(app.panel_action(panels::Action::PartSizes(0)).is_err());
        // The import settings stay in reach.
        assert_eq!(app.inspector, InspectorMode::PartSizes(0));
        assert!(app.part_view().unwrap().error.is_some());
        fs::write(&record, good).unwrap();
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        assert_eq!(rows(&mut app)[0], ("width".into(), 80., true));
        close(&mut app);
    }

    #[test]
    fn closing_stops_a_long_build() {
        let temp = Temp::new();
        let root = temp.0.join("project");
        let project = crate::project::create(&root, "Part").unwrap();
        let file = temp.0.join("long.r");
        // Balls on nearly the same place meet almost everywhere.
        let text = "let mut s = sphere(30)\nlet mut i = 0\nwhile i < 20 { i = i + 1\ns = join([s, sphere(30) | move(i * 0.1, i * 0.07, i * 0.03)]) }\npart(\"a\", \"#ffffff\", s)";
        fs::write(&file, text).unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.add_model(ModelInput::File(file)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let start = Instant::now();
        close(&mut app);
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(!root.join("long.glb").exists());
    }

    #[test]
    fn a_project_from_the_command_line_can_be_edited() {
        let temp = Temp::new();
        let root = temp.0.join("made");
        let built = Record::build("model.r", PLATE, Changes::new(), &Default::default()).unwrap();
        voxy_part::project(&built, PLATE, &root).unwrap();
        let mut app = App::from_project(&root.join("project.voxy")).unwrap();
        settle(&mut app);
        app.selected = 0;
        assert!(app.panel_action(panels::Action::PartSizes(0)).is_err());
        app.selected = 2;
        app.panel_action(panels::Action::PartSizes(0)).unwrap();
        enter(&mut app, 0, "120").unwrap();
        settle(&mut app);
        assert!(near(half_width(&app, &AssetId("model".into())), 0.06));
        app.save_authoring().unwrap();
        close(&mut app);

        // The game gets the model alone.
        let package = temp.0.join("made.vpak");
        export_project_package(&root.join("project.voxy"), &package).unwrap();
        let bytes = fs::read(package).unwrap();
        let has = |text: &str| {
            bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes())
        };
        assert!(has("model.glb"));
        assert!(!has(".part.json") && !has("model.r") && !has("let width"));
    }

    #[test]
    fn a_broken_part_file_leaves_nothing_behind() {
        let temp = Temp::new();
        let root = temp.0.join("project");
        let project = crate::project::create(&root, "Part").unwrap();
        let count = |root: &Path| fs::read_dir(root).unwrap().count();
        let before = count(&root);
        let file = temp.0.join("broken.r");
        fs::write(&file, "part(\"a\", \"#ffffff\", block(1, 0, 1))").unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.add_model(ModelInput::File(file)).unwrap();
        settle(&mut app);
        let error = app.model_import_error.clone().unwrap();
        assert!(error.starts_with("line 1, column"), "{error}");
        assert_eq!(count(&root), before);
        close(&mut app);
    }
}
