//! Read-only semantic UI queries. These do not advance time, acknowledge a
//! presentation, move a pointer, take focus, change a save or create a device.
mod controls;
mod geometry;
mod layout;
mod live;
pub(crate) use live::{Operation, Surface};
mod text;
use crate::{App, prefab_authoring::AuthoringProject, ui_text::UiTextPreparation};
use geometry::{Rect, center, contains, exposure, rect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use voxy_gameplay::{
    PreparedUiText, SceneUiRuntime, SceneUiSnapshot, UiElement, UiElementSnapshot,
};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    #[serde(default)]
    pub point: Option<[f32; 2]>,
    #[serde(default)]
    pub node_id: Option<String>,
    #[serde(default)]
    pub offset: usize,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub measure_text: Option<bool>,
}

impl Query {
    pub(crate) fn validate(&self) -> ResultOf<usize> {
        let limit = self.limit.unwrap_or(32);
        if !(1..=64).contains(&limit) || self.offset > 65536 {
            return Err("Expected limit 1..64 and offset 0..65536".into());
        }
        if self.point.is_some_and(|p| p.iter().any(|n| !n.is_finite()))
            || self
                .node_id
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.len() > 4096)
        {
            return Err("Invalid point or node_id".into());
        }
        Ok(limit)
    }

    pub(crate) fn accepts(&self, id: &str) -> bool {
        self.node_id.as_ref().is_none_or(|expected| expected == id)
    }
}

pub(crate) fn digest(value: &Value) -> ResultOf<String> {
    Ok(blake3::hash(&serde_json::to_vec(value)?)
        .to_hex()
        .to_string())
}

// Limit on the complete JSON response, including worst-case string escaping.
// Use the returned offset to page through the original ordered sequence.
pub(crate) fn page(items: impl IntoIterator<Item = Value>, query: &Query) -> ResultOf<Value> {
    let limit = query.validate()?;
    let mut total = 0;
    let mut bytes = 0;
    let mut nodes = Vec::new();
    let mut more = false;
    for item in items {
        total += 1;
        if total <= query.offset || more {
            continue;
        }
        bytes += serde_json::to_vec(&item)?.len();
        if nodes.len() == limit || bytes > 240 * 1024 {
            if nodes.is_empty() {
                return Err("UI node exceeds reply budget".into());
            }
            more = true;
        } else {
            nodes.push(item);
        }
    }
    Ok(json!({"nodes": nodes, "total":total, "offset":query.offset,
              "nextOffset": more.then_some(query.offset+nodes.len())}))
}

pub(crate) struct Layout<'a> {
    scene: &'a SceneGraph,
    ids: HashMap<NodeId, &'a ObjectId>,
    input: Option<&'a SceneUiRuntime>,
    router: SceneUiRuntime,
    snapshot: SceneUiSnapshot,
    tracks: Vec<(NodeId, Rect)>,
}

impl<'a> Layout<'a> {
    pub(crate) fn new(
        scene: &'a SceneGraph,
        ids: impl Iterator<Item = (NodeId, &'a ObjectId)>,
        input: Option<&'a SceneUiRuntime>,
        viewport: [f32; 2],
    ) -> ResultOf<Self> {
        let router = if let Some(live) = input {
            live.preview_input(scene, viewport)?
        } else {
            let mut fresh = SceneUiRuntime::new(128);
            fresh.refresh(scene, viewport)?;
            fresh
        };
        let snapshot = router.snapshot_with_text().ok_or("missing UI layout")?;
        let tracks = voxy_gameplay::scrollbar_input_rects(&snapshot, scene);
        let ids: HashMap<_, _> = ids.collect();
        if scene
            .components::<UiElement>()
            .any(|(owner, _)| !ids.contains_key(&owner))
        {
            return Err("UI owner has no durable object ID".into());
        }
        Ok(Self {
            scene,
            ids,
            input,
            router,
            snapshot,
            tracks,
        })
    }

    pub(crate) fn application(app: &'a App, viewport: [f32; 2]) -> ResultOf<Self> {
        Self::new(
            &app.scene,
            app.instances.iter().copied().zip(&app.object_ids),
            Some(app.game_ui_input.accessibility_runtime()),
            viewport,
        )
    }

    pub(crate) fn presented(app: &'a App) -> ResultOf<Self> {
        let presented = app
            .ui_live
            .focus_snapshot()
            .ok_or("UI awaiting presentation")?;
        let viewport = app.window_hud_area().size.to_array();
        if !app.ui_live.ready()
            || *presented != voxy_gameplay::extract_scene_ui(&app.scene, viewport, 128)?
        {
            return Err("UI awaiting presentation of current layout".into());
        }
        Self::application(app, viewport)
    }

    pub(crate) fn inspect(
        &self,
        query: &Query,
        project: &AuthoringProject,
        fonts: Option<&UiTextPreparation>,
    ) -> ResultOf<Value> {
        query.validate()?;
        let measured = query.measure_text.unwrap_or(true);
        let prepared;
        let overlay;
        let runs = if measured {
            let fonts = if let Some(ready) = fonts {
                ready
            } else {
                prepared = UiTextPreparation::prepare(self.scene, project, self.snapshot.viewport)?;
                &prepared
            };
            if self
                .snapshot
                .elements
                .iter()
                .any(|e| e.text_input.is_some())
            {
                overlay = fonts.prepare_snapshot(
                    &self.snapshot,
                    self.input
                        .and_then(SceneUiRuntime::focused_text_display_cursor),
                )?;
                &overlay
            } else {
                &fonts.runs
            }
        } else {
            &[] as &[PreparedUiText]
        };
        self.report(query, runs, measured)
    }
}
