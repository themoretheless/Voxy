//! Small native editor panels rendered through the existing scene renderer.
mod chrome;
mod commands;
mod design;
mod icons;
pub(crate) use commands::project_header_height;
mod profiler;
mod project_tools;
pub(crate) use project_tools::{Tool, ToolState};
mod semantics;
mod typography;

pub(crate) mod hierarchy;
mod inspector_components;
pub(crate) mod inspector_modes;
mod part_sizes;

use crate::InspectorMode;
use glam::Vec2;
use voxy_render::{SceneMesh, Sprite, SpriteBatch};
use voxy_scene::SceneDocument;

pub(crate) fn side_widths(size: Vec2) -> (f32, f32) {
    // Preserve compact layouts and spend part of the extra space on names,
    // component fields and commands when the workspace is wider than 1024 pt.
    let extra = (size.x - 1024.).clamp(0., 256.);
    (
        (150. + (extra * 0.28).round()).min(size.x * 0.25),
        (180. + (extra * 0.36).round()).min(size.x * 0.30),
    )
}

impl crate::App {
    pub(crate) fn editor_toolbar_height(&self, logical_size: Vec2) -> f32 {
        if self.play.playing.is_none()
            && self.build_label().is_some()
            && self.editor_file_status().is_none()
        {
            project_header_height(logical_size)
        } else {
            0.
        }
    }
}

/// Visible physical pixels after subtracting the rails and project commands.
pub(crate) fn safe_view_rect(
    viewport: [u32; 2],
    region: [u32; 4],
    scale: f32,
    top: f32,
) -> Option<[f32; 4]> {
    if !scale.is_finite()
        || scale <= 0.
        || viewport.contains(&0)
        || region[2..].contains(&0)
        || region[0].checked_add(region[2])? > viewport[0]
        || region[1].checked_add(region[3])? > viewport[1]
    {
        return None;
    }
    let logical = Vec2::new(viewport[0] as f32, viewport[1] as f32) / scale;
    let (left, right) = side_widths(logical);
    let x0 = (left * scale - region[0] as f32).max(0.);
    let x1 = ((logical.x - right) * scale - region[0] as f32).min(region[2] as f32);
    let y0 = (top * scale - region[1] as f32).max(0.);
    let height = region[3] as f32 - y0;
    (top.is_finite() && top >= 0. && x1 > x0 && height > 0.).then_some([x0, y0, x1 - x0, height])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    Select(usize),
    GameUi(crate::ui_design::Command),
    SearchHierarchy,
    FollowCamera([u8; 32]),
    FollowTarget([u8; 32]),
    FollowTargetChoice([u8; 32]),
    Joint([u8; 32]),
    JointTarget([u8; 32]),
    JointKind([u8; 32]),
    NpcDestination([u8; 32]),
    Field(usize),
    ResetField(usize),
    PreviewSeek,
    MorphDefaults([u8; 32]),
    MorphResume([u8; 32]),
    PreviewPhase(f64),
    MarkerAdd([u8; 32]),
    MarkerPreview(usize, [u8; 32]),
    MarkerDelete(usize, [u8; 32]),
    ComponentPage(bool),
    CollectionChoice,
    CollectionPage(bool),
    CollectionAdd([u8; 32]),
    CollectionDelete([u8; 32], [u8; 32]),
    CollectionMove([u8; 32], [u8; 32], bool),
    CollectionReset([u8; 32], [u8; 32]),
    CollectionResetOrder([u8; 32]),
    CollectionRestoreDeleted([u8; 32]),
    CollectionRestoreItem([u8; 32], [u8; 32]),
    CollectionDeletedPage,
    Duplicate,
    FirstObject,
    Tool(Tool),
    AddCube,
    AddDecal,
    TriggerDecal,
    #[cfg(feature = "project-browser")]
    ImportModel,
    Delete,
    RecoverAutosave,
    DiscardAutosave,
    Resource,
    RetryModel,
    RelinkModel,
    RelinkCancel,
    Parent,
    Active,
    Play,
    Save,
    BuildGame,
    RunBuiltGame,
    Load,
    CancelLoad,
    RevertPrefab,
    ApplyPrefab,
    PlacePrefab,
    CreatePrefab,
    PrefabChoice,
    Character,
    Collider,
    Trigger,
    DynamicBody,
    KinematicBody,
    Physics,
    Behavior,
    Motion,
    Animation,
    Retarget,
    RetargetApply,
    RetargetCancel,
    RetargetRemove,
    RetargetPair(bool),
    RetargetDeletePair(usize),
    RetargetBones(usize),
    RetargetBone(usize),
    RetargetBonePage(bool),
    RetargetBoneClose,
    AudioSource,
    AudioListener,
    AudioBus,
    AudioReverb,
    AudioCone,
    AudioSettingsLoad,
    AudioSettingsSave,
    PartSizes(usize),
    RegistryToggle([u8; 32]),
    RegistryFields([u8; 32]),
    RegistryPage(bool),
    Profiler,
    PausePlay,
    StepPlay,
    ColorPreset(u8),
    LightingColorSlider(u8),
    LightingColorDrag(u8, f32),
    LocomotionToggle,
    ClipPick(usize),
}

impl Action {
    pub(crate) fn enabled_during_play(self) -> bool {
        matches!(
            self,
            Self::Play
                | Self::Profiler
                | Self::PausePlay
                | Self::StepPlay
                | Self::CancelLoad
                | Self::Select(_)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResourceNotice {
    pub lines: [String; 3],
    pub retry: bool,
    pub relink: bool,
    pub editing: bool,
    pub recovery: bool,
    pub discard_recovery: bool,
}

pub(crate) struct Panels {
    pub(crate) registry: std::sync::Arc<voxy_scene::ComponentRegistry>,
    pub collection_resets: std::collections::BTreeSet<([u8; 32], [u8; 32])>,
    pub collection_order_resets: std::collections::BTreeSet<[u8; 32]>,
    pub collection_deleted_resets: std::collections::BTreeSet<[u8; 32]>,
    pub collection_deleted_items: crate::component_collections::DeletedItems,
    pub deleted_page: usize,
    pub preview_phase: Option<f64>,
    pub tools: ToolState,
    import_settings: bool,
    designing_ui: bool,
    pub(crate) ui_caret: Option<crate::ui_design::Caret>,
    pub(crate) ui_canvas: Option<crate::ui_design::Canvas>,
    pub build_label: Option<&'static str>,
    pub package_run_label: Option<&'static str>,
    pub load_status: Option<crate::app::restore_barrier::load::LoadStatus>,
    pub resource_notice: Option<ResourceNotice>,
    pub profiler: Option<crate::ProfilerSnapshot>,
    pub play_position: Option<[f32; 3]>,
    pub(crate) part: Option<crate::app::part_sizes::View>,
    pub model_import_config: Option<(
        crate::import::ModelImportConfig,
        crate::audio_settings::ModelFields,
    )>,
    pub retarget_draft: bool,
    pub follow_pick: Option<[u8; 32]>,
    pub pick_title: &'static str,
    pub hierarchy_search: Option<String>,
    pub bone_picker: Option<(Vec<String>, usize)>,
    pub overridden_fields: std::collections::BTreeSet<usize>,
    pub extra_selected: std::collections::BTreeSet<usize>,
    pub(crate) lighting_drag: Option<crate::lighting_fields::LightingColorDrag>,
    glyphs: typography::Glyphs,
    pub(crate) labels: std::cell::RefCell<semantics::Labels>,
    pub rgba: Vec<u8>,
    pub regions: Vec<([f32; 4], Action)>,
    pub focus: crate::panel_focus::PanelFocus,
    pointer: voxy_ui::PointerRouter,
    presented: bool,
}

impl std::fmt::Debug for Panels {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Panels")
            .field("focus", &self.focus)
            .finish_non_exhaustive()
    }
}

impl Panels {
    pub(crate) const PLAY_CONTROL_BUTTON_Y: f32 = 350.;
    pub(crate) const PLAY_CONTROL_BUTTON_HEIGHT: f32 = 26.;
    pub(crate) const PLAY_CONTROL_STATUS_BASELINE_Y: f32 = 396.;
    pub(crate) const PLAY_CONTROL_SELECTED_NAME_Y: f32 = 417.;
    pub(crate) const PLAY_CONTROL_SELECTED_AXIS_Y: f32 = 438.;
    pub(crate) const PLAY_CONTROL_SELECTED_AXIS_STEP: f32 = 20.;

    /// Conservative vertical text boxes for Play controls (baseline-relative)
    /// so layout tests can assert the navigation profiler section never overlaps.
    #[cfg(test)]
    pub(crate) fn play_control_rects(
        size: Vec2,
        rx: f32,
        right: f32,
        has_selection: bool,
    ) -> Vec<[f32; 4]> {
        if right < 134. || size.y < 384. {
            return Vec::new();
        }
        let width = (right - 10.) * 0.5;
        let mut rects = vec![
            [
                rx + 5.,
                Self::PLAY_CONTROL_BUTTON_Y,
                width,
                Self::PLAY_CONTROL_BUTTON_HEIGHT,
            ],
            [
                rx + 5. + width,
                Self::PLAY_CONTROL_BUTTON_Y,
                width,
                Self::PLAY_CONTROL_BUTTON_HEIGHT,
            ],
        ];
        let text_asc = crate::profiler_panel::PANEL_TEXT_ASCENT;
        let text_height = crate::profiler_panel::PANEL_TEXT_HEIGHT;
        if size.y >= 405. {
            rects.push([
                rx + 9.,
                Self::PLAY_CONTROL_STATUS_BASELINE_Y - text_asc,
                right - 16.,
                text_height,
            ]);
        }
        if size.y >= 492. && has_selection {
            rects.push([
                rx + 9.,
                Self::PLAY_CONTROL_SELECTED_NAME_Y - text_asc,
                right - 16.,
                text_height,
            ]);
            for index in 0..3 {
                rects.push([
                    rx + 9.,
                    Self::PLAY_CONTROL_SELECTED_AXIS_Y
                        + Self::PLAY_CONTROL_SELECTED_AXIS_STEP * index as f32
                        - text_asc,
                    right - 16.,
                    text_height,
                ]);
            }
        }
        rects
    }

    fn play_controls(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        rx: f32,
        right: f32,
        inspected: Option<&str>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if right < 134. || size.y < 384. {
            return Ok(());
        }
        let Some(snap) = self.profiler.as_ref() else {
            return Ok(());
        };
        let paused = snap.play_paused;
        let tick = snap.simulation_ticks;
        let width = (right - 10.) * 0.5;
        let label = if paused { "Resume" } else { "Pause" };
        for (x, action, text, enabled) in [
            (rx + 5., Action::PausePlay, label, true),
            (rx + 5. + width, Action::StepPlay, "Step", paused),
        ] {
            let rect = [
                x,
                Self::PLAY_CONTROL_BUTTON_Y,
                width,
                Self::PLAY_CONTROL_BUTTON_HEIGHT,
            ];
            self.toolbar_button(batch, size, rect, text, action, enabled)?;
            if enabled {
                self.regions.push((rect, action));
            }
        }
        if size.y >= 405. {
            let status = if paused { "Paused" } else { "Playing" };
            self.text(
                batch,
                &format!("{status}   Tick {tick}"),
                Vec2::new(rx + 9., Self::PLAY_CONTROL_STATUS_BASELINE_Y),
                right - 16.,
                size,
            )?;
        }
        if size.y >= 492.
            && let (Some(position), Some(name)) = (self.play_position, inspected)
        {
            self.label(
                batch,
                name,
                Vec2::new(rx + 9., Self::PLAY_CONTROL_SELECTED_NAME_Y),
                right - 16.,
                size,
                chrome::MINT,
            )?;
            for (index, (axis, value)) in ["X", "Y", "Z"].into_iter().zip(position).enumerate() {
                self.text(
                    batch,
                    &format!("Local {axis}   {value:.5}"),
                    Vec2::new(
                        rx + 9.,
                        Self::PLAY_CONTROL_SELECTED_AXIS_Y
                            + Self::PLAY_CONTROL_SELECTED_AXIS_STEP * index as f32,
                    ),
                    right - 16.,
                    size,
                )?;
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_registry(std::sync::Arc::new(crate::model_registry()?))
    }

    pub fn with_registry(
        registry: std::sync::Arc<voxy_scene::ComponentRegistry>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (glyphs, rgba) = typography::atlas()?;
        Ok(Self {
            preview_phase: None,
            tools: ToolState::default(),
            import_settings: false,
            designing_ui: false,
            ui_canvas: None,
            ui_caret: None,
            build_label: None,
            package_run_label: None,
            load_status: None,
            resource_notice: None,
            profiler: None,
            play_position: None,
            part: None,
            model_import_config: None,
            presented: false,
            retarget_draft: false,
            bone_picker: None,
            follow_pick: None,
            pick_title: crate::camera_authoring::PickPurpose::FollowCamera.title(),
            hierarchy_search: None,
            collection_resets: Default::default(),
            collection_order_resets: Default::default(),
            collection_deleted_resets: Default::default(),
            collection_deleted_items: Default::default(),
            deleted_page: 0,
            registry,
            overridden_fields: std::collections::BTreeSet::new(),
            extra_selected: std::collections::BTreeSet::new(),
            lighting_drag: None,
            glyphs,
            labels: Default::default(),
            rgba,
            regions: Vec::new(),
            focus: crate::panel_focus::PanelFocus::new(),
            pointer: voxy_ui::PointerRouter::new(256),
        })
    }

    pub fn frame_outcome(&mut self, outcome: voxy_render::RenderOutcome) {
        self.presented = outcome == voxy_render::RenderOutcome::Presented;
        if !self.presented {
            self.focus.cancel();
            self.pointer.move_to(None);
        }
    }

    pub fn input_ready(&self) -> bool {
        self.presented
    }

    pub fn invalidate_presentation(&mut self) {
        self.presented = false;
        self.focus.cancel();
        self.pointer.move_to(None);
    }

    pub fn hover(&mut self, point: Option<Vec2>) -> Option<voxy_ui::WidgetId> {
        if self.presented {
            self.pointer.move_to(point.map(|p| p.to_array()));
        }
        self.pointer.hovered()
    }

    pub fn hovered(&self) -> Option<voxy_ui::WidgetId> {
        self.pointer.hovered()
    }

    pub(crate) fn lighting_color_drag_target(
        &self,
        action: Option<Action>,
        point: Vec2,
    ) -> Result<Option<Action>, Box<dyn std::error::Error>> {
        let Some(Action::LightingColorSlider(channel)) = action else {
            return Ok(None);
        };
        let rect = self
            .regions
            .iter()
            .find(|(_, target)| *target == Action::LightingColorSlider(channel))
            .ok_or("missing lighting color slider region")?
            .0;
        if !point.is_finite() || rect[2] <= 0.0 {
            return Err("invalid lighting color slider pointer".into());
        }
        Ok(Some(Action::LightingColorDrag(
            channel,
            ((point.x - rect[0]) / rect[2]).clamp(0.0, 1.0),
        )))
    }

    pub fn hit(&mut self, point: Vec2) -> Option<Action> {
        if !self.presented {
            return None;
        }
        self.pointer.move_to(Some(point.to_array()));
        self.pointer
            .hovered()
            .and_then(|id| self.focus.action_for(id))
    }

    // Texture white texel is the final unused pixel of the alpha atlas.
    pub(crate) fn solid(
        batch: &mut SpriteBatch,
        r: [f32; 4],
        size: Vec2,
        color: [f32; 4],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut sprite =
            Sprite::from_logical_rect(Vec2::new(r[0], r[1]), Vec2::new(r[2], r[3]), size, color)?;
        sprite.uv_min = typography::white();
        sprite.uv_max = sprite.uv_min;
        batch.push(sprite)?;
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "editor panel layout consumes current authoring selection, scroll, field draft, and mode state"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn build(
        &mut self,
        document: &SceneDocument,
        selected: usize,
        size: Vec2,
        playing: bool,
        field: Option<(usize, &str)>,
        scroll: usize,
        parenting: bool,
        inspector: InspectorMode,
        texture_label: &str,
        prefab_label: &str,
        import_config: Option<voxy_gameplay::AudioImportConfig>,
    ) -> Result<SceneMesh, Box<dyn std::error::Error>> {
        self.presented = false;
        self.regions.clear();
        self.labels.get_mut().clear();
        self.import_settings = inspector == InspectorMode::ImportSettings;
        self.designing_ui = !playing && inspector == InspectorMode::GameUi;
        let mut batch = SpriteBatch::new(16000);
        let (left, right) = side_widths(size);
        let rx = size.x - right;
        Self::rails(&mut batch, size, left, right)?;
        if !playing
            && !self.designing_ui
            && document.objects.is_empty()
            && self.hierarchy_search.is_none()
        {
            self.empty_scene(
                &mut batch,
                size,
                left,
                rx,
                inspector != InspectorMode::Profiler,
            )?;
        }
        let hierarchy_title = match (&self.hierarchy_search, self.follow_pick) {
            (_, Some(_)) => self.pick_title.into(),
            (Some(query), None) => format!("Search: {query}"),
            (None, None) if !playing => "Find objects…".into(),
            (None, None) => "SCENE".into(),
        };
        let wide = self.project_bar_height(size, left, playing).is_some();
        if wide {
            let count = if self.designing_ui {
                document
                    .objects
                    .iter()
                    .filter(|o| o.components.contains_key(crate::ui_design::ELEMENT))
                    .count()
            } else {
                document.objects.len()
            };
            self.project_commands(&mut batch, size, count)?;
            self.project_search(&mut batch, size, left, &hierarchy_title)?;
            self.inspector_header(
                &mut batch,
                size,
                inspector == InspectorMode::Profiler,
                false,
            )?;
        } else if playing && inspector == InspectorMode::Profiler && right >= 218. {
            self.label(
                &mut batch,
                icons::SCENE,
                Vec2::new(14., 23.),
                18.,
                size,
                chrome::MINT,
            )?;
            self.text(
                &mut batch,
                "Scene in Play",
                Vec2::new(39., 23.),
                left - 46.,
                size,
            )?;
            self.inspector_header(&mut batch, size, true, true)?;
        } else {
            let search = !playing && self.follow_pick.is_none();
            if search {
                Self::solid(
                    &mut batch,
                    [6., 5., left - 12., 25.],
                    size,
                    [0.007, 0.009, 0.012, 1.],
                )?;
            }
            self.label(
                &mut batch,
                &hierarchy_title,
                Vec2::new(13., 23.),
                left - 22.,
                size,
                if self.hierarchy_search.is_some() {
                    chrome::MINT
                } else {
                    chrome::MUTED
                },
            )?;
            if !playing && self.follow_pick.is_none() {
                self.regions
                    .push(([4.0, 4.0, left - 8.0, 29.0], Action::SearchHierarchy));
            }
            self.text(
                &mut batch,
                if inspector == InspectorMode::Profiler {
                    "Profiler    F3"
                } else {
                    "Inspector    F3"
                },
                Vec2::new(rx + 10.0, 23.0),
                right - 16.0,
                size,
            )?;
            self.regions
                .push(([rx + 4.0, 4.0, right - 8.0, 29.0], Action::Profiler));
        }
        self.build_resource_notice(
            &mut batch,
            left,
            rx,
            size,
            if wide {
                project_header_height(size)
            } else {
                0.
            },
        )?;
        self.build_hierarchy_and_toolbar(
            &mut batch,
            document,
            selected,
            left,
            size,
            scroll,
            parenting,
            playing,
            inspector,
            prefab_label,
        )?;
        if inspector == InspectorMode::Profiler {
            let default_snap = crate::ProfilerSnapshot::default();
            let snap = self.profiler.as_ref().unwrap_or(&default_snap);
            self.build_profiler_page(&mut batch, snap, rx, right, size, playing)?;
        } else if self.designing_ui {
            self.ui_inspector(&mut batch, size, document.objects.get(selected), field)?;
        } else if let Some(object) = document.objects.get(selected) {
            self.label(
                &mut batch,
                &object.name,
                Vec2::new(rx + 12.0, 51.0),
                right - 18.0,
                size,
                if wide {
                    chrome::MINT
                } else {
                    [0.82, 0.88, 0.94, 1.]
                },
            )?;
            if wide {
                Self::tile(
                    &mut batch,
                    [rx + 12., 59., 16., 16.],
                    size,
                    if object.active {
                        chrome::MINT
                    } else {
                        chrome::OUTLINE
                    },
                )?;
                if object.active {
                    self.label(
                        &mut batch,
                        icons::CHECK,
                        Vec2::new(rx + 12., 72.),
                        18.,
                        size,
                        chrome::INK,
                    )?;
                }
                self.label(
                    &mut batch,
                    "Active",
                    Vec2::new(rx + 37., 72.),
                    right - 42.,
                    size,
                    chrome::MUTED,
                )?;
            } else {
                self.text(
                    &mut batch,
                    if object.active {
                        "Active: yes"
                    } else {
                        "Active: no"
                    },
                    Vec2::new(rx + 10.0, 73.0),
                    right - 16.0,
                    size,
                )?;
            }
            self.regions
                .push(([rx + 4.0, 55.0, right - 8.0, 24.0], Action::Active));
            let audio_mode = inspector == InspectorMode::Audio;
            let resource = object
                .components
                .get(if audio_mode {
                    "game.audio-source.v1"
                } else {
                    "editor.model.v1"
                })
                .and_then(|value| {
                    if audio_mode {
                        value["asset"].as_str()
                    } else {
                        value.as_str()
                    }
                })
                .unwrap_or("None");
            let resource = field
                .filter(|(id, _)| audio_mode && *id == 6)
                .map_or(resource, |(_, text)| text);
            self.text(
                &mut batch,
                &format!("{}: {resource}", if audio_mode { "Audio" } else { "Model" }),
                Vec2::new(rx + 10.0, 98.0),
                right - 16.0,
                size,
            )?;
            self.regions.push((
                [rx + 4.0, 80.0, right - 8.0, 24.0],
                if audio_mode {
                    Action::Field(6)
                } else {
                    Action::Resource
                },
            ));
            if let Some((choices, page)) = self.bone_picker.clone() {
                for (row, (index, name)) in choices
                    .iter()
                    .enumerate()
                    .skip(page * 6)
                    .take(6)
                    .enumerate()
                {
                    let y = 116. + row as f32 * 26.;
                    self.text(
                        &mut batch,
                        name,
                        Vec2::new(rx + 10., y + 18.),
                        right - 20.,
                        size,
                    )?;
                    self.regions
                        .push(([rx + 4., y, right - 8., 25.], Action::RetargetBone(index)));
                }
                for (column, label, action) in [
                    (0, "Previous", Action::RetargetBonePage(false)),
                    (1, "Next", Action::RetargetBonePage(true)),
                    (2, "Close", Action::RetargetBoneClose),
                ] {
                    let width = (right - 8.) / 3.;
                    let x = rx + 4. + column as f32 * width;
                    self.text(&mut batch, label, Vec2::new(x + 4., 302.), width - 8., size)?;
                    self.regions.push(([x, 284., width, 25.], action));
                }
                if inspector == InspectorMode::Material {
                    self.text(
                        &mut batch,
                        texture_label,
                        Vec2::new(rx + 10., 286.),
                        right - 16.,
                        size,
                    )?;
                }
            } else if let InspectorMode::PartSizes(page) = inspector {
                self.build_part_sizes(&mut batch, page, playing, field, [rx, right], size)?;
            } else if let InspectorMode::Components(page) = inspector {
                self.build_components_page(
                    &mut batch, document, object, page, playing, field, rx, right, size,
                )?;
            } else if let InspectorMode::Collections(collection, page) = inspector {
                self.build_collections_page(
                    &mut batch, object, collection, page, playing, rx, right, size,
                )?;
            } else if let InspectorMode::Registry(page) = inspector {
                self.build_registry_page(&mut batch, object, page, playing, [rx, right], size)?;
            } else {
                if inspector == InspectorMode::Material {
                    self.build_material_visual_widgets(
                        &mut batch, object, playing, rx, right, size,
                    )?;
                    self.text(
                        &mut batch,
                        if crate::fog_fields::shown(object) {
                            "Fog   /   Albedo"
                        } else {
                            texture_label
                        },
                        Vec2::new(rx + 10., 342.),
                        right - 16.,
                        size,
                    )?;
                }
                if !playing
                    && !self.retarget_draft
                    && self.load_status.is_none()
                    && self.build_label.is_some()
                    && right >= 232.
                    && size.y >= 672.
                {
                    self.lighting_controls(&mut batch, size, right, object, inspector)?;
                }
                let values = inspector_modes::collect_mode_values(
                    object,
                    inspector,
                    import_config,
                    self.model_import_config,
                );
                let row = if inspector == InspectorMode::Mixer && values.len() > 11 {
                    // 13 Mixer rows (2 bus + 8 reverb fields + 3 cone fields) must
                    // finish above the footer at y=354.
                    18.0
                } else if (inspector == InspectorMode::Physics && values.len() > 11)
                    || (inspector == InspectorMode::Material && values.len() > 6)
                {
                    19.0
                } else if inspector == InspectorMode::Lighting
                    || (inspector == InspectorMode::Physics && values.len() > 8)
                    || (inspector == InspectorMode::Material && values.len() > 5)
                    || (inspector == InspectorMode::Mixer && values.len() > 8)
                {
                    20.0
                } else {
                    26.0
                };
                let visible = values.into_iter().enumerate().filter(|(index, _)| {
                    inspector != InspectorMode::ImportSettings
                        || self
                            .model_import_config
                            .is_none_or(|(_, fields)| fields.allows(*index))
                });
                for (line, (index, (label, value))) in visible.enumerate() {
                    let y = 116.0 + line as f32 * row;
                    let overridden = !playing && self.overridden_fields.contains(&index);
                    let reset_text_width: f32 = self.measure("Reset");
                    let reset_width = reset_text_width.ceil() + 12.0;
                    let field_width = right - if overridden { reset_width + 12.0 } else { 8.0 };
                    let color_channel = (inspector == InspectorMode::Lighting)
                        .then(|| crate::lighting_fields::color_channel(object, index))
                        .flatten();
                    let (field_region_width, slider_region) = match color_channel {
                        Some(channel) if field_width >= 172.0 => {
                            let field_region_width = 140.0;
                            let slider_width = field_width - field_region_width - 2.0;
                            (
                                field_region_width,
                                Some((channel, field_region_width, slider_width)),
                            )
                        }
                        _ => (field_width, None),
                    };
                    let grouped = wide
                        && inspector == InspectorMode::Transform
                        && !overridden
                        && index < 9
                        && field.is_none_or(|(id, _)| id != index);
                    if grouped {
                        Self::tile(
                            &mut batch,
                            [rx + 86., y, field_width - 88., row - 2.],
                            size,
                            chrome::FIELD,
                        )?;
                    } else if inspector == InspectorMode::Transform
                        && self.build_label.is_some()
                        && !playing
                    {
                        Self::solid(
                            &mut batch,
                            [rx + 6., y, field_width - 4., row - 2.],
                            size,
                            chrome::FIELD,
                        )?;
                        let accent = [chrome::RED, chrome::MINT, chrome::BLUE][index % 3];
                        Self::solid(&mut batch, [rx + 6., y + 3., 2., row - 8.], size, accent)?;
                    }
                    if let Some(bar_val) =
                        inspector_modes::material_slider_fill(object, inspector, index, value)
                        && bar_val > 0.
                    {
                        Self::solid(
                            &mut batch,
                            [rx + 4.0, y, field_width * bar_val, row - 1.0],
                            size,
                            [0.14, 0.28, 0.36, 0.85],
                        )?;
                    }
                    if field.is_some_and(|(id, _)| id == index) {
                        Self::solid(
                            &mut batch,
                            [
                                rx + 4.0,
                                y,
                                if slider_region.is_some() {
                                    field_region_width
                                } else {
                                    field_width
                                },
                                row - 1.0,
                            ],
                            size,
                            [0.2, 0.25, 0.32, 1.0],
                        )?;
                    }
                    let light_map_rows = inspector == InspectorMode::Lighting
                        && object.components.contains_key(crate::lighting_fields::MAP);
                    let value = field.filter(|(id, _)| *id == index).map_or_else(
                        || {
                            if light_map_rows && index == 5 {
                                (value as f32).to_string()
                            } else if (light_map_rows && index == 4)
                                || (inspector == InspectorMode::Material
                                    && crate::fog_fields::shown(object)
                                    && matches!(index, 0 | 7))
                                || (inspector == InspectorMode::ImportSettings
                                    && (self.model_import_config.is_none() || index > 0))
                                || (inspector == InspectorMode::Physics
                                    && crate::prefab_fields::physics_layer_field(object, index)
                                        .is_some())
                            {
                                format!("{value:.0}")
                            } else {
                                format!("{value:.3}")
                            }
                        },
                        |(_, value)| value.to_owned(),
                    );
                    if grouped {
                        self.transform_line(
                            &mut batch,
                            size,
                            [rx + 4., y, field_width, row - 1.],
                            index,
                            &value,
                        )?;
                    } else {
                        self.text(
                            &mut batch,
                            &if overridden {
                                format!("* {value} {label}")
                            } else {
                                format!("{label}: {value}")
                            },
                            Vec2::new(rx + 10.0, y + row - 8.0),
                            field_region_width - 8.0,
                            size,
                        )?;
                    }
                    self.regions.push((
                        [rx + 4.0, y, field_region_width, row - 1.0],
                        Action::Field(index),
                    ));
                    if let Some((channel, _, slider_width)) = slider_region {
                        let rect = [
                            rx + 4.0 + field_region_width + 2.0,
                            y,
                            slider_width,
                            row - 1.0,
                        ];
                        let value = crate::lighting_fields::color(object)[usize::from(channel)];
                        inspector_modes::draw_lighting_color_slider(
                            &mut batch, size, rect, channel, value,
                        )?;
                        self.regions
                            .push((rect, Action::LightingColorSlider(channel)));
                    }
                    if overridden {
                        let rect = [rx + right - reset_width - 4.0, y, reset_width, row - 1.0];
                        Self::solid(&mut batch, rect, size, [0.18, 0.24, 0.3, 1.0])?;
                        self.text(
                            &mut batch,
                            "Reset",
                            Vec2::new(rect[0] + 6.0, y + row - 8.0),
                            reset_width - 12.0,
                            size,
                        )?;
                        self.regions.push((rect, Action::ResetField(index)));
                    }
                }
            }
            if audio_mode {
                let settings = field
                    .filter(|(id, _)| *id == 7)
                    .map(|(_, text)| text)
                    .or_else(|| {
                        object
                            .components
                            .get("game.audio-source.v1")
                            .and_then(|source| source["import_settings"].as_str())
                    })
                    .unwrap_or("default");
                self.text(
                    &mut batch,
                    &format!("Settings: {settings}"),
                    Vec2::new(rx + 10., 298.),
                    right - 16.,
                    size,
                )?;
                self.regions
                    .push(([rx + 4., 280., right - 8., 24.], Action::Field(7)));
            }
            if self.build_label.is_some()
                && self.load_status.is_none()
                && !playing
                && !self.retarget_draft
                && self.bone_picker.is_none()
                && matches!(
                    inspector,
                    InspectorMode::Transform | InspectorMode::Material | InspectorMode::Lighting
                )
                && right >= 232.
                && size.y >= 672.
            {
                self.project_inspector(&mut batch, size, right, object, inspector)?;
            } else {
                self.build_inspector_footer(
                    &mut batch, object, inspector, playing, field, rx, right, size,
                )?;
            }
        }
        if playing && inspector == InspectorMode::Profiler {
            self.play_controls(
                &mut batch,
                size,
                rx,
                right,
                document.objects.get(selected).map(|o| o.name.as_str()),
            )?;
        }
        let actions: Vec<_> = self.regions.iter().map(|(_, action)| *action).collect();
        self.focus.reconcile_with_registry(
            &actions,
            document,
            selected,
            inspector,
            &self.registry,
        )?;
        let mut hit_regions = Vec::with_capacity(self.regions.len());
        for &(rect, action) in &self.regions {
            let region = voxy_ui::HitRegion {
                id: self.focus.id_for(action).ok_or("missing focus target")?,
                origin: [rect[0], rect[1]],
                size: [rect[2], rect[3]],
                enabled: !playing || action.enabled_during_play(),
            };
            if let Some(region) = region.clipped([0.0; 2], size.to_array())? {
                hit_regions.push(region);
            }
        }
        self.pointer.set_regions(&hit_regions)?;
        for &(r, action) in &self.regions {
            if self
                .pointer
                .hovered()
                .is_some_and(|id| self.focus.action_for(id) == Some(action))
            {
                Self::solid(&mut batch, r, size, [0.54, 0.88, 0.82, 0.10])?;
            }
            if self.focus.is_focused(action) {
                let color = chrome::MINT;
                Self::solid(&mut batch, [r[0], r[1], r[2], 2.0], size, color)?;
                Self::solid(
                    &mut batch,
                    [r[0], r[1] + r[3] - 2.0, r[2], 2.0],
                    size,
                    color,
                )?;
                Self::solid(&mut batch, [r[0], r[1], 2.0, r[3]], size, color)?;
                Self::solid(
                    &mut batch,
                    [r[0] + r[2] - 2.0, r[1], 2.0, r[3]],
                    size,
                    color,
                )?;
            }
        }
        batch.mesh().map_err(Into::into)
    }

    /// Centered modal used by the keyboard rebinding overlay. The panel atlas
    /// already contains printable ASCII glyphs; no extra texture is uploaded.
    pub(crate) fn rebind_mesh(
        &self,
        lines: &[String],
        size: Vec2,
    ) -> Result<SceneMesh, Box<dyn std::error::Error>> {
        let width = 360.0_f32.min((size.x - 20.0).max(1.0));
        let height = (lines.len() as f32 * 20.0 + 24.0).min((size.y - 20.0).max(1.0));
        let x = ((size.x - width) * 0.5).max(0.0);
        let y = ((size.y - height) * 0.5).max(0.0);
        let mut batch = SpriteBatch::new(4096);
        Self::solid(
            &mut batch,
            [x, y, width, height],
            size,
            [0.02, 0.025, 0.04, 0.92],
        )?;
        for (index, line) in lines.iter().enumerate() {
            self.text(
                &mut batch,
                line,
                Vec2::new(x + 10.0, y + 20.0 + index as f32 * 20.0),
                width - 20.0,
                size,
            )?;
        }
        batch.mesh().map_err(Into::into)
    }
}

#[cfg(test)]
mod gpu_tests;

#[cfg(test)]
mod safe_view_tests {
    use super::*;
    #[test]
    fn project_commands_reserve_only_covered_pixels() {
        let top = project_header_height(Vec2::new(1280., 800.));
        assert_eq!(top, 52.);
        assert_eq!(
            safe_view_rect([2560, 1600], [0, 0, 1280, 1600], 2., top),
            Some([444., 104., 836., 1496.])
        );
        assert_eq!(
            safe_view_rect([2560, 1600], [1280, 800, 1280, 800], 2., top),
            Some([0., 0., 736., 800.])
        );
        assert_eq!(
            safe_view_rect([2560, 1600], [0, 0, 1280, 104], 2., top),
            None
        );
        assert_eq!(project_header_height(Vec2::new(1024., 580.)), 0.);
        assert_eq!(project_header_height(Vec2::new(1920., 579.)), 0.);
    }

    #[test]
    fn panel_safe_areas_follow_dpi_and_odd_split_regions() {
        assert_eq!(
            safe_view_rect([1001, 700], [0, 0, 500, 700], 1., 0.),
            Some([150., 0., 350., 700.])
        );
        assert_eq!(
            safe_view_rect([1001, 700], [500, 0, 501, 700], 1., 0.),
            Some([0., 0., 321., 700.])
        );
        assert_eq!(
            safe_view_rect([2002, 1400], [0, 0, 1001, 1400], 2., 0.),
            Some([300., 0., 701., 1400.])
        );
        assert_eq!(
            safe_view_rect([2002, 1400], [1001, 0, 1001, 1400], 2., 0.),
            Some([0., 0., 641., 1400.])
        );
        assert!(safe_view_rect([1001, 700], [0, 0, 100, 700], 1., 0.).is_none());
        assert!(safe_view_rect([1001, 700], [0, 0, 500, 700], 0., 0.).is_none());
    }
}
