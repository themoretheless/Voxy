//! A small person made of tubes, with a skeleton and a handful of clips. The feet of the walk move
//! back exactly as fast as `WALK_SPEED`, so that they do not slide.

use std::f32::consts::TAU;
use std::fmt::Write;
use std::sync::OnceLock;
use v2_math::{Quat, Vec3};

pub const FIGURE: &str = "models/figure.glb";
/// Metres per second at which the walk was made.
pub const WALK_SPEED: f32 = 1.1;
/// From the ankle down to the ground.
pub const SOLE: f32 = 0.08;
/// Share of a cycle in which a foot stands.
pub const STANCE: f32 = 0.6;

const WALK_SECONDS: f32 = 0.95;
/// Each half of a leg.
const LEG: f32 = 0.42;
const HIPS: f32 = 0.95;
const KEYS: usize = 25;

/// Name, joint above and place in it. Everything hangs straight down at rest.
const JOINTS: [(&str, usize, [f32; 3]); 14] = [
    ("hips", usize::MAX, [0.0, HIPS, 0.0]),
    ("spine", 0, [0.0, 0.12, 0.0]),
    ("chest", 1, [0.0, 0.2, 0.0]),
    ("head", 2, [0.0, 0.25, 0.0]),
    ("upper_arm_l", 2, [0.2, 0.16, 0.0]),
    ("fore_arm_l", 4, [0.0, -0.27, 0.0]),
    ("upper_arm_r", 2, [-0.2, 0.16, 0.0]),
    ("fore_arm_r", 6, [0.0, -0.27, 0.0]),
    ("thigh_l", 0, [0.1, HIPS_TO_LEG, 0.0]),
    ("shin_l", 8, [0.0, -LEG, 0.0]),
    ("foot_l", 9, [0.0, -LEG, 0.0]),
    ("thigh_r", 0, [-0.1, HIPS_TO_LEG, 0.0]),
    ("shin_r", 11, [0.0, -LEG, 0.0]),
    ("foot_r", 12, [0.0, -LEG, 0.0]),
];
const HIPS_TO_LEG: f32 = SOLE + 2.0 * LEG - HIPS;
const HEAD: usize = 3;
/// Each has its lower part right after it.
const ARM_L: usize = 4;
const ARM_R: usize = 6;
const LEG_L: usize = 8;
const LEG_R: usize = 11;

const SHIRT: [f32; 3] = [0.05, 0.27, 0.24];
const SKIN: [f32; 3] = [0.62, 0.36, 0.22];
const TROUSERS: [f32; 3] = [0.07, 0.09, 0.2];
const SHOES: [f32; 3] = [0.09, 0.05, 0.03];
const HAIR: [f32; 3] = [0.08, 0.04, 0.02];

fn rest(joint: usize) -> Vec3 {
    let (_, above, [x, y, z]) = JOINTS[joint];
    let above = if above == usize::MAX {
        Vec3::ZERO
    } else {
        rest(above)
    };
    above + Vec3::new(x, y, z)
}

/// An ellipse around a tube, and what it hangs on: a joint and the share of the one above it.
struct Ring {
    center: Vec3,
    size: [f32; 2],
    joint: usize,
    above: f32,
    color: [f32; 3],
}

#[derive(Default)]
struct Skin {
    positions: Vec<f32>,
    normals: Vec<f32>,
    colors: Vec<f32>,
    joints: Vec<u8>,
    weights: Vec<f32>,
    indices: Vec<u16>,
}

impl Skin {
    /// Rings from the top down, closed at both ends.
    fn tube(&mut self, rings: &[Ring]) {
        const SIDES: usize = 12;
        let base = self.joints.len() / 4;
        for (i, ring) in rings.iter().enumerate() {
            let (up, down) = (
                &rings[i.saturating_sub(1)],
                &rings[(i + 1).min(rings.len() - 1)],
            );
            let height = (up.center.y - down.center.y).max(1e-3);
            let slope = |k: usize| (down.size[k] - up.size[k]) / height;
            for side in 0..SIDES {
                let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
                let [w, d] = ring.size;
                let at = ring.center + Vec3::new(w * sin, 0.0, d * cos);
                let lean = slope(0) * sin * sin + slope(1) * cos * cos;
                let normal = Vec3::new(sin / w, lean / w.max(d), cos / d).normalize();
                self.positions.extend(at.to_array());
                self.normals.extend(normal.to_array());
                self.colors.extend(ring.color);
                let above = JOINTS[ring.joint].1;
                let above = if ring.above > 0.0 { above as u8 } else { 0 };
                self.joints.extend([ring.joint as u8, above, 0, 0]);
                self.weights
                    .extend([1.0 - ring.above, ring.above, 0.0, 0.0]);
            }
        }
        let corner = |ring: usize, side: usize| (base + ring * SIDES + side % SIDES) as u16;
        for ring in 1..rings.len() {
            for side in 0..SIDES {
                let [a, b] = [side, side + 1].map(|s| corner(ring - 1, s));
                let [c, d] = [side, side + 1].map(|s| corner(ring, s));
                self.indices.extend([a, c, b, b, c, d]);
            }
        }
        for side in 1..SIDES - 1 {
            let last = rings.len() - 1;
            self.indices
                .extend([corner(0, 0), corner(0, side), corner(0, side + 1)]);
            self.indices
                .extend([corner(last, 0), corner(last, side + 1), corner(last, side)]);
        }
    }
}

fn body() -> Skin {
    let mut skin = Skin::default();
    let ring = |joint: usize, y: f32, z: f32, size, above, color| Ring {
        center: rest(joint) + Vec3::new(0.0, y, z),
        size,
        joint,
        above,
        color,
    };
    skin.tube(&[
        ring(2, 0.24, 0.0, [0.055, 0.055], 0.0, SKIN),
        ring(2, 0.2, 0.0, [0.09, 0.075], 0.0, SHIRT),
        ring(2, 0.16, 0.0, [0.17, 0.095], 0.0, SHIRT),
        ring(2, 0.06, 0.0, [0.175, 0.115], 0.0, SHIRT),
        ring(2, -0.05, 0.0, [0.15, 0.105], 0.5, SHIRT),
        ring(1, 0.05, 0.0, [0.135, 0.095], 0.1, SHIRT),
        ring(1, -0.04, 0.0, [0.145, 0.1], 0.6, SHIRT),
        ring(0, 0.03, 0.0, [0.155, 0.105], 0.0, TROUSERS),
        ring(0, -0.05, 0.0, [0.16, 0.11], 0.0, TROUSERS),
        ring(0, -0.11, 0.0, [0.1, 0.08], 0.0, TROUSERS),
    ]);
    skin.tube(&[
        ring(HEAD, 0.27, -0.01, [0.03, 0.03], 0.0, HAIR),
        ring(HEAD, 0.25, -0.01, [0.075, 0.08], 0.0, HAIR),
        ring(HEAD, 0.19, -0.01, [0.105, 0.115], 0.0, HAIR),
        ring(HEAD, 0.155, 0.005, [0.105, 0.115], 0.0, SKIN),
        ring(HEAD, 0.08, 0.01, [0.095, 0.105], 0.0, SKIN),
        ring(HEAD, 0.02, 0.015, [0.06, 0.07], 0.0, SKIN),
        ring(HEAD, -0.04, 0.0, [0.05, 0.05], 0.3, SKIN),
    ]);
    // A nose tells where it looks.
    skin.tube(&[
        ring(HEAD, 0.13, 0.118, [0.008, 0.01], 0.0, SKIN),
        ring(HEAD, 0.09, 0.125, [0.018, 0.022], 0.0, SKIN),
        ring(HEAD, 0.075, 0.115, [0.012, 0.012], 0.0, SKIN),
    ]);
    for arm in [ARM_L, ARM_R] {
        skin.tube(&[
            ring(arm, 0.05, 0.0, [0.03, 0.035], 0.4, SHIRT),
            ring(arm, 0.02, 0.0, [0.055, 0.055], 0.2, SHIRT),
            ring(arm, -0.1, 0.0, [0.05, 0.05], 0.0, SHIRT),
            ring(arm, -0.16, 0.0, [0.048, 0.048], 0.0, SHIRT),
            ring(arm, -0.17, 0.0, [0.04, 0.04], 0.0, SKIN),
            ring(arm + 1, 0.05, 0.0, [0.038, 0.038], 0.85, SKIN),
            ring(arm + 1, 0.0, 0.0, [0.038, 0.038], 0.5, SKIN),
            ring(arm + 1, -0.05, 0.0, [0.036, 0.036], 0.15, SKIN),
            ring(arm + 1, -0.22, 0.0, [0.027, 0.03], 0.0, SKIN),
            ring(arm + 1, -0.28, 0.01, [0.03, 0.045], 0.0, SKIN),
            ring(arm + 1, -0.36, 0.015, [0.018, 0.03], 0.0, SKIN),
        ]);
    }
    for leg in [LEG_L, LEG_R] {
        skin.tube(&[
            ring(leg, 0.04, 0.0, [0.06, 0.07], 0.5, TROUSERS),
            ring(leg, -0.03, 0.0, [0.085, 0.095], 0.2, TROUSERS),
            ring(leg, -0.2, 0.0, [0.075, 0.082], 0.0, TROUSERS),
            ring(leg + 1, 0.07, 0.0, [0.062, 0.066], 0.85, TROUSERS),
            ring(leg + 1, 0.0, 0.0, [0.058, 0.062], 0.5, TROUSERS),
            ring(leg + 1, -0.07, -0.005, [0.056, 0.062], 0.15, TROUSERS),
            ring(leg + 1, -0.2, -0.01, [0.05, 0.056], 0.0, TROUSERS),
            ring(leg + 2, 0.03, 0.0, [0.043, 0.05], 0.5, TROUSERS),
        ]);
        skin.tube(&[
            ring(leg + 2, 0.045, 0.0, [0.036, 0.042], 0.3, SHOES),
            ring(leg + 2, 0.0, 0.02, [0.046, 0.075], 0.0, SHOES),
            ring(leg + 2, -0.04, 0.05, [0.052, 0.12], 0.0, SHOES),
            ring(leg + 2, -SOLE, 0.05, [0.05, 0.125], 0.0, SHOES),
        ]);
    }
    skin
}

/// Place of the hips and turns of all joints.
struct Pose {
    hips: Vec3,
    turns: [Quat; JOINTS.len()],
}

impl Pose {
    /// `drop` is how much lower the hips are than at rest.
    fn new(drop: f32) -> Self {
        Self {
            hips: Vec3::new(0.0, HIPS - drop, 0.0),
            turns: [Quat::IDENTITY; JOINTS.len()],
        }
    }

    /// Bends a leg so that its sole is `ahead` of the hips and `high` above the ground.
    fn step(&mut self, leg: usize, ahead: f32, high: f32, pitch: f32) {
        let down = self.hips.y + HIPS_TO_LEG - SOLE - high;
        let away = (down * down + ahead * ahead).sqrt().min(2.0 * LEG * 0.999);
        let bend = (away / (2.0 * LEG)).acos();
        let thigh = -ahead.atan2(down) - bend;
        self.turns[leg] = Quat::from_rotation_x(thigh);
        self.turns[leg + 1] = Quat::from_rotation_x(2.0 * bend);
        self.turns[leg + 2] = Quat::from_rotation_x(pitch - thigh - 2.0 * bend);
    }

    /// Swings an arm to the front, away from the body and bends its elbow.
    fn arm(&mut self, arm: usize, front: f32, out: f32, elbow: f32) {
        let out = if arm == ARM_L { out } else { -out };
        self.turns[arm] = Quat::from_rotation_x(-front) * Quat::from_rotation_z(out);
        self.turns[arm + 1] = Quat::from_rotation_x(-elbow);
    }
}

fn wave(phase: f32) -> f32 {
    (phase * TAU).sin()
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn stand(phase: f32) -> Pose {
    let mut pose = Pose::new(0.012 + 0.004 * wave(phase));
    pose.turns[1] = Quat::from_rotation_x(0.02 + 0.012 * wave(phase));
    pose.turns[2] = Quat::from_rotation_x(-0.02 + 0.015 * wave(phase + 0.1));
    pose.turns[HEAD] = Quat::from_euler_yxz(0.12 * wave(phase), 0.0, 0.0);
    for (arm, leg) in [(ARM_L, LEG_L), (ARM_R, LEG_R)] {
        pose.arm(arm, 0.03 * wave(phase + 0.2), 0.12, 0.18);
        pose.step(leg, 0.0, 0.0, 0.0);
    }
    pose
}

fn walk(phase: f32) -> Pose {
    let reach = WALK_SPEED * WALK_SECONDS * STANCE * 0.5;
    // The hips are lowest when both feet are on the ground.
    let mut pose = Pose::new(0.043 + 0.025 * wave(2.0 * phase + 0.15));
    pose.turns[1] = Quat::from_euler_yxz(0.06 * wave(phase + 0.2), 0.05, 0.0);
    pose.turns[2] = Quat::from_euler_yxz(0.1 * wave(phase + 0.2), 0.0, 0.0);
    pose.turns[HEAD] = Quat::from_euler_yxz(-0.14 * wave(phase + 0.2), -0.04, 0.0);
    for (leg, arm, shift) in [(LEG_L, ARM_R, 0.0), (LEG_R, ARM_L, 0.5)] {
        let own = (phase + shift).fract();
        let ahead = if own < STANCE {
            let ahead = reach * (1.0 - 2.0 * own / STANCE);
            pose.step(leg, ahead, 0.0, 0.0);
            ahead
        } else {
            let t = (own - STANCE) / (1.0 - STANCE);
            let ahead = reach * (2.0 * smooth(t) - 1.0);
            let high = 0.1 * (t * TAU * 0.5).sin();
            pose.step(leg, ahead, high, 0.45 * (1.0 - t) * wave(t * 0.5));
            ahead
        };
        // Arms go with the leg of the other side.
        pose.arm(arm, 1.3 * ahead, 0.1, 0.35 + 0.5 * ahead.max(0.0));
    }
    pose
}

fn rise(phase: f32) -> Pose {
    let mut pose = Pose::new(0.02);
    pose.turns[1] = Quat::from_rotation_x(0.08);
    for (arm, leg, side) in [(ARM_L, LEG_L, 1.0), (ARM_R, LEG_R, -1.0)] {
        pose.arm(arm, 1.4 + 0.1 * wave(phase), 0.35, 0.5);
        pose.step(leg, 0.12 * side, 0.12 - 0.06 * side, 0.5);
    }
    pose
}

fn fall(phase: f32) -> Pose {
    let mut pose = Pose::new(0.02);
    pose.turns[1] = Quat::from_rotation_x(0.12);
    for (arm, leg, side) in [(ARM_L, LEG_L, 1.0), (ARM_R, LEG_R, -1.0)] {
        pose.arm(arm, 0.3 + 0.12 * wave(phase + 0.25 * side), 1.1, 0.3);
        pose.step(leg, 0.1 * side, 0.14 + 0.03 * side, 0.25);
    }
    pose
}

/// Raises the left hand, waves three times and takes it down again.
fn greet(phase: f32) -> Pose {
    let mut pose = stand(phase);
    let up = smooth((phase / 0.2).min((1.0 - phase) / 0.2).clamp(0.0, 1.0));
    let still = pose.turns;
    pose.arm(ARM_L, 0.0, 2.5, 0.0);
    pose.turns[ARM_L + 1] = Quat::from_rotation_z(0.35 + 0.45 * wave(phase * 4.0));
    for joint in [ARM_L, ARM_L + 1] {
        pose.turns[joint] = still[joint].slerp(pose.turns[joint], up);
    }
    pose
}

type Clip = (&'static str, f32, fn(f32) -> Pose);
const CLIPS: [Clip; 5] = [
    ("idle", 3.0, stand),
    ("walk", WALK_SECONDS, walk),
    ("rise", 0.6, rise),
    ("fall", 0.6, fall),
    ("greet", 2.4, greet),
];

/// Numbers and what they mean, one after the other in the binary part of the file.
#[derive(Default)]
struct Data {
    bytes: Vec<u8>,
    views: String,
    accessors: String,
    count: usize,
}

impl Data {
    fn add(&mut self, bytes: impl Iterator<Item = u8>, count: usize, what: &str) -> usize {
        let at = self.bytes.len();
        self.bytes.extend(bytes);
        let (size, i) = (self.bytes.len() - at, self.count);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        let comma = if i == 0 { "" } else { "," };
        let _ = write!(
            self.views,
            r#"{comma}{{"buffer":0,"byteOffset":{at},"byteLength":{size}}}"#
        );
        let _ = write!(
            self.accessors,
            r#"{comma}{{"bufferView":{i},"count":{count},{what}}}"#
        );
        self.count += 1;
        i
    }

    fn floats(&mut self, values: &[f32], kind: &str, more: &str) -> usize {
        let wide = match kind {
            "SCALAR" => 1,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        let what = format!(r#""componentType":5126,"type":"{kind}"{more}"#);
        let bytes = values.iter().flat_map(|v| v.to_le_bytes());
        self.add(bytes, values.len() / wide, &what)
    }
}

fn build() -> Vec<u8> {
    let (mut data, skin) = (Data::default(), body());
    let vertices = skin.joints.len() / 4;
    let points = || {
        skin.positions
            .chunks_exact(3)
            .map(|p| Vec3::new(p[0], p[1], p[2]))
    };
    let low = points().reduce(Vec3::min).unwrap_or_default().to_array();
    let high = points().reduce(Vec3::max).unwrap_or_default().to_array();
    let edges = format!(r#","min":{low:?},"max":{high:?}"#);
    let position = data.floats(&skin.positions, "VEC3", &edges);
    let normal = data.floats(&skin.normals, "VEC3", "");
    let color = data.floats(&skin.colors, "VEC3", "");
    let weights = data.floats(&skin.weights, "VEC4", "");
    let what = r#""componentType":5121,"type":"VEC4""#;
    let joints = data.add(skin.joints.iter().copied(), vertices, what);
    let what = r#""componentType":5123,"type":"SCALAR""#;
    let corners = skin.indices.iter().flat_map(|i| i.to_le_bytes());
    let indices = data.add(corners, skin.indices.len(), what);
    // Nothing is turned at rest, so the way back is only a shift.
    let binds = (0..JOINTS.len()).flat_map(|joint| {
        let p = rest(joint);
        let shift = [-p.x, -p.y, -p.z, 1.0];
        let turn = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        turn.into_iter().chain(shift)
    });
    let binds = data.floats(&binds.collect::<Vec<_>>(), "MAT4", "");

    let mut clips = Vec::new();
    for (name, seconds, pose) in CLIPS {
        let phases = (0..KEYS).map(|i| i as f32 / (KEYS - 1) as f32);
        let poses: Vec<_> = phases.clone().map(pose).collect();
        let times: Vec<_> = phases.map(|p| p * seconds).collect();
        let edges = format!(r#","min":[0],"max":[{seconds}]"#);
        let times = data.floats(&times, "SCALAR", &edges);
        let (mut samplers, mut channels) = (Vec::new(), Vec::new());
        let mut channel = |joint: usize, path: &str, output: usize| {
            samplers.push(format!(r#"{{"input":{times},"output":{output}}}"#));
            channels.push(format!(
                r#"{{"sampler":{},"target":{{"node":{joint},"path":"{path}"}}}}"#,
                channels.len()
            ));
        };
        let hips: Vec<_> = poses.iter().flat_map(|p| p.hips.to_array()).collect();
        channel(0, "translation", data.floats(&hips, "VEC3", ""));
        for joint in 0..JOINTS.len() {
            let turns: Vec<_> = poses
                .iter()
                .flat_map(|p| p.turns[joint].to_array())
                .collect();
            channel(joint, "rotation", data.floats(&turns, "VEC4", ""));
        }
        clips.push(format!(
            r#"{{"name":"{name}","samplers":[{}],"channels":[{}]}}"#,
            samplers.join(","),
            channels.join(",")
        ));
    }

    let node = |(joint, (name, _, at)): (usize, &(&str, usize, [f32; 3]))| {
        let below = (0..JOINTS.len()).filter(|&j| JOINTS[j].1 == joint);
        let below: Vec<_> = below.map(|j| j.to_string()).collect();
        let below = match below.is_empty() {
            true => String::new(),
            false => format!(r#","children":[{}]"#, below.join(",")),
        };
        format!(r#"{{"name":"{name}","translation":{at:?}{below}}}"#)
    };
    let mut nodes: Vec<_> = JOINTS.iter().enumerate().map(node).collect();
    nodes.push(r#"{"name":"figure","mesh":0,"skin":0}"#.into());
    let all: Vec<_> = (0..JOINTS.len()).map(|j| j.to_string()).collect();
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0,{}]}}],"nodes":[{}],"skins":[{{"joints":[{}],"inverseBindMatrices":{binds}}}],"materials":[{{"pbrMetallicRoughness":{{"metallicFactor":0,"roughnessFactor":0.75}}}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":{position},"NORMAL":{normal},"COLOR_0":{color},"JOINTS_0":{joints},"WEIGHTS_0":{weights}}},"indices":{indices},"material":0}}]}}],"animations":[{}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{}],"accessors":[{}]}}"#,
        JOINTS.len(),
        nodes.join(","),
        all.join(","),
        clips.join(","),
        data.bytes.len(),
        data.views,
        data.accessors
    );
    while !json.len().is_multiple_of(4) {
        json.push(' ');
    }
    let word = |n: usize| (n as u32).to_le_bytes();
    let size = 28 + json.len() + data.bytes.len();
    let mut out = Vec::with_capacity(size);
    out.extend(b"glTF");
    [2, size, json.len()]
        .iter()
        .for_each(|&n| out.extend(word(n)));
    out.extend(b"JSON");
    out.extend(json.as_bytes());
    out.extend(word(data.bytes.len()));
    out.extend(b"BIN\0");
    out.extend(&data.bytes);
    out
}

/// The figure as a `.glb` file.
pub fn figure() -> Vec<u8> {
    static FILE: OnceLock<Vec<u8>> = OnceLock::new();
    FILE.get_or_init(build).clone()
}
