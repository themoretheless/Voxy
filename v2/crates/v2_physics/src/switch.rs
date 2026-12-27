//! Named groups of objects and zones that switch them on and off.
use crate::Trigger;
use std::collections::BTreeSet;
use v2_ecs::{Active, Entity, Inactive, Reflect, World};

const MAX_GROUPS: usize = 16;
const MAX_TARGETS: usize = 128;

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "scene.group",
    category = "Scene",
    persist,
    validate = Self::validate,
    doc = "Name under which switches find this object, together with all others of the same name"
)]
pub struct SceneGroup {
    #[reflect(doc = "1 to 64 letters, digits, `-`, `.` or `_`")]
    pub name: String,
}

impl Default for SceneGroup {
    fn default() -> Self {
        Self {
            name: "group".into(),
        }
    }
}

impl SceneGroup {
    fn validate(&mut self) -> Result<(), String> {
        check_name(&self.name)
    }
}

/// Changes only the `Active` of the objects in the groups, never where they hang.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "scene.switch",
    category = "Scene",
    persist,
    validate = Self::validate,
    doc = "Next to a zone: whoever of the group `actor` comes in switches the other groups on and off"
)]
pub struct SceneSwitch {
    #[reflect(doc = "Group of those who set it off. Without one only the game does")]
    pub actor: String,
    #[reflect(doc = "Groups to switch on")]
    pub enable: Vec<String>,
    #[reflect(doc = "Groups to switch off")]
    pub disable: Vec<String>,
}

impl SceneSwitch {
    /// What can be told without the world. A new switch has no groups yet.
    fn validate(&mut self) -> Result<(), String> {
        if !self.actor.is_empty() {
            check_name(&self.actor)?;
        }
        let mut seen = BTreeSet::new();
        for name in self.enable.iter().chain(&self.disable) {
            check_name(name)?;
            if !seen.insert(name) {
                return Err(format!("group `{name}` is in the switch twice"));
            }
        }
        if seen.len() > MAX_GROUPS {
            return Err(format!("a switch takes at most {MAX_GROUPS} groups"));
        }
        Ok(())
    }

    /// The objects that it changes and whether they go on, or why it cannot work.
    fn targets(&self, world: &World) -> Result<Vec<(Entity, bool)>, String> {
        self.clone().validate()?;
        let members = |name: &str| {
            let all = world.iter::<SceneGroup>().filter(|(_, g)| g.name == name);
            let all: Vec<Entity> = all.map(|(e, _)| e).collect();
            match all.is_empty() {
                true => Err(format!("no object is in group `{name}`")),
                false => Ok(all),
            }
        };
        if !self.actor.is_empty() {
            members(&self.actor)?;
        }
        let mut targets = Vec::new();
        for (names, on) in [(&self.enable, true), (&self.disable, false)] {
            for name in names {
                targets.extend(members(name)?.into_iter().map(|e| (e, on)));
            }
        }
        match targets.len() {
            0 => Err("the switch has no groups".into()),
            1..=MAX_TARGETS => Ok(targets),
            n => Err(format!("{n} objects are more than {MAX_TARGETS}")),
        }
    }
}

fn check_name(name: &str) -> Result<(), String> {
    let fits = |c: u8| c.is_ascii_alphanumeric() || b"-._".contains(&c);
    match (1..=64).contains(&name.len()) && name.bytes().all(fits) {
        true => Ok(()),
        false => Err(format!(
            "group name `{name}` must be 1 to 64 letters, digits, `-`, `.` or `_`"
        )),
    }
}

fn named(entity: Entity, error: String) -> String {
    format!("switch #{}: {error}", entity.index)
}

/// Does what the switch on an object says, whoever asks for it. An error changes nothing.
pub fn apply_switch(world: &mut World, entity: Entity) -> Result<(), String> {
    let switch = world.get::<SceneSwitch>(entity).ok_or("has no switch");
    let targets = switch.map_err(String::from).and_then(|s| s.targets(world));
    for (e, on) in targets.map_err(|e| named(entity, e))? {
        if world.get::<Active>(e).is_none_or(|a| a.on) != on {
            world.insert(e, Active { on });
        }
    }
    world.sync_active();
    Ok(())
}

/// The first switch that cannot work, for whoever hands the scene on.
pub fn check_switches(world: &World) -> Result<(), String> {
    for (entity, switch) in world.iter::<SceneSwitch>() {
        let targets = switch.targets(world);
        targets.map_err(|e| named(entity, e))?;
        if !switch.actor.is_empty() && !world.has::<Trigger>(entity) {
            return Err(named(entity, "has an actor, but is no zone".into()));
        }
    }
    Ok(())
}

/// Lets switches act on who has come into their zones. They follow each other in the order of the
/// objects, so that a zone that one of them turns off no longer counts for the next. Returns what
/// is wrong with those that could not act.
pub fn step_switches(world: &mut World) -> Vec<String> {
    let mut switches: Vec<Entity> = world
        .iter::<SceneSwitch>()
        .filter(|(e, s)| {
            let zone = world.get::<Trigger>(*e);
            !s.actor.is_empty() && zone.is_some_and(|z| !z.entered.is_empty())
        })
        .map(|(e, _)| e)
        .collect();
    switches.sort_unstable();
    let mut problems = Vec::new();
    for entity in switches {
        let is_on = |e: Entity| !world.has::<Inactive>(e);
        let (Some(switch), Some(zone)) = (
            world.get::<SceneSwitch>(entity),
            world.get::<Trigger>(entity),
        ) else {
            continue;
        };
        let is_actor = |&e: &Entity| {
            let group = world.get::<SceneGroup>(e);
            is_on(e) && group.is_some_and(|g| g.name == switch.actor)
        };
        if is_on(entity) && zone.entered.iter().any(is_actor) {
            problems.extend(apply_switch(world, entity).err());
        }
    }
    problems
}
