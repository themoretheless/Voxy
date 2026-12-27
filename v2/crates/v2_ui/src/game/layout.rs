//! From shares of a parent to pixels on the screen.
use super::components::*;
use v2_ecs::{Entity, Inactive, Parent, World};

/// Objects between two elements that are looked through before the search ends.
const MAX_CLIMB: usize = 256;
/// Smallest side that a layout leaves to an element.
const MIN_SHARE: f32 = 0.01;
const MAX_SHARE: f32 = 2.0;

/// Left, top, width and height.
pub type Area = [f32; 4];

pub fn contains([x, y, w, h]: Area, [px, py]: [f32; 2]) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

/// What two areas have in common; without anything its width or height is 0.
pub(super) fn overlap(a: Area, b: Area) -> Area {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    let right = (a[0] + a[2]).min(b[0] + b[2]);
    let bottom = (a[1] + a[3]).min(b[1] + b[3]);
    [x, y, (right - x).max(0.0), (bottom - y).max(0.0)]
}

/// An element that is on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedElement {
    pub entity: Entity,
    pub rect: Area,
    /// The part of `rect` that is not cut off.
    pub clip: Area,
    /// Neither it nor an element above it is off.
    pub enabled: bool,
}

/// All elements of a world for one size of the view, the ones at the back first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiFrame {
    pub view: [f32; 2],
    pub elements: Vec<PlacedElement>,
}

impl UiFrame {
    pub fn get(&self, entity: Entity) -> Option<&PlacedElement> {
        self.elements.iter().find(|e| e.entity == entity)
    }

    /// The front element under a point, also when it is disabled.
    pub fn at(&self, world: &World, point: [f32; 2]) -> Option<&PlacedElement> {
        let mut front = self.elements.iter().rev();
        front.find(|e| contains(e.clip, point) && is_solid(world, e.entity))
    }
}

/// Whether there is anything to see or to hit. A mere frame around others is not.
fn is_solid(world: &World, entity: Entity) -> bool {
    let element = world.get::<UiElement>(entity);
    element.is_some_and(|e| e.color.a > 0.0 || !e.action.is_empty())
        || world.has::<UiControl>(entity)
        || world.has::<UiOption>(entity)
        || world.has::<UiText>(entity)
}

struct Node {
    entity: Entity,
    parent: Option<usize>,
    children: Vec<usize>,
    /// Shares of the parent: x, y, w, h.
    share: Area,
    layer: i32,
    enabled: bool,
}

/// The closest element above an object.
pub fn element_above(world: &World, entity: Entity) -> Option<Entity> {
    let mut at = entity;
    for _ in 0..MAX_CLIMB {
        at = world.get::<Parent>(at)?.entity;
        if world.has::<UiElement>(at) {
            return Some(at);
        }
    }
    None
}

/// The options of a list or tab bar are next to it in the tree.
fn control_above(world: &World, entity: Entity) -> Option<(Entity, UiControl)> {
    let above = element_above(world, entity)?;
    let control = world.get::<UiControl>(above).filter(|c| c.has_options())?;
    Some((above, *control))
}

/// The list or tab bar of an option.
pub(super) fn chooser(world: &World, option: Entity) -> Option<(Entity, UiControl)> {
    world.get::<UiOption>(option).filter(|o| !o.page)?;
    control_above(world, option)
}

/// Finds the place of every element. Objects that are switched off, closed lists and pages that
/// are not chosen have none.
pub fn lay_out(world: &World, view: [f32; 2]) -> UiFrame {
    let on = |(e, _): &(Entity, _)| !world.has::<Inactive>(*e);
    let mut elements: Vec<_> = world.iter::<UiElement>().filter(on).collect();
    elements.sort_unstable_by_key(|(entity, _)| *entity);
    let mut nodes = Vec::with_capacity(elements.len());
    let mut roots = Vec::new();
    for (i, &(entity, e)) in elements.iter().enumerate() {
        let above = element_above(world, entity);
        let place = |above| elements.binary_search_by_key(&above, |(e, _)| *e).ok();
        if above.is_none() {
            roots.push(i);
        }
        nodes.push(Node {
            entity,
            parent: above.and_then(place),
            children: Vec::new(),
            share: [e.x, e.y, e.w, e.h],
            layer: e.layer,
            enabled: e.enabled,
        });
    }
    for i in 0..nodes.len() {
        if let Some(parent) = nodes[i].parent {
            nodes[parent].children.push(i);
        }
    }
    let mut order = Vec::with_capacity(nodes.len());
    // What hangs on itself is below no root, so it is never reached.
    let mut stack: Vec<usize> = roots.into_iter().rev().collect();
    while let Some(i) = stack.pop() {
        order.push(i);
        stack.extend(nodes[i].children.iter().rev());
    }
    // Whoever is below comes later, so backwards the deepest groups are first.
    for &i in order.iter().rev() {
        if let Some(group) = world.get::<UiLayout>(nodes[i].entity) {
            arrange(world, &mut nodes, i, *group);
        }
    }
    place(world, &nodes, &order, view)
}

/// What an element hands down to those below it.
#[derive(Clone, Copy)]
struct Above {
    rect: Area,
    clip: Area,
    enabled: bool,
    popup: bool,
    layer: i32,
}

fn place(world: &World, nodes: &[Node], order: &[usize], view: [f32; 2]) -> UiFrame {
    let whole = [0.0, 0.0, view[0], view[1]];
    let mut above: Vec<Option<Above>> = vec![None; nodes.len()];
    let mut found = Vec::with_capacity(nodes.len());
    for &i in order {
        let node = &nodes[i];
        let parent = match node.parent {
            Some(parent) => above[parent],
            None => Some(Above {
                rect: whole,
                clip: whole,
                enabled: true,
                popup: false,
                layer: 0,
            }),
        };
        let Some(mut now) = parent else { continue };
        if let Some(option) = world.get::<UiOption>(node.entity)
            && let Some((list, control)) = control_above(world, node.entity)
        {
            let is_chosen = control.option() == option.index;
            let is_there = match (option.page, control.kind) {
                (true, _) => is_chosen,
                (false, ControlKind::Dropdown) => control.open,
                (false, _) => true,
            };
            if !is_there {
                continue;
            }
            if !option.page && control.kind == ControlKind::Dropdown {
                // The options stick out of the list and are in front of what is around it.
                now.popup = true;
                let list = nodes.binary_search_by_key(&list, |n| n.entity).ok();
                let around = list.and_then(|l| nodes[l].parent).and_then(|p| above[p]);
                now.clip = around.map_or(whole, |a| a.clip);
            }
        }
        let [px, py, pw, ph] = now.rect;
        let [x, y, w, h] = node.share;
        now.rect = [px + x * pw, py + y * ph, w * pw, h * ph];
        now.clip = overlap(now.clip, now.rect);
        now.enabled &= node.enabled;
        now.layer = now.layer.saturating_add(node.layer);
        above[i] = Some(now);
        let element = PlacedElement {
            entity: node.entity,
            rect: now.rect,
            clip: now.clip,
            enabled: now.enabled,
        };
        found.push(((now.popup, now.layer), element));
    }
    found.sort_by_key(|(key, _)| *key);
    let elements = found.into_iter().map(|(_, element)| element);
    UiFrame {
        view,
        elements: elements
            .filter(|e| e.clip[2] > 0.0 && e.clip[3] > 0.0)
            .collect(),
    }
}

/// Puts the children of a group in rows. Everything is a share of the group.
fn arrange(world: &World, nodes: &mut [Node], group: usize, layout: UiLayout) {
    let children = nodes[group].children.clone();
    if children.is_empty() {
        return;
    }
    // Sizes are at 2 and 3 of a share, places at 0 and 1.
    let main = usize::from(layout.direction == Axis::Vertical);
    let cross = 1 - main;
    let (padding, gap) = (layout.padding, layout.spacing);
    let rows_of = |nodes: &[Node], room: f32| {
        let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
        let mut used = 0.0;
        for &child in &children {
            let size = nodes[child].share[2 + main];
            let count = rows.last().map_or(0, Vec::len);
            let is_full = match layout.columns {
                0 => layout.wrap && count > 0 && used + size > room + 1e-5,
                columns => count >= columns as usize,
            };
            if is_full {
                rows.push(Vec::new());
                used = 0.0;
            }
            rows.last_mut().expect("starts with one").push(child);
            used += size + gap;
        }
        rows
    };
    let length = |nodes: &[Node], row: &[usize]| {
        let sizes: f32 = row.iter().map(|c| nodes[*c].share[2 + main]).sum();
        sizes + gap * (row.len() - 1) as f32
    };
    let height = |nodes: &[Node], row: &[usize]| {
        let sizes = row.iter().map(|c| nodes[*c].share[2 + cross]);
        sizes.fold(0.0, f32::max)
    };
    let in_rows = layout.wrap || layout.columns > 0;
    let room = match layout.auto_size {
        true => MAX_SHARE,
        false => 1.0,
    };
    let rows = match in_rows {
        true => rows_of(nodes, (room - 2.0 * padding).max(0.0)),
        false => vec![children.clone()],
    };
    let mut unit = [1.0; 2];
    if layout.auto_size {
        let wide = rows.iter().map(|row| length(nodes, row));
        let high = rows.iter().map(|row| height(nodes, row));
        let high = high.sum::<f32>() + gap * (rows.len() - 1) as f32;
        // The group changes and not what is in it, whose shares change the other way round.
        for (axis, size) in [(main, wide.fold(0.0, f32::max)), (cross, high)] {
            let size = (size + 2.0 * padding).clamp(MIN_SHARE, MAX_SHARE);
            nodes[group].share[2 + axis] *= size;
            for &child in &children {
                nodes[child].share[2 + axis] /= size;
            }
            unit[axis] = 1.0 / size;
        }
    }
    arrange_rows(world, nodes, &rows, layout, (main, cross), unit);
}

/// Gives the elements of all rows their places and sizes. `unit` turns the spacing and the padding
/// into shares of a group that has changed its size.
fn arrange_rows(
    world: &World,
    nodes: &mut [Node],
    rows: &[Vec<usize>],
    layout: UiLayout,
    (main, cross): (usize, usize),
    unit: [f32; 2],
) {
    let in_rows = layout.wrap || layout.columns > 0;
    let (gap, padding) = (layout.spacing * unit[main], layout.padding * unit[main]);
    let (row_gap, edge) = (layout.spacing * unit[cross], layout.padding * unit[cross]);
    let room = (1.0 - 2.0 * padding).max(0.0);
    let mut row_at = edge;
    for row in rows {
        let heights = row.iter().map(|c| nodes[*c].share[2 + cross]);
        let row_height = match in_rows {
            true => heights.fold(0.0, f32::max),
            false => (1.0 - 2.0 * edge).max(MIN_SHARE),
        };
        let gaps = gap * (row.len() - 1) as f32;
        flex(world, nodes, row, 2 + main, room - gaps, in_rows);
        let used: f32 = row.iter().map(|c| nodes[*c].share[2 + main]).sum();
        let free = (room - gaps - used).max(0.0);
        let n = row.len() as f32;
        let (start, more) = match layout.justify {
            Justify::Start => (0.0, 0.0),
            Justify::Center => (free * 0.5, 0.0),
            Justify::End => (free, 0.0),
            Justify::SpaceBetween if row.len() > 1 => (0.0, free / (n - 1.0)),
            Justify::SpaceBetween => (0.0, 0.0),
            Justify::SpaceAround => (free / n * 0.5, free / n),
        };
        let mut at = padding + start;
        for &child in row {
            let share = &mut nodes[child].share;
            share[main] = at;
            at += share[2 + main] + gap + more;
            let size = share[2 + cross];
            share[cross] = match layout.align {
                CrossAlign::Start => row_at,
                CrossAlign::Center => (row_at + (row_height - size) * 0.5).max(0.0),
                CrossAlign::End => (row_at + row_height - size).max(0.0),
                CrossAlign::Stretch => {
                    share[2 + cross] = row_height.max(MIN_SHARE);
                    row_at
                }
            };
        }
        row_at += row_height + row_gap;
    }
}

/// Shares out the room that a row leaves, or takes from everybody what it has too much.
fn flex(world: &World, nodes: &mut [Node], row: &[usize], size: usize, room: f32, in_rows: bool) {
    let item = |nodes: &[Node], child: usize| {
        let item = world.get::<UiLayoutItem>(nodes[child].entity);
        item.copied().unwrap_or_default()
    };
    let used: f32 = row.iter().map(|c| nodes[*c].share[size]).sum();
    let grow: f32 = row.iter().map(|c| item(nodes, *c).grow).sum();
    if used < room && grow > 0.0 {
        for &child in row {
            let more = (room - used) * item(nodes, child).grow / grow;
            let share = &mut nodes[child].share[size];
            *share = (*share + more).min(MAX_SHARE.max(*share));
        }
        return;
    }
    // A single row in which something grows sticks out instead.
    if used <= room || grow > 0.0 && !in_rows {
        return;
    }
    let weight = |nodes: &[Node], c: usize| item(nodes, c).shrink * nodes[c].share[size];
    let all: f32 = row.iter().map(|c| weight(nodes, *c)).sum();
    if all > 0.0 {
        for &child in row {
            let less = (used - room) * weight(nodes, child) / all;
            let share = &mut nodes[child].share[size];
            *share = (*share - less).max(MIN_SHARE);
        }
    }
}
