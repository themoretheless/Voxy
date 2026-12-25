//! Build editor panel geometry only when its layout, data or focus changes.
use crate::*;

// Sample the visible counters together. The live clock and attribution
// continue to collect every frame. Rebuild immediately on interaction,
// Pause, Step, scene changes, resizing and initial presentation.
fn profiler_refresh(last: Option<Instant>, now: Instant) -> Instant {
    last.filter(|t| now.saturating_duration_since(*t) < Duration::from_millis(100))
        .unwrap_or(now)
}

impl App {
    fn panel_revision(&self, size: Vec2) -> PanelRevisionKey {
        let preview_phase = self
            .authoring
            .animation_preview
            .as_ref()
            .filter(|preview| self.instances.get(self.selected) == Some(&preview.owner))
            .map(|preview| preview.phase);
        let retarget_draft = self.retarget_draft.is_some();
        let bone_picker_page = self
            .retarget_picker
            .as_ref()
            .map(|picker| (picker.choices.len(), picker.page));
        let texture_has_image = self
            .instances
            .get(self.selected)
            .and_then(|node| {
                let model = self
                    .scene
                    .component::<ModelInstance>(*node)
                    .ok()
                    .flatten()?;
                let asset = self.catalog.snapshot(&model.asset)?;
                let part = self.scene.component::<ModelPart>(*node).ok().flatten()?;
                asset.value().nodes.get(part.node as usize)?.image
            })
            .is_some();
        let (focused, deleted_page) = self.panels.as_ref().map_or((None, 0), |panels| {
            (panels.focus.focused(), panels.deleted_page)
        });
        let profiler_refresh = (self.inspector == InspectorMode::Profiler).then(|| {
            profiler_refresh(
                self.panel_cache
                    .as_ref()
                    .and_then(|key| key.profiler_refresh),
                Instant::now(),
            )
        });
        let playing = self.play.playing.is_some();
        PanelRevisionKey {
            scene_id: self.scene.identity(),
            // In Play, sample the active tree and moving selection alongside the
            // counters. Scene identity and interactions still invalidate at once.
            scene_token: (!playing || profiler_refresh.is_none())
                .then(|| self.scene.change_token()),
            history_doc_ptr: self
                .authoring
                .history
                .as_ref()
                .map_or(0, |history| std::ptr::from_ref(history.current()) as usize),
            retarget_draft,
            bone_picker_page,
            preview_phase_bits: preview_phase.map(f64::to_bits),
            deleted_page,
            focused,
            hovered: self.panels.as_ref().and_then(panels::Panels::hovered),
            selected: self.inspected_index(),
            extra_selected: if playing {
                BTreeSet::new()
            } else {
                self.extra_selected.clone()
            },
            size_bits: [size.x.to_bits(), size.y.to_bits()],
            playing,
            inspector: self.inspector,
            profiler_refresh,
            texture_has_image,
            resource_notice: self.selected_model_notice(),
            prefab_choice: self
                .authoring
                .prefab_assets
                .get(self.authoring.prefab_choice)
                .cloned(),
            import_config: self.active_import_config(),
            part: self.part_view(),
            field: self.field.clone(),
            scroll: if playing {
                self.play_tree_scroll
            } else {
                self.tree_scroll
            },
            parenting: self.parenting.is_some(),
            follow_pick: self.follow_pick.as_ref().map(|pick| pick.key),
        }
    }

    pub(super) fn update_editor_panels_for_frame(
        &mut self,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(window) = &self.window else {
            return Ok(());
        };
        if self.panels.is_none() {
            return Ok(());
        }
        let size = window.inner_size().to_logical::<f32>(window.scale_factor());
        if size.width <= 0.0 || size.height <= 0.0 {
            return Ok(());
        }
        if self.component_edit.is_some()
            && (self.field.is_none() || !matches!(self.inspector, InspectorMode::Components(_)))
        {
            self.component_edit = None;
        }
        let size = Vec2::new(size.width, size.height);
        let mut key = self.panel_revision(size);
        if self.panel_cache.as_ref() != Some(&key) {
            let document = self.panel_document()?;
            let play_position = self
                .instances
                .get(key.selected)
                .and_then(|&node| self.scene.local(node).ok())
                .map(|pose| pose.translation.to_array());
            self.reconcile_component_edit(&document)?;
            key.field.clone_from(&self.field);
            key.inspector = self.inspector;
            let bone_picker = self
                .retarget_picker
                .as_ref()
                .map(|p| (p.choices.clone(), p.page));
            let overrides = self.prefab_overridden_fields(&document)?;
            let collection_resets = self.prefab_collection_resets(&document)?;
            let order_resets = self.prefab_collection_order_resets(&document)?;
            let deleted_items = self.prefab_collection_deleted_items(&document)?;
            let deleted_resets = deleted_items.keys().copied().collect();
            let texture_label = if key.texture_has_image {
                "Texture: PNG/JPEG"
            } else {
                "Texture: none"
            };
            let prefab_label = key
                .prefab_choice
                .as_ref()
                .map_or_else(|| "Prefab: none".into(), |id| format!("Prefab: {}", id.0));
            let profiler = key
                .profiler_refresh
                .map(|_| self.capture_profiler_snapshot());
            let canvas = self.ui_canvas();
            let caret = self.ui_caret();
            let panels = self.panels.as_mut().ok_or("missing panels")?;
            panels.ui_canvas = canvas;
            panels.ui_caret = caret;
            panels.preview_phase = key.preview_phase_bits.map(f64::from_bits);
            panels.retarget_draft = key.retarget_draft;
            panels.bone_picker = bone_picker;
            panels.collection_deleted_resets = deleted_resets;
            panels.collection_deleted_items = deleted_items;
            panels.collection_order_resets = order_resets;
            panels.collection_resets = collection_resets;
            panels.overridden_fields = overrides;
            panels.extra_selected.clone_from(&key.extra_selected);
            panels.follow_pick = key.follow_pick;
            if let Some(pick) = &self.follow_pick {
                panels.pick_title = pick.purpose.title();
            }
            panels.resource_notice.clone_from(&key.resource_notice);
            panels.profiler = profiler;
            panels.play_position = play_position;
            panels.part.clone_from(&key.part);
            panels.model_import_config = match key.import_config {
                Some(crate::audio_settings::ActiveImportConfig::Model(cfg, fields)) => {
                    Some((cfg, fields))
                }
                _ => None,
            };
            let audio_import_cfg = match key.import_config {
                Some(crate::audio_settings::ActiveImportConfig::Audio(cfg)) => Some(cfg),
                _ => None,
            };
            let mesh = panels.build(
                &document,
                key.selected,
                size,
                key.playing,
                key.field.as_ref().map(|(id, text)| (*id, text.as_str())),
                key.scroll,
                key.parenting,
                key.inspector,
                texture_label,
                &prefab_label,
                audio_import_cfg,
            )?;
            if let Some(graphics) = &mut self.graphics {
                graphics.panel_geometry =
                    Some(graphics.renderer.upload_mesh(&graphics.device, &mesh)?);
            }
            self.panel_cache = Some(key);
        }
        Ok(())
    }

    pub(super) fn update_ui_focus_ring(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let ring = self
            .ui_live
            .focus_snapshot()
            .and_then(|snapshot| self.game_ui_input.focus_ring(snapshot));
        let Some(graphics) = &mut self.graphics else {
            return Ok(());
        };
        graphics.residency_cache.geometry_live = graphics.geometry_bytes();
        let deferred = ring.as_ref().is_some_and(|ring| {
            graphics
                .ui_focus_deferred
                .as_ref()
                .is_some_and(|(prior, state)| {
                    prior == ring && *state == graphics.residency_cache.state()
                })
        });
        if graphics.ui_focus_key != ring && !deferred {
            if let Some(ring) = &ring {
                let mesh = ring.mesh()?;
                graphics.residency_cache.geometry_live = graphics.geometry_bytes();
                match ui_live::upload_on(
                    &graphics.renderer,
                    &graphics.device,
                    &graphics.queue,
                    &mut graphics.residency_cache,
                    &[mesh],
                ) {
                    Ok(draws) => {
                        graphics.ui_focus = draws;
                        graphics.ui_focus_key = Some(ring.clone());
                        graphics.ui_focus_deferred = None;
                    }
                    Err(error) => {
                        graphics.ui_focus.clear();
                        graphics.ui_focus_key = None;
                        graphics.residency_cache.geometry_live = graphics.geometry_bytes();
                        graphics.ui_focus_deferred =
                            Some((ring.clone(), graphics.residency_cache.state()));
                        eprintln!("GAME UI FOCUS DEFERRED: {error}");
                    }
                }
            } else {
                graphics.ui_focus.clear();
                graphics.ui_focus_key = None;
                graphics.ui_focus_deferred = None;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiler_refresh_is_bounded_and_never_delays_a_new_panel() {
        let start = Instant::now();
        assert_eq!(profiler_refresh(None, start), start);
        for ms in [1, 8, 16, 33, 99] {
            let now = start + Duration::from_millis(ms);
            assert_eq!(profiler_refresh(Some(start), now), start);
            assert_eq!(profiler_refresh(None, now), now);
        }
        for ms in [100, 101, 1000] {
            let now = start + Duration::from_millis(ms);
            assert_eq!(profiler_refresh(Some(start), now), now);
        }
    }
}
