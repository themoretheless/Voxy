use super::*;
use voxy_gameplay::UiTooltip;

impl Layout<'_> {
    fn id(&self, owner: NodeId) -> Option<&str> {
        self.ids.get(&owner).map(|id| id.0.as_str())
    }

    fn target(&self, point: [f32; 2]) -> Option<(NodeId, bool, bool)> {
        if let Some(&(owner, _)) = self.tracks.iter().find(|(_, area)| contains(*area, point)) {
            return Some((owner, false, true));
        }
        self.router
            .pointer_target(point)
            .map(|(id, enabled)| (id, enabled, false))
    }

    fn exposure(&self, node: NodeId) -> Option<geometry::Exposure> {
        let mut layers = self.router.pointer_regions();
        let (_, region) = layers.find(|&(id, _)| id == node)?;
        let blockers = layers
            .map(|(_, region)| rect(&region))
            .chain(self.tracks.iter().map(|(_, area)| *area));
        Some(exposure(rect(&region), blockers))
    }

    fn hit(&self, point: [f32; 2]) -> Option<Value> {
        let (owner, enabled, scrollbar) = self.target(point)?;
        Some(
            json!({"id":self.id(owner),"point":point,"acceptsPress":enabled,"scrollbar":scrollbar}),
        )
    }

    // Independent of the requested filter, page and text measurement.
    pub(crate) fn layout_id(&self) -> ResultOf<String> {
        use std::hash::{Hash, Hasher};
        let mut scope = std::hash::DefaultHasher::new();
        if self.input.is_some() {
            self.scene.identity().hash(&mut scope);
            std::process::id().hash(&mut scope);
        }
        let nodes: Vec<_> = self
            .snapshot
            .elements
            .iter()
            .map(|e| {
                json!([
                    self.id(e.owner),
                    e.rect,
                    e.clip,
                    e.enabled,
                    e.descriptor,
                    e.control,
                    e.control_state,
                    e.text_input,
                    e.scroll,
                    e.zoom,
                    e.selected,
                    e.accessibility
                ])
            })
            .collect();
        let tracks: Vec<_> = self
            .tracks
            .iter()
            .map(|(owner, area)| (self.id(*owner), area))
            .collect();
        digest(&json!([
            scope.finish(),
            self.snapshot.viewport,
            nodes,
            tracks
        ]))
    }

    pub(crate) fn click_point(
        &self,
        node_id: &str,
        expected: &str,
        point: Option<[f32; 2]>,
    ) -> ResultOf<[f32; 2]> {
        if self.layout_id()? != expected {
            return Err("Stale UI layout. Inspect again before clicking.".into());
        }
        if self.input.is_some_and(SceneUiRuntime::pointer_held) {
            return Err("Release the active pointer before clicking".into());
        }
        let owner = self
            .snapshot
            .elements
            .iter()
            .find(|e| self.id(e.owner) == Some(node_id))
            .ok_or("UI target is absent or hidden")?
            .owner;
        let p = point
            .or_else(|| self.exposure(owner)?.point)
            .ok_or("UI target is clipped or covered")?;
        match self.target(p) {
            Some((id, true, false)) if id == owner => Ok(p),
            Some((id, _, _)) if id != owner => {
                Err(format!("Point intercepted by {}", self.id(id).unwrap_or("unknown")).into())
            }
            _ => Err("Point is outside the target or does not accept a press".into()),
        }
    }

    fn content(
        &self,
        el: &UiElementSnapshot,
        order: usize,
        run: Option<&PreparedUiText>,
    ) -> ResultOf<Value> {
        let owner = el.owner;
        let (role, label, description) = el
            .accessible_label()
            .map_or((None, "", ""), |(r, l, d)| (Some(r), l, d));
        let area = self.exposure(owner);
        let center_hit = el.clip.and_then(|c| self.target(center(c)));
        let enabled = self
            .router
            .pointer_regions()
            .any(|(o, r)| o == owner && r.enabled);
        let reachable = area.as_ref().and_then(|v| v.point);
        let click = reachable.filter(|&point| self.target(point) == Some((owner, true, false)));
        let selected_text = self.input.and_then(|i| i.text_selection(owner));
        let metrics = run.map(|label| text::metrics(el, label));
        let mut issues = Vec::new();
        if el.clip.is_none() {
            issues.push("clipped_away");
        }
        if enabled && reachable.is_none() {
            issues.push("covered");
        }
        if enabled && label.is_empty() {
            issues.push("unnamed_control");
        }
        if enabled && !el.enabled {
            return Err("inconsistent input target".into());
        }
        if el.text_input.is_none()
            && let Some(m) = &metrics
            && (m["fullyClipped"] != 0 || m["partlyClipped"] != 0)
        {
            issues.push("text_clipped");
        }
        Ok(json!({
            "id":self.id(owner),"name":self.scene.name(owner)?,
            "parent":self.scene.parent(owner)?.and_then(|node|self.id(node)),
            "order":order,"active":true,"role":role,"label":label,"description":description,
            "visible":el.clip.is_some(),"enabled":el.enabled, "acceptsPress":enabled,
            "rect":el.rect, "clip":el.clip,"layer":el.descriptor.layer, "action":el.descriptor.action,
            "clickPoint":click, "centerTarget":center_hit.and_then(|(id,_,_)|self.id(id)),
            "exposedFraction":area.map_or(0.,|v|v.fraction),
            "selected":el.selected, "control":el.control, "value":el.control_state.map(|v|v.0),
            "checked":el.control_state.map(|v|v.1), "scrollable":el.scrollable,"scroll":el.scroll, "zoom":el.zoom,
            "text":el.descriptor.text, "alignment":[el.text_align,el.text_valign], "textMetrics":metrics,
            "tooltip":self.scene.component::<UiTooltip>(owner)?, "color":el.descriptor.color,
            "textCursorByte":self.input.and_then(|i|i.text_cursor(owner)), "selectionBytes":selected_text,
            "focused":self.input.and_then(SceneUiRuntime::focused_owner)==Some(owner),
            "issues":issues,
        }))
    }

    pub(super) fn report(
        &self,
        query: &Query,
        runs: &[PreparedUiText],
        measured: bool,
    ) -> ResultOf<Value> {
        let mut nodes = Vec::new();
        for (order, el) in self.snapshot.elements.iter().enumerate() {
            if self.id(el.owner).is_some_and(|id| query.accepts(id)) {
                let run = runs.iter().find(|r| r.owner == el.owner);
                nodes.push(self.content(el, order, run)?);
            }
        }
        for (owner, descriptor) in self.scene.components::<UiElement>() {
            if self.snapshot.elements.iter().any(|e| e.owner == owner)
                || !self.id(owner).is_some_and(|id| query.accepts(id))
            {
                continue;
            }
            let active = self.scene.active_in_hierarchy(owner)?;
            nodes.push(json!({
                "id":self.id(owner),"name":self.scene.name(owner)?,
                "parent":self.scene.parent(owner)?.and_then(|node|self.id(node)),
                "active":active,"visible":false,"acceptsPress":false,"enabled":false,"clickPoint":null,
                "text":descriptor.text,"action":descriptor.action,
                "hiddenReason":if active {"layout"}else{"inactive"}
            }));
        }
        let mut data = page(nodes, query)?;
        data["layoutId"] = json!(self.layout_id()?);
        data["viewport"] = json!(self.snapshot.viewport.map(|n| n as u32));
        data["coordinates"] = json!("viewport_px_xywh");
        data["hit"] = json!(query.point.and_then(|p| self.hit(p)));
        data["focusedId"] = json!(
            self.input
                .and_then(SceneUiRuntime::focused_owner)
                .and_then(|o| self.id(o))
        );
        data["textMeasured"] = json!(measured);
        data["pointerHeld"] = json!(self.input.is_some_and(SceneUiRuntime::pointer_held));
        Ok(data)
    }
}
