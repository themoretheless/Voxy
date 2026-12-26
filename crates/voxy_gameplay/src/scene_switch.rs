//! Authored group activation. A button or a tagged actor entering a trigger
//! swaps groups without saving runtime handles or executable callbacks.
use crate::{BoxTrigger, GameplayError, UiElement};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use voxy_scene::{NodeId, SceneCommands, SceneGraph, TriggerEvent, TriggerPhase};

pub const SCENE_SWITCH_ACTION: &str = "voxy.scene.switch";
const MAX_GROUPS: usize = 16;
const MAX_TARGETS: usize = 128;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct SceneGroup(pub String);

/// A switch with an actor group runs on trigger enter. A switch without an
/// actor group runs from a UI action. Lists are disjoint and nonempty in total.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SceneSwitch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    #[serde(default)]
    pub enable: Vec<String>,
    #[serde(default)]
    pub disable: Vec<String>,
}

fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
}

fn ui_switch(scene: &SceneGraph, node: NodeId) -> Result<bool, GameplayError> {
    Ok(scene
        .component::<UiElement>(node)?
        .and_then(|ui| ui.action.as_deref())
        == Some(SCENE_SWITCH_ACTION))
}

pub(crate) fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (_, group) in scene.components::<SceneGroup>() {
        if !valid_name(&group.0) {
            return Err("invalid scene group name".into());
        }
    }
    for (node, switch) in scene.components::<SceneSwitch>() {
        match &switch.actor {
            Some(actor) => {
                if scene.component::<BoxTrigger>(node)?.is_none()
                    || ui_switch(scene, node)?
                    || !scene.components::<SceneGroup>().any(|(_, g)| &g.0 == actor)
                {
                    return Err(
                        "trigger switch requires an existing actor group and box trigger".into(),
                    );
                }
            }
            None if !ui_switch(scene, node)? => {
                return Err("UI switch requires voxy.scene.switch".into());
            }
            None => {}
        }
        switch.changes(scene)?;
    }
    for (node, ui) in scene.components::<UiElement>() {
        if ui.action.as_deref() == Some(SCENE_SWITCH_ACTION)
            && scene.component::<SceneSwitch>(node)?.is_none()
        {
            return Err("voxy.scene.switch requires game.switch.v1".into());
        }
    }
    Ok(())
}

impl SceneSwitch {
    fn changes(&self, scene: &SceneGraph) -> Result<Vec<(NodeId, bool)>, GameplayError> {
        let count = self.enable.len().saturating_add(self.disable.len());
        if !(1..=MAX_GROUPS).contains(&count) {
            return Err("invalid switch group count".into());
        }
        let mut names = BTreeSet::new();
        for name in self.enable.iter().chain(&self.disable) {
            if !valid_name(name) || !names.insert(name) {
                return Err("invalid or repeated switch group".into());
            }
        }
        let mut changes = Vec::new();
        for (node, group) in scene.components::<SceneGroup>() {
            let enabled = self.enable.contains(&group.0);
            if !enabled && !self.disable.contains(&group.0) {
                continue;
            }
            if changes.len() >= MAX_TARGETS || scene.component::<crate::VoxelCell>(node)?.is_some()
            {
                return Err("switch target budget exceeded or reserved voxel cell".into());
            }
            names.remove(&group.0);
            changes.push((node, enabled));
        }
        if !names.is_empty() {
            return Err("switch references an unknown scene group".into());
        }
        Ok(changes)
    }

    /// Admit the button's whole operation with the normal scene command budget.
    /// # Errors
    /// Rejects invalid groups, foreign scenes and full command queues.
    pub fn enqueue(
        &self,
        scene: &SceneGraph,
        commands: &mut SceneCommands,
    ) -> Result<(), GameplayError> {
        if self.actor.is_some() || commands.scene_identity() != scene.identity() {
            return Err("invalid UI switch target".into());
        }
        commands.set_active_group(&self.changes(scene)?)?;
        Ok(())
    }

    /// Apply an authored trigger in the fixed-step delivery phase of both hosts.
    /// The tracker may deliver exits for retired nodes, which carry no action.
    /// # Errors
    /// Rejects invalid handles and unknown target groups before mutation.
    pub fn trigger(scene: &mut SceneGraph, event: TriggerEvent) -> Result<(), GameplayError> {
        if event.phase != TriggerPhase::Enter {
            return Ok(());
        }
        let Some(switch) = scene.component::<Self>(event.trigger)? else {
            return Ok(());
        };
        let Some(required) = &switch.actor else {
            return Ok(());
        };
        if !scene.active_in_hierarchy(event.trigger)?
            || !scene.active_in_hierarchy(event.collider)?
            || scene.component::<SceneGroup>(event.collider)?.map(|g| &g.0) != Some(required)
        {
            return Ok(());
        }
        for (id, active) in switch.changes(scene)? {
            scene.set_active(id, active)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    #[test]
    fn only_matching_actor_enter_activates_next_stage_and_retires_previous() {
        let mut scene = SceneGraph::new(5);
        let mut group = |name: &str| {
            let node = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(node, SceneGroup(name.to_owned()))
                .unwrap();
            node
        };
        let actor = group("hero");
        let npc = group("scout");
        let trigger = group("stage1");
        let label = group("stage1");
        let next = group("stage2");
        scene.set_active(next, false).unwrap();
        scene
            .insert_component(
                trigger,
                BoxTrigger {
                    half_extents: [1.; 3],
                },
            )
            .unwrap();
        let mut switch = SceneSwitch {
            actor: Some("hero".into()),
            enable: vec!["stage2".into()],
            disable: vec!["stage1".into()],
        };
        scene.insert_component(trigger, switch.clone()).unwrap();
        validate(&scene).unwrap();
        let enter = TriggerEvent {
            trigger,
            collider: actor,
            phase: TriggerPhase::Enter,
        };
        SceneSwitch::trigger(
            &mut scene,
            TriggerEvent {
                collider: npc,
                ..enter
            },
        )
        .unwrap();
        SceneSwitch::trigger(
            &mut scene,
            TriggerEvent {
                phase: TriggerPhase::Exit,
                ..enter
            },
        )
        .unwrap();
        assert!(!scene.active_self(next).unwrap());
        switch.enable.push("missing".into());
        scene.insert_component(trigger, switch.clone()).unwrap();
        assert!(validate(&scene).is_err());
        assert!(SceneSwitch::trigger(&mut scene, enter).is_err());
        assert!(scene.active_self(label).unwrap());
        switch.enable.pop();
        scene.insert_component(trigger, switch.clone()).unwrap();
        SceneSwitch::trigger(&mut scene, enter).unwrap();
        assert!(!scene.active_self(trigger).unwrap());
        assert!(!scene.active_self(label).unwrap());
        assert!(scene.active_self(next).unwrap());
        switch.disable.push("stage2".into());
        scene.insert_component(trigger, switch).unwrap();
        assert!(validate(&scene).is_err());
    }
}
