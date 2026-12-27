//! Self-written skeletal animation: clips, cross-fades, state machines, root motion, two-bone IK,
//! feet that stay where they stand, and clips of one skeleton on another.

mod clip;
mod components;
mod feet;
mod graph;
mod ik;
mod player;
mod retarget;
mod rig;
mod skeleton;
mod systems;

pub use clip::Clip;
pub use components::{
    AnimationGraph, Animator, ClipEvent, ContactKey, CrossFade, Foot, FootPlacement, GraphValue,
    Locomotion, Retarget, register_animation_types,
};
pub use feet::FootLock;
pub use graph::{Condition, Graph, MAX_GRAPH_BYTES, State, Sync, Transition, ValueType};
pub use ik::{Reach, check_chain, solve_two_bone};
pub use player::{Fade, Moved, Player, Playing, Root, Step, Way};
pub use retarget::{JointPair, RetargetMap, Retargeting};
pub use rig::{NO_CLIP, Rig};
pub use skeleton::{Joint, MAX_JOINTS, Pose, Skeleton, Trs, blend};
pub use systems::{
    AnimState, Preview, Skin, animate, check_object, plant_feet, refresh, wants_skeleton,
};
