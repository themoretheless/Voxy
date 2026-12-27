//! What happens to all animated objects in a step.

use crate::components::{AnimationGraph, Animator, CrossFade, FootPlacement, Locomotion, Retarget};
use crate::feet::{FootLock, Stance, check_feet, contact};
use crate::player::{Fade, Moved, Player, Playing, Root, Step};
use crate::{Graph, Pose, Retargeting, Rig, Sync};
use std::sync::Arc;
use v2_ecs::{
    Entity, Inactive, Name, Pack, Packer, Palette, Parent, TransformComponent, Unpacker, World,
};
use v2_math::{Affine, Quat, Vec3};
use v2_physics::{CharacterController, GRAVITY, Layers};
use v2_world::VoxelWorld;

const MAX_DEPTH: usize = 4096;

/// What the files of an object give for its animation. The runtime keeps it up to date; it is not
/// saved.
#[derive(Clone, Debug)]
pub struct Skin {
    pub rig: Arc<Rig>,
    pub graph: Option<Arc<Graph>>,
    /// The model with the clips and what ties its joints to those of `rig`.
    pub source: Option<(Arc<Rig>, Arc<Retargeting>)>,
    /// Some file is missing, so nothing moves.
    pub is_broken: bool,
}

impl PartialEq for Skin {
    fn eq(&self, other: &Self) -> bool {
        let same_source = match (&self.source, &other.source) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.0, &b.0) && Arc::ptr_eq(&a.1, &b.1),
            (None, None) => true,
            _ => false,
        };
        let graphs = [self, other].map(|s| s.graph.as_ref().map(Arc::as_ptr));
        let is_same = Arc::ptr_eq(&self.rig, &other.rig) && self.is_broken == other.is_broken;
        is_same && same_source && graphs[0] == graphs[1]
    }
}

impl Skin {
    pub fn new(rig: Arc<Rig>) -> Self {
        Self {
            rig,
            graph: None,
            source: None,
            is_broken: false,
        }
    }

    /// The model that the clips are from.
    pub fn clips(&self) -> &Rig {
        self.source.as_ref().map_or(&self.rig, |s| &s.0)
    }
}

/// Shows a clip at a phase instead of what is played. Tools put it on an object; it is not saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub clip: String,
    pub phase: f32,
}

/// What a pose was made of.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    player: Player,
    skin: Skin,
    offset: Vec3,
    root: Option<Root>,
}

/// Memory of the animation of an object. No scene has it, but a saved game does.
#[derive(Debug, Default)]
pub struct AnimState {
    /// For a model without an `Animator`.
    phase: f32,
    /// The clip that plays and its name.
    playing: Option<(Option<usize>, String)>,
    /// Clips that the numbers above belong to.
    rig: Option<Arc<Rig>>,
    /// Pose of the clips, without what moves the object.
    pose: Pose,
    /// The one that a cut fade starts from, and how firmly each foot stood in it.
    frozen: Pose,
    frozen_feet: Vec<f32>,
    /// Pose of the model.
    target: Pose,
    scratch: Pose,
    globals: Vec<Affine>,
    moved: Moved,
    feet: Vec<FootLock>,
    firm: Vec<f32>,
    shown: Option<Shown>,
}

impl AnimState {
    /// Joints of the model, in its own space.
    pub fn globals(&self) -> &[Affine] {
        &self.globals
    }

    pub fn feet(&self) -> &[FootLock] {
        &self.feet
    }

    /// Whether the number of the clip belongs to this version of the file.
    fn knows(&self, clips: &Rig) -> bool {
        let rig = self.rig.as_deref();
        rig.is_some_and(|rig| std::ptr::eq(rig, clips))
    }

    /// Name of the clip that plays.
    pub fn clip(&self) -> Option<&str> {
        self.playing.as_ref().map(|p| &p.1[..])
    }
}

impl Pack for AnimState {
    fn pack(&self, to: &mut Packer) {
        // Everything else is worked out from these, the components and the files.
        let Self {
            phase,
            playing,
            rig: _,
            pose: _,
            frozen,
            frozen_feet,
            target: _,
            scratch: _,
            globals: _,
            moved: _,
            feet,
            firm,
            shown: _,
        } = self;
        (*phase, playing.clone()).pack(to);
        frozen.pack(to);
        frozen_feet.pack(to);
        feet.pack(to);
        firm.pack(to);
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        let (phase, playing) = from.read()?;
        Some(Self {
            phase,
            playing,
            frozen: from.read()?,
            frozen_feet: from.read()?,
            feet: from.read()?,
            firm: from.read()?,
            ..Self::default()
        })
    }
}

/// The character that an object is or hangs on.
fn body_of(world: &World, entity: Entity) -> Option<Entity> {
    let above = |e: &Entity| world.get::<Parent>(*e).map(|p| p.entity);
    let mut way = std::iter::successors(Some(entity), above).take(MAX_DEPTH);
    let body = way.find(|&e| world.has::<CharacterController>(e))?;
    (!world.has::<Inactive>(body)).then_some(body)
}

fn character(world: &World, entity: Entity) -> Option<&CharacterController> {
    world.get(body_of(world, entity)?)
}

impl Locomotion {
    /// The clip for how a character moves. A jump is seen in the step in which it begins.
    fn choose(&self, cc: Option<&CharacterController>) -> &str {
        let Some(cc) = cc else {
            return &self.idle;
        };
        let v = cc.velocity;
        let jumps = cc.jump_speed > 0.0 && v.y >= cc.jump_speed * 0.5;
        if cc.grounded && !jumps {
            let is_moving = Vec3::new(v.x, 0.0, v.z).length() > self.speed_threshold;
            return if is_moving { &self.moving } else { &self.idle };
        }
        if v.y > 0.0 {
            &self.rising
        } else {
            &self.falling
        }
    }
}

/// The clip and the fade that a component stands for.
struct Wish {
    clip: Option<usize>,
    fade: f32,
}

/// Components of an object, looked up once.
struct Parts<'a> {
    animator: Option<&'a Animator>,
    graph: Option<(&'a AnimationGraph, &'a Arc<Graph>)>,
}

impl<'a> Parts<'a> {
    fn of(world: &'a World, entity: Entity, skin: &'a Skin) -> Self {
        Self {
            animator: world.get(entity),
            graph: world.get(entity).zip(skin.graph.as_ref()),
        }
    }

    fn offset(&self) -> Vec3 {
        self.animator.map_or(Vec3::ZERO, |a| a.offset)
    }

    /// Number and name of the running state. One that is gone counts as the first.
    fn state(&self) -> Option<(usize, f32)> {
        let (own, graph) = self.graph?;
        let known = graph.state(&own.state);
        Some(known.map_or((graph.entry, 0.0), |i| (i, own.phase)))
    }

    /// What plays before the step.
    fn player(
        &self,
        world: &World,
        entity: Entity,
        state: &AnimState,
        clips: &Rig,
    ) -> Result<Player, String> {
        let now = if let Some(((_, graph), (i, phase))) = self.graph.zip(self.state()) {
            let state = &graph.states[i];
            Playing {
                clip: clips.clip(&state.clip)?,
                phase,
                once: state.once,
            }
        } else {
            let wanted = self.animator.map_or("", |a| &a.clip);
            Playing {
                clip: match &state.playing {
                    Some((clip, _)) if state.knows(clips) => *clip,
                    // The file has changed since the last step.
                    Some((_, name)) => clips.clip(name).or_else(|_| clips.clip(wanted))?,
                    None => clips.clip(wanted)?,
                },
                phase: self.animator.map_or(state.phase, |a| a.phase),
                once: self.animator.is_some_and(|a| a.once),
            }
        };
        let fade = world.get::<CrossFade>(entity).and_then(|fade| {
            let from = match &fade.from[..] {
                "" => None,
                name => Some(Playing {
                    clip: clips.clip(name).ok()?,
                    phase: fade.phase,
                    once: fade.once,
                }),
            };
            let is_known = from.is_some() || state.frozen.len() == clips.skeleton.joints.len();
            (is_known && fade.length > 0.0 && fade.check().is_ok()).then_some(Fade {
                from,
                left: fade.left,
                length: fade.length,
                smooth: fade.smooth,
            })
        });
        Ok(Player { now, fade })
    }

    fn wish(&self, world: &World, entity: Entity, clips: &Rig) -> Result<Option<Wish>, String> {
        let locomotion = world.get::<Locomotion>(entity);
        if self.graph.is_some() {
            return match locomotion {
                Some(_) => Err("a graph and a locomotion both choose the clip".into()),
                None => Ok(None),
            };
        }
        let Some(ways) = locomotion else {
            let own = self.animator.map(|a| (&a.clip[..], a.fade));
            let (name, fade) = own.unwrap_or_default();
            let clip = clips.clip(name)?;
            return Ok(Some(Wish { clip, fade }));
        };
        if self.animator.is_none() {
            return Err("a locomotion needs an animator".into());
        }
        let all = [&ways.idle, &ways.moving, &ways.rising, &ways.falling];
        all.into_iter()
            .try_for_each(|name| clips.clip(name).map(drop))?;
        Ok(Some(Wish {
            clip: clips.clip(ways.choose(character(world, entity)))?,
            fade: ways.fade,
        }))
    }

    /// Everything that the components may play.
    fn wanted(&self, world: &World, entity: Entity, clips: &Rig) -> Result<Vec<Playing>, String> {
        let names: Vec<&str> = match (self.graph, world.get::<Locomotion>(entity)) {
            (Some((_, graph)), _) => graph.states.iter().map(|s| &s.clip[..]).collect(),
            (_, Some(ways)) => [&ways.idle, &ways.moving, &ways.rising, &ways.falling]
                .map(|name| &name[..])
                .to_vec(),
            _ => vec![self.animator.map_or("", |a| &a.clip)],
        };
        let playing = |name: &str| {
            Ok(Playing {
                clip: clips.clip(name)?,
                ..Playing::default()
            })
        };
        names.into_iter().map(playing).collect()
    }

    /// The joint that moves the object. Nothing above it may move in a clip that plays.
    fn root(&self, skin: &Skin, player: &Player) -> Result<Option<Root>, String> {
        let Some(animator) = self.animator.filter(|a| !a.root_joint.is_empty()) else {
            return Ok(None);
        };
        let axes = [animator.root_x, animator.root_y, animator.root_z];
        if axes == [false; 3] && !animator.root_turn {
            return Ok(None);
        }
        let clips = skin.clips();
        let joint = clips.skeleton.find(&animator.root_joint)?;
        let playing = [Some(player.now), player.fade.and_then(|f| f.from)];
        let playing = playing.map(|p| p.and_then(|p| p.clip));
        let moves = |joint: usize| {
            let mut playing = playing.iter().flatten();
            playing.any(|&clip| clips.clips[clip].moves(joint))
        };
        let mut moving = clips.skeleton.above(joint).find(|&a| moves(a));
        let mut names = &clips.skeleton;
        if let Some((_, map)) = &skin.source {
            let target = map.target_of(joint);
            let (target, _) = target.ok_or("the root joint is not in the retarget map")?;
            if moving.is_none() {
                let mut above = skin.rig.skeleton.above(target);
                moving = above.find(|&a| map.source_of(a).is_some_and(moves));
                names = &skin.rig.skeleton;
            }
        }
        if let Some(above) = moving {
            let name = &names.joints[above].name;
            return Err(format!("joint `{name}` above the root joint moves"));
        }
        let up = root_frame(skin, joint).0;
        // Whatever turns the model that way is up for the object.
        let up = Vec3::new(up.rows[1][0], up.rows[1][1], up.rows[1][2]).normalize_or_zero();
        Ok(Some(Root {
            joint,
            axes,
            turn: animator.root_turn.then_some(up),
        }))
    }
}

/// From the space in which a joint of the clips moves to that of the model, with the number that
/// lengths are multiplied with besides.
fn root_frame(skin: &Skin, joint: usize) -> (Affine, f32) {
    let above = |rig: &Rig, joint: usize| {
        let skeleton = &rig.skeleton;
        let place = |frame: Affine, i: usize| skeleton.bind()[i].matrix() * frame;
        skeleton.above(joint).fold(Affine::IDENTITY, place)
    };
    let Some((_, map)) = &skin.source else {
        return (above(&skin.rig, joint), 1.0);
    };
    let Some((target, pair)) = map.target_of(joint) else {
        return (Affine::IDENTITY, 0.0);
    };
    let basis = Affine::from_trs(Vec3::ZERO, pair.translation_basis, Vec3::ONE);
    (above(&skin.rig, target) * basis, pair.translation_scale)
}

/// Makes the pose of the clips and from it that of the model.
fn show(state: &mut AnimState, shown: Shown) {
    let Shown {
        player, skin, root, ..
    } = &shown;
    let clips = skin.clips();
    let AnimState {
        pose,
        frozen,
        scratch,
        ..
    } = state;
    if skin.is_broken {
        clips.sample(None, 0.0, pose);
    } else {
        player.pose(clips, frozen, scratch, pose);
        if let Some(root) = root {
            root.hold(clips, pose);
        }
    }
    match &skin.source {
        Some((source, map)) if !skin.is_broken => {
            map.apply(
                &source.skeleton,
                pose,
                &skin.rig.skeleton,
                &mut state.target,
            );
        }
        None => state.target.clone_from(pose),
        _ => skin.rig.sample(None, 0.0, &mut state.target),
    }
    skin.rig.skeleton.globals(&state.target, &mut state.globals);
    state.shown = Some(shown);
}

/// Hands the pose to the renderer.
fn publish(world: &mut World, entity: Entity, skin: &Skin, state: &AnimState, offset: Vec3) {
    let offset = Affine::from_trs(offset, Quat::IDENTITY, Vec3::ONE);
    if !world.has::<Palette>(entity) {
        world.insert(entity, Palette::default());
    }
    if let Some(palette) = world.get_mut::<Palette>(entity) {
        skin.rig.palette(&state.globals, offset, &mut palette.0);
    }
}

/// Everything that a step does to an object. It is worked out before anything is changed.
struct Outcome {
    player: Player,
    /// What was on the screen, if the fade starts from that.
    cut: Option<Player>,
    moved: Moved,
    root: Option<(Root, Entity, Step)>,
    /// Entered state and the triggers that led there.
    entered: Option<(usize, Vec<String>)>,
}

fn work_out(
    world: &World,
    entity: Entity,
    skin: &Skin,
    state: &AnimState,
    dt: f32,
) -> Result<Outcome, String> {
    let clips = skin.clips();
    let parts = Parts::of(world, entity, skin);
    let mut player = parts.player(world, entity, state, clips)?;
    if let Some(animator) = parts.animator {
        animator.check()?;
    }
    let wish = parts.wish(world, entity, clips)?;
    if let Some(feet) = world.get::<FootPlacement>(entity) {
        check_feet(&feet.feet, &skin.rig.skeleton)?;
        for key in feet.feet.iter().flat_map(|f| &f.contacts) {
            clips.clip(&key.clip)?;
        }
    }
    let events = parts.animator.map_or(&[][..], |a| &a.events);
    events
        .iter()
        .try_for_each(|e| clips.clip(&e.clip).map(drop))?;

    let before = player;
    let (mut is_cut, mut entered) = (false, None);
    if let Some(wish) = &wish {
        if wish.clip != player.now.clip {
            let next = Playing {
                clip: wish.clip,
                phase: 0.0,
                ..player.now
            };
            is_cut = player.change(next, wish.fade, false);
        }
    } else if let Some(((own, graph), (at, phase))) = parts.graph.zip(parts.state()) {
        for state in &graph.states {
            clips.clip(&state.clip)?;
        }
        for value in &own.values {
            graph.check_value(&value.name, value.value)?;
        }
        let value = |name: &str| own.get(name);
        if let Some(way) = graph.choose(at, phase, player.fade.is_some(), &value) {
            let state = &graph.states[way.to];
            let next = Playing {
                clip: clips.clip(&state.clip)?,
                phase: match way.sync {
                    Sync::Restart => 0.0,
                    Sync::Preserve => phase,
                    Sync::At(phase) => phase,
                },
                once: state.once,
            };
            is_cut = player.change(next, way.duration, way.smooth);
            let mut triggers = Vec::new();
            way.condition.triggers(&mut triggers);
            let triggers = triggers.into_iter().map(String::from).collect();
            entered = Some((way.to, triggers));
        }
    }
    let speed = match (parts.graph, parts.animator) {
        (None, Some(animator)) => animator.speed,
        _ => 1.0,
    };
    let body = body_of(world, entity);
    let root = parts.root(skin, &player)?;
    let root = root.map(|root| match body {
        Some(body) => Ok((root, body)),
        None => Err("root motion needs a character".to_string()),
    });
    let root = root.transpose()?;
    let moved = player.run(clips, dt, speed);
    let root = root.map(|(root, body)| (root, body, root.motion(clips, &moved)));
    Ok(Outcome {
        player,
        cut: is_cut.then_some(before),
        moved,
        root,
        entered,
    })
}

/// Moves and turns the character the way the root joint went. The physics takes it there.
fn move_body(world: &mut World, entity: Entity, skin: &Skin, root: &(Root, Entity, Step), dt: f32) {
    let (root, body, step) = root;
    let Some(place) = world.get::<TransformComponent>(entity).copied() else {
        return;
    };
    let (frame, scale) = root_frame(skin, root.joint);
    let to_world = |v: Vec3| place.rotation.rotate_vec3(frame.vector(v) * place.scale) * scale;
    let units = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().zip(root.axes);
    let units = units.filter(|(_, on)| *on).map(|(unit, _)| to_world(unit));
    let (up, level): (Vec<_>, Vec<_>) = units.partition(|u| u.y.abs() > 0.5 * u.length());
    let velocity = to_world(step.by) / dt;
    if let Some(cc) = world.get_mut::<CharacterController>(*body) {
        if !level.is_empty() {
            (cc.velocity.x, cc.velocity.z) = (velocity.x, velocity.z);
        }
        if !up.is_empty() {
            cc.velocity.y = velocity.y - GRAVITY * dt;
        }
        cc.yaw += step.turn;
    }
    if step.turn != 0.0
        && let Some(place) = world.get_mut::<TransformComponent>(*body)
    {
        let turn = Quat::from_rotation_y(step.turn);
        place.rotation = (turn * place.rotation).normalize();
    }
}

fn step(
    world: &mut World,
    entity: Entity,
    skin: &Skin,
    state: &mut AnimState,
    dt: f32,
) -> Result<(), String> {
    let clips = skin.clips();
    follow_reload(world, entity, skin, state);
    let done = work_out(world, entity, skin, state, dt)?;
    let Outcome { player, moved, .. } = done;
    if let Some(before) = done.cut {
        let AnimState { pose, frozen, .. } = state;
        before.pose(clips, frozen, &mut state.scratch, pose);
        if let Some((root, ..)) = &done.root {
            root.hold(clips, pose);
        }
        frozen.clone_from(pose);
        state.frozen_feet.clone_from(&state.firm);
    }
    if let Some(root) = &done.root {
        move_body(world, entity, skin, root, dt);
    }
    let name = clips.clip_name(player.now.clip);
    if state
        .playing
        .as_ref()
        .is_none_or(|p| p.0 != player.now.clip)
    {
        state.playing = Some((player.now.clip, name.to_string()));
    }
    state.phase = player.now.phase;
    state.moved = moved;
    let is_chosen = world.has::<Locomotion>(entity);
    if let Some(animator) = world.get_mut::<Animator>(entity) {
        let events = animator.events.iter();
        let own = events.filter(|e| clips.clip(&e.clip) == Ok(player.now.clip));
        let own: Vec<_> = own.map(|e| (e.phase, &e.name[..])).collect();
        let mut fired = Vec::new();
        moved.now.events(&own, &mut fired);
        animator.fired = fired;
        if skin.graph.is_none() {
            animator.phase = player.now.phase;
            if is_chosen && animator.clip != name {
                animator.clip = name.to_string();
            }
        }
    }
    if let Some(graph) = &skin.graph
        && let Some(own) = world.get_mut::<AnimationGraph>(entity)
    {
        own.phase = player.now.phase;
        let (at, triggers) = done
            .entered
            .unwrap_or_else(|| (graph.state(&own.state).unwrap_or(graph.entry), Vec::new()));
        if own.state != graph.states[at].name {
            own.state = graph.states[at].name.clone();
        }
        for name in &triggers {
            own.set(name, 0.0);
        }
    }
    keep_fade(world, entity, clips, player.fade.as_ref());
    let animator = world.get::<Animator>(entity);
    let shown = Shown {
        player,
        skin: skin.clone(),
        offset: animator.map_or(Vec3::ZERO, |a| a.offset),
        root: done.root.map(|r| r.0),
    };
    show(state, shown);
    Ok(())
}

fn keep_fade(world: &mut World, entity: Entity, clips: &Rig, fade: Option<&Fade>) {
    let Some(fade) = fade else {
        if world.has::<CrossFade>(entity) {
            world.remove::<CrossFade>(entity);
        }
        return;
    };
    let from = fade.from.unwrap_or_default();
    let name = fade.from.map_or("", |from| clips.clip_name(from.clip));
    if !world.has::<CrossFade>(entity) {
        world.insert(entity, CrossFade::default());
    }
    if let Some(kept) = world.get_mut::<CrossFade>(entity) {
        if kept.from != name {
            kept.from = name.to_string();
        }
        (kept.phase, kept.once) = (from.phase, from.once);
        (kept.left, kept.length, kept.smooth) = (fade.left, fade.length, fade.smooth);
    }
}

/// After its file has changed the same clip goes on at its phase. If the animator fades, it fades
/// from the pose that the old version had.
fn follow_reload(world: &mut World, entity: Entity, skin: &Skin, state: &mut AnimState) {
    let source = skin.source.as_ref().map_or(&skin.rig, |s| &s.0);
    if state
        .rig
        .as_ref()
        .is_some_and(|rig| Arc::ptr_eq(rig, source))
    {
        return;
    }
    let old = state.rig.replace(source.clone());
    let Some(old) = old else {
        // Out of a saved game. The name counts, should the file have changed since.
        if let Some((clip, name)) = &state.playing
            && (clip.is_some_and(|c| c >= source.clips.len()) || source.clip_name(*clip) != name)
        {
            let clip = source.clip(name).ok();
            state.playing = clip.map(|clip| (clip, name.clone()));
        }
        return;
    };
    // The feet still ask what the last step was like.
    let last = old.clip_name(state.moved.now.clip);
    state.moved.now.clip = source.clip(last).unwrap_or_default();
    (state.moved.from, state.moved.faded) = (None, 0.0);
    let names = |rig: &Rig| {
        let joints = rig.skeleton.joints.iter();
        joints
            .map(|j| (j.name.clone(), j.parent))
            .collect::<Vec<_>>()
    };
    let is_alike = names(&old) == names(source);
    if !is_alike {
        state.frozen.clear();
    }
    let Some((clip, name)) = &mut state.playing else {
        return;
    };
    let Ok(now) = source.clip(name) else {
        // The clip is gone. What is wanted now starts like any other.
        (state.playing, state.phase) = (None, 0.0);
        if skin.graph.is_none()
            && let Some(animator) = world.get_mut::<Animator>(entity)
        {
            animator.phase = 0.0;
        }
        return;
    };
    *clip = now;
    let seconds = world.get::<Animator>(entity).map_or(0.0, |a| a.fade);
    if is_alike && seconds > 0.0 && skin.graph.is_none() && now.is_some() {
        state.frozen.clone_from(&state.pose);
        state.frozen_feet.clone_from(&state.firm);
        let fade = Fade {
            from: None,
            left: seconds,
            length: seconds,
            smooth: false,
        };
        keep_fade(world, entity, source, Some(&fade));
    }
}

/// Whether a component of an object is of no use without a skeleton.
pub fn wants_skeleton(world: &World, entity: Entity) -> bool {
    world.has::<Animator>(entity)
        || world.has::<AnimationGraph>(entity)
        || world.has::<Locomotion>(entity)
        || world.has::<FootPlacement>(entity)
}

fn animated(world: &World) -> Vec<Entity> {
    let all = world.iter::<Skin>().map(|(e, _)| e);
    all.filter(|&e| !world.has::<Inactive>(e)).collect()
}

fn named(world: &World, entity: Entity, problem: &str) -> String {
    match world.get::<Name>(entity) {
        Some(name) => format!("animation of `{}`: {problem}", name.value),
        None => format!("animation of object {}: {problem}", entity.index),
    }
}

/// Lets time pass for all animated objects and gives characters the speed that their clips want.
/// Belongs right before the physics. An object with a problem stays as it was; the problems are
/// returned.
pub fn animate(world: &mut World, dt: f32) -> Vec<String> {
    let mut problems = Vec::new();
    // Also those of objects that do not take part any more.
    let told = world
        .iter::<Animator>()
        .filter(|(_, a)| !a.fired.is_empty());
    for entity in told.map(|(e, _)| e).collect::<Vec<_>>() {
        if let Some(animator) = world.get_mut::<Animator>(entity) {
            animator.fired.clear();
        }
    }
    for entity in animated(world) {
        let Some(skin) = world.get::<Skin>(entity).filter(|s| !s.is_broken).cloned() else {
            continue;
        };
        if !world.has::<AnimState>(entity) {
            world.insert(entity, AnimState::default());
        }
        let Some(mut state) = world.get_mut::<AnimState>(entity).map(std::mem::take) else {
            continue;
        };
        if let Err(e) = step(world, entity, &skin, &mut state, dt) {
            problems.push(named(world, entity, &e));
            // Feet are not to swing once more for the last step.
            state.moved.rest();
            // They reach from the pose of the clip, and not from where they have reached already.
            if let Some(shown) = &state.shown {
                let skeleton = &shown.skin.rig.skeleton;
                if skeleton.joints.len() == state.target.len() {
                    skeleton.globals(&state.target, &mut state.globals);
                }
            }
        }
        if let Some(kept) = world.get_mut::<AnimState>(entity) {
            *kept = state;
        }
    }
    problems
}

/// Puts feet on the ground and makes the poses ready to be drawn. Belongs after the physics, when
/// everything is where it is seen.
pub fn plant_feet(world: &mut World, voxels: &VoxelWorld) -> Vec<String> {
    let mut problems = Vec::new();
    for entity in animated(world) {
        let Some(mut state) = world.get_mut::<AnimState>(entity).map(std::mem::take) else {
            continue;
        };
        if let Some(shown) = state.shown.take() {
            let feet = world.get::<FootPlacement>(entity);
            if let Some(feet) = feet.filter(|f| !shown.skin.is_broken && !f.feet.is_empty())
                && let Err(e) = plant(world, voxels, entity, feet, &shown, &mut state)
            {
                problems.push(named(world, entity, &e));
            }
            publish(world, entity, &shown.skin, &state, shown.offset);
            state.shown = Some(shown);
        }
        if let Some(kept) = world.get_mut::<AnimState>(entity) {
            *kept = state;
        }
    }
    problems
}

fn plant(
    world: &World,
    voxels: &VoxelWorld,
    entity: Entity,
    placement: &FootPlacement,
    shown: &Shown,
    state: &mut AnimState,
) -> Result<(), String> {
    let body = body_of(world, entity).ok_or("feet need a character")?;
    let skeleton = &shown.skin.rig.skeleton;
    // The step may have failed after its file had changed, and clocks count the clips of the new one.
    let clips = state.rig.clone();
    let clips = clips.as_deref().unwrap_or(shown.skin.clips());
    check_feet(&placement.feet, skeleton)?;
    let stance = Stance {
        world,
        voxels,
        skeleton,
        place: *world.get(entity).ok_or("feet need a place")?,
        offset: shown.offset,
        body,
        layers: Layers::of(world, body),
        grounded: world
            .get::<CharacterController>(body)
            .is_some_and(|c| c.grounded),
    };
    let count = placement.feet.len();
    state.feet.resize(count, FootLock::default());
    state.firm.resize(count, 1.0);
    state.frozen_feet.resize(count, 1.0);
    state.scratch.clone_from(&state.target);
    let weight = shown.player.fade.map(|f| f.weight());
    for (i, foot) in placement.feet.iter().enumerate() {
        let frozen = state.frozen_feet[i];
        let contact = contact(&foot.contacts, clips, &state.moved, weight, frozen);
        state.firm[i] = contact.0;
        let (pose, globals) = (&mut state.scratch, &mut state.globals);
        stance.place_foot(foot, &mut state.feet[i], contact, pose, globals)?;
    }
    Ok(())
}

/// Brings the poses of objects up to date that were changed without a step, as tools do.
pub fn refresh(world: &mut World) {
    for entity in animated(world) {
        let Some(skin) = world.get::<Skin>(entity).cloned() else {
            continue;
        };
        if !world.has::<AnimState>(entity) {
            world.insert(entity, AnimState::default());
        }
        let Some(mut state) = world.get_mut::<AnimState>(entity).map(std::mem::take) else {
            continue;
        };
        let parts = Parts::of(world, entity, &skin);
        let clips = skin.clips();
        let player = match world.get::<Preview>(entity) {
            Some(preview) => clips.clip(&preview.clip).map(|clip| Player {
                now: Playing {
                    clip,
                    phase: preview.phase,
                    once: true,
                },
                fade: None,
            }),
            None => parts.player(world, entity, &state, clips),
        };
        let player = player.unwrap_or_default();
        let shown = Shown {
            player,
            root: parts.root(&skin, &player).unwrap_or_default(),
            offset: parts.offset(),
            skin: skin.clone(),
        };
        if state.shown.as_ref() != Some(&shown) || !world.has::<Palette>(entity) {
            let offset = shown.offset;
            show(&mut state, shown);
            publish(world, entity, &skin, &state, offset);
        }
        if let Some(kept) = world.get_mut::<AnimState>(entity) {
            *kept = state;
        }
    }
}

/// What the components of an object name in its files and is not there, for checks before a game
/// is shipped.
pub fn check_object(world: &World, entity: Entity, skin: &Skin) -> Result<(), String> {
    work_out(world, entity, skin, &AnimState::default(), 0.0)?;
    let parts = Parts::of(world, entity, skin);
    for now in parts.wanted(world, entity, skin.clips())? {
        parts.root(skin, &Player { now, fade: None })?;
    }
    let feet = world.get::<FootPlacement>(entity);
    if feet.is_some_and(|f| !f.feet.is_empty()) && body_of(world, entity).is_none() {
        return Err("feet need a character".into());
    }
    let Some(retarget) = world.get::<Retarget>(entity) else {
        return Ok(());
    };
    let is_whole = skin.source.is_some() || retarget.source.is_empty();
    is_whole
        .then_some(())
        .ok_or_else(|| format!("no model `{}`", retarget.source))
}
