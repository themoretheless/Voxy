use crate::graph::MAX_FADE;
use v2_ecs::{Reflect, TypeRegistry};
use v2_math::Vec3;

const MAX_SPEED: f32 = 8.0;
const MAX_EVENTS: usize = 4096;
pub(crate) const MAX_FEET: usize = 8;

fn check_phase(phase: f32) -> Result<(), String> {
    let is_good = (0.0..=1.0).contains(&phase);
    is_good
        .then_some(())
        .ok_or_else(|| "a phase is from 0 to 1".into())
}

fn check_fade(seconds: f32) -> Result<(), String> {
    let is_good = (0.0..=MAX_FADE).contains(&seconds);
    is_good
        .then_some(())
        .ok_or_else(|| format!("a fade takes 0 to {MAX_FADE} s"))
}

/// Something that happens at a phase of a clip.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
pub struct ClipEvent {
    pub name: String,
    /// The first clip without a name.
    pub clip: String,
    pub phase: f32,
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "anim.animator",
    category = "Animation",
    persist,
    validate = Self::validate,
    doc = "Plays a clip of the model that the object is drawn with. A model with clips plays its first one also without this"
)]
pub struct Animator {
    #[reflect(doc = "Name of a clip. Empty is the first one, `none` the bind pose")]
    pub clip: String,
    #[reflect(range = 0.0..=8.0, speed = 0.02)]
    pub speed: f32,
    #[reflect(range = 0.0..=60.0, speed = 0.01, doc = "Seconds in which one clip turns into another")]
    pub fade: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.005, doc = "How far the clip is, from 0 to 1")]
    pub phase: f32,
    #[reflect(doc = "Stops at the end of the clip instead of starting over")]
    pub once: bool,
    #[reflect(
        speed = 0.01,
        doc = "Moves the model against the object, whose place is the middle of its collider"
    )]
    pub offset: Vec3,
    #[reflect(
        doc = "Joint whose way along the chosen axes moves the character instead of the model"
    )]
    pub root_joint: String,
    pub root_x: bool,
    pub root_y: bool,
    pub root_z: bool,
    #[reflect(doc = "Lets the turns of the root joint about the vertical axis turn the character")]
    pub root_turn: bool,
    pub events: Vec<ClipEvent>,
    #[reflect(read_only, skip_serialize, doc = "Events of the last step")]
    pub fired: Vec<String>,
}

impl Default for Animator {
    fn default() -> Self {
        Self {
            clip: String::new(),
            speed: 1.0,
            fade: 0.0,
            phase: 0.0,
            once: false,
            offset: Vec3::ZERO,
            root_joint: String::new(),
            root_x: false,
            root_y: false,
            root_z: false,
            root_turn: false,
            events: Vec::new(),
            fired: Vec::new(),
        }
    }
}

impl Animator {
    pub fn new(clip: impl Into<String>) -> Self {
        Self {
            clip: clip.into(),
            ..Self::default()
        }
    }

    /// What a game may have set to something that no clock can run with.
    pub(crate) fn check(&self) -> Result<(), String> {
        if !(0.0..=MAX_SPEED).contains(&self.speed) {
            return Err(format!("speed has to be from 0 to {MAX_SPEED}"));
        }
        check_fade(self.fade)?;
        check_phase(self.phase)?;
        if !self.offset.is_finite() {
            return Err("offset must be finite".into());
        }
        Ok(())
    }

    fn validate(&mut self) -> Result<(), String> {
        self.check()?;
        if self.events.len() > MAX_EVENTS {
            return Err(format!("more than {MAX_EVENTS} events"));
        }
        self.events.iter().try_for_each(|e| check_phase(e.phase))
    }
}

/// The clip that is fading away. It is there while the fade lasts.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "anim.cross_fade",
    category = "Animation",
    persist,
    validate = Self::validate,
    doc = "Running fade from one clip to another, kept by the engine"
)]
pub struct CrossFade {
    #[reflect(
        read_only,
        doc = "Clip that fades away. Empty when it is a pose that is not saved"
    )]
    pub from: String,
    #[reflect(read_only)]
    pub phase: f32,
    #[reflect(read_only)]
    pub once: bool,
    #[reflect(read_only, doc = "Seconds to the end")]
    pub left: f32,
    #[reflect(read_only)]
    pub length: f32,
    #[reflect(read_only)]
    pub smooth: bool,
}

impl CrossFade {
    fn validate(&mut self) -> Result<(), String> {
        self.check()
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        check_phase(self.phase)?;
        check_fade(self.length)?;
        if !(0.0..=self.length).contains(&self.left) {
            return Err("a fade cannot last longer than it is".into());
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
pub struct GraphValue {
    pub name: String,
    /// 1 is true, also for a trigger.
    pub value: f32,
}

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "anim.graph",
    category = "Animation",
    persist,
    validate = Self::validate,
    doc = "Chooses the clip by a state machine. It takes the place of clip, fade, phase, once and speed of the animator"
)]
pub struct AnimationGraph {
    #[reflect(doc = "Path of a .graph.json asset")]
    pub graph: String,
    #[reflect(doc = "What the conditions of the graph ask for. What is missing is 0")]
    pub values: Vec<GraphValue>,
    #[reflect(doc = "Running state. Empty is the one that the graph starts with")]
    pub state: String,
    #[reflect(range = 0.0..=1.0, speed = 0.005)]
    pub phase: f32,
}

impl AnimationGraph {
    fn validate(&mut self) -> Result<(), String> {
        check_phase(self.phase)?;
        let is_good = self.values.iter().all(|v| v.value.is_finite());
        is_good
            .then_some(())
            .ok_or_else(|| "values must be finite".into())
    }

    pub fn get(&self, name: &str) -> f32 {
        let found = self.values.iter().find(|v| v.name == name);
        found.map_or(0.0, |v| v.value)
    }

    /// Sets a value. The next step complains if the graph has none of this name and type.
    pub fn set(&mut self, name: &str, value: f32) {
        match self.values.iter_mut().find(|v| v.name == name) {
            Some(known) => known.value = value,
            None => self.values.push(GraphValue {
                name: name.into(),
                value,
            }),
        }
    }

    /// Stays set until a transition that waits for it is taken.
    pub fn trigger(&mut self, name: &str) {
        self.set(name, 1.0);
    }
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "anim.locomotion",
    category = "Animation",
    persist,
    validate = Self::validate,
    doc = "Sets clip and fade of the animator by how the character moves that the object is or hangs on"
)]
pub struct Locomotion {
    pub idle: String,
    pub moving: String,
    pub rising: String,
    pub falling: String,
    #[reflect(range = 0.0..=10.0, speed = 0.01, doc = "Horizontal speed in m/s above which it moves")]
    pub speed_threshold: f32,
    #[reflect(range = 0.0..=60.0, speed = 0.01, doc = "Seconds from one clip to another")]
    pub fade: f32,
}

impl Default for Locomotion {
    fn default() -> Self {
        Self {
            idle: String::new(),
            moving: String::new(),
            rising: String::new(),
            falling: String::new(),
            speed_threshold: 0.1,
            fade: 0.15,
        }
    }
}

impl Locomotion {
    fn validate(&mut self) -> Result<(), String> {
        check_fade(self.fade)?;
        let is_good = self.speed_threshold.is_finite() && self.speed_threshold >= 0.0;
        is_good
            .then_some(())
            .ok_or_else(|| "speed_threshold must be >= 0".into())
    }
}

/// How firmly a foot stands at a phase of a clip. Between two keys it changes smoothly; at 0 the
/// foot is in the air.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
pub struct ContactKey {
    /// The first clip without a name.
    pub clip: String,
    pub phase: f32,
    pub weight: f32,
}

/// A leg of two bones. Points and directions of the sole are in the space of the ankle joint, the
/// pole is in that of the model.
#[derive(Reflect, Clone, Debug, PartialEq)]
pub struct Foot {
    pub hip: String,
    pub knee: String,
    pub ankle: String,
    pub sole: Vec3,
    pub sole_up: Vec3,
    /// Point that the knee bends towards.
    pub pole: Vec3,
    /// 0 leaves the foot to the clip.
    pub weight: f32,
    /// Turns the sole to the ground instead of leaving it as the clip has it.
    pub align: bool,
    /// How far above and below the sole ground is looked for, in metres.
    pub probe_lift: f32,
    pub probe_drop: f32,
    /// Distance to the ground at which the foot takes hold, and the one at which it lets go.
    pub plant_distance: f32,
    pub release_distance: f32,
    /// How level the ground has to be, 1 being flat.
    pub min_up_dot: f32,
    /// A clip without any stands on this foot all the time.
    pub contacts: Vec<ContactKey>,
}

impl Default for Foot {
    fn default() -> Self {
        Self {
            hip: String::new(),
            knee: String::new(),
            ankle: String::new(),
            sole: Vec3::ZERO,
            sole_up: Vec3::Y,
            pole: Vec3::Z,
            weight: 1.0,
            align: true,
            probe_lift: 0.2,
            probe_drop: 0.3,
            plant_distance: 0.08,
            release_distance: 0.35,
            min_up_dot: 0.7,
            contacts: Vec::new(),
        }
    }
}

impl Foot {
    fn validate(&mut self) -> Result<(), String> {
        let ways = [self.probe_lift, self.probe_drop, self.plant_distance];
        if ways.iter().any(|d| !d.is_finite() || *d < 0.0)
            || self.probe_lift + self.probe_drop <= 0.0
        {
            return Err("distances of a foot must be >= 0".into());
        }
        if !self.release_distance.is_finite() || self.release_distance < self.plant_distance {
            return Err("release_distance must not be below plant_distance".into());
        }
        if !(0.0..=1.0).contains(&self.min_up_dot) || !(0.0..=1.0).contains(&self.weight) {
            return Err("min_up_dot and weight of a foot are from 0 to 1".into());
        }
        let points = [self.sole, self.sole_up, self.pole];
        let up = self.sole_up.normalize_or_zero();
        if !points.iter().all(|p| p.is_finite()) || up == Vec3::ZERO {
            return Err("sole, sole_up and pole must be finite and sole_up not zero".into());
        }
        self.sole_up = up;
        for (i, key) in self.contacts.iter().enumerate() {
            check_phase(key.phase)?;
            if !(0.0..=1.0).contains(&key.weight) {
                return Err("the weight of a contact is from 0 to 1".into());
            }
            let of_clip = |k: &&ContactKey| k.clip == key.clip;
            let before = self.contacts[..i].iter().rfind(of_clip);
            let after = self.contacts[i + 1..].iter().find(of_clip);
            let is_good = match (before, after) {
                (None, Some(_)) => key.phase == 0.0,
                (Some(before), Some(_)) => before.phase < key.phase,
                (Some(before), None) => before.phase < key.phase && key.phase == 1.0,
                (None, None) => false,
            };
            if !is_good {
                let clip = &key.clip;
                return Err(format!(
                    "contacts of `{clip}` have to go up from phase 0 to 1"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "anim.feet",
    category = "Animation",
    persist,
    validate = Self::validate,
    doc = "Keeps the feet of a character where they stand and turns them to the ground"
)]
pub struct FootPlacement {
    pub feet: Vec<Foot>,
}

impl FootPlacement {
    fn validate(&mut self) -> Result<(), String> {
        if self.feet.len() > MAX_FEET {
            return Err(format!("more than {MAX_FEET} feet"));
        }
        self.feet.iter_mut().try_for_each(Foot::validate)
    }
}

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "anim.retarget",
    category = "Animation",
    persist,
    doc = "Plays the clips of another model. Clips, events and the root joint are those of the other one, feet those of this one"
)]
pub struct Retarget {
    #[reflect(doc = "Path of the model with the clips")]
    pub source: String,
    #[reflect(doc = "Path of a .retarget.json asset with the joints that belong together")]
    pub map: String,
}

pub fn register_animation_types(types: &mut TypeRegistry) {
    types.register::<Animator>();
    types.register::<CrossFade>();
    types.register::<AnimationGraph>();
    types.register::<Locomotion>();
    types.register::<FootPlacement>();
    types.register::<Retarget>();
}
