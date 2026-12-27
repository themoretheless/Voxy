//! Clicks, controls and focus.
use super::components::*;
use super::layout::{Area, PlacedElement, UiFrame, chooser, lay_out};
use v2_ecs::{Entity, Inactive, World};

/// How far the next element has to be in the direction of an arrow, in pixels.
const MIN_MOVE: f32 = 1.0;
/// Share of its range that a key moves a slider without a step.
const KEY_SHARE: f32 = 0.05;

/// What the player did since the last step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiKeys {
    /// Where the pointer is, if it is anywhere.
    pub pointer: Option<[f32; 2]>,
    pub press: bool,
    pub release: bool,
    /// The button is down now. Tells what came first if it was both pressed and released.
    pub down: bool,
    /// One step to the right and down, or back.
    pub arrows: [i8; 2],
    /// Forwards or backwards through all elements.
    pub walk: i8,
    pub activate: bool,
    pub activate_release: bool,
    /// Switches the use of keys on or off.
    pub toggle: bool,
    /// The window is no longer in front.
    pub cancel: bool,
}

/// What of it was meant for the user interface, so the game must not see it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct UiTaken {
    pub press: bool,
    pub arrows: bool,
    pub walk: bool,
    pub activate: bool,
}

/// What a pointer or a key holds until it is let go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiPlayer {
    /// Keys and pads move the focus.
    pub nav: bool,
    pub focus: Option<Entity>,
    grab: Option<Entity>,
    key_grab: Option<Entity>,
}

v2_ecs::pack!(UiPlayer {
    nav,
    focus,
    grab,
    key_grab
});

/// Whether an element does something when it is clicked.
pub fn reacts(world: &World, entity: Entity) -> bool {
    let element = world.get::<UiElement>(entity);
    element.is_some_and(|e| !e.action.is_empty())
        || world.has::<UiControl>(entity)
        || chooser(world, entity).is_some()
}

fn middle([x, y, w, h]: Area) -> [f32; 2] {
    [x + w * 0.5, y + h * 0.5]
}

/// The object whose `clicked` is on and that has this action.
pub fn ui_clicked(world: &World, action: &str) -> Option<Entity> {
    find(world, action, |s| s.clicked)
}

/// The same for a control whose value the player has changed.
pub fn ui_changed(world: &World, action: &str) -> Option<Entity> {
    find(world, action, |s| s.changed)
}

fn find(world: &World, action: &str, is_it: impl Fn(&UiState) -> bool) -> Option<Entity> {
    let mut all = world.iter::<UiState>().filter(|(_, s)| is_it(s));
    let has = |e: Entity| {
        world
            .get::<UiElement>(e)
            .is_some_and(|u| u.action == action)
    };
    all.find(|(e, _)| has(*e)).map(|(e, _)| e)
}

impl UiPlayer {
    /// Forgets what is held without clicking it.
    pub fn let_go(&mut self) {
        (self.grab, self.key_grab) = (None, None);
    }

    /// Works off what the player did and leaves the outcome in the `UiState` and `UiControl` of
    /// the elements.
    pub fn step(&mut self, world: &mut World, view: [f32; 2], keys: &UiKeys) -> UiTaken {
        let frame = lay_out(world, view);
        forget_last(world);
        let mut taken = UiTaken::default();
        if keys.cancel {
            self.let_go();
        }
        let usable = |e: Entity| frame.get(e).is_some_and(|p| p.enabled) && reacts(world, e);
        // Whatever vanished or was disabled can no longer be clicked.
        for held in [&mut self.grab, &mut self.key_grab, &mut self.focus] {
            *held = held.filter(|e| usable(*e));
        }
        if keys.release && keys.down {
            self.release(world, &frame, keys.pointer);
        }
        if keys.press && !keys.cancel {
            taken.press = self.press(world, &frame, keys.pointer);
        }
        if let (Some(entity), Some(point)) = (self.grab, keys.pointer) {
            slide(world, &frame, entity, point);
        }
        if keys.release && !keys.down {
            self.release(world, &frame, keys.pointer);
        }
        self.use_keys(world, &frame, keys, &mut taken);
        self.show(world, &frame, keys);
        taken
    }

    fn press(&mut self, world: &World, frame: &UiFrame, point: Option<[f32; 2]>) -> bool {
        self.nav = false;
        self.key_grab = None;
        let hit = point.and_then(|p| frame.at(world, p));
        let grab = hit.filter(|e| e.enabled && reacts(world, e.entity));
        self.grab = grab.map(|e| e.entity);
        self.focus = self.grab;
        hit.is_some()
    }

    fn release(&mut self, world: &mut World, frame: &UiFrame, point: Option<[f32; 2]>) {
        let Some(grab) = self.grab.take() else {
            return;
        };
        let over = point.and_then(|p| frame.at(world, p));
        if over.is_some_and(|e| e.entity == grab) {
            click(world, frame, grab, point);
        }
    }

    fn use_keys(&mut self, world: &mut World, frame: &UiFrame, keys: &UiKeys, taken: &mut UiTaken) {
        let mut order = frame.elements.clone();
        order.retain(|e| e.enabled && reacts(world, e.entity));
        if keys.toggle {
            self.key_grab = None;
            self.nav = !self.nav && !order.is_empty();
            if self.nav && self.focus.is_none() {
                self.focus = order.first().map(|e| e.entity);
            }
        }
        if keys.walk != 0 && !order.is_empty() {
            taken.walk = true;
            self.nav = true;
            // Moving on while a key is held activates neither of the two.
            self.key_grab = None;
            let at = order.iter().position(|e| Some(e.entity) == self.focus);
            let n = order.len();
            let next = match (at, keys.walk > 0) {
                (Some(i), true) => (i + 1) % n,
                (Some(i), false) => (i + n - 1) % n,
                (None, true) => 0,
                (None, false) => n - 1,
            };
            self.focus = Some(order[next].entity);
        }
        if !self.nav {
            return;
        }
        for (axis, step) in keys.arrows.into_iter().enumerate() {
            if step != 0 && !order.is_empty() {
                taken.arrows = true;
                self.arrow(world, &order, axis, step);
            }
        }
        // With nobody to click, the key belongs to the game.
        if keys.activate && self.focus.is_some() {
            taken.activate = true;
            self.key_grab = self.focus;
        }
        if keys.activate_release
            && let Some(entity) = self.key_grab.take()
        {
            click(world, frame, entity, None);
        }
    }

    fn arrow(&mut self, world: &mut World, order: &[PlacedElement], axis: usize, step: i8) {
        let Some(from) = order.iter().find(|e| Some(e.entity) == self.focus) else {
            self.focus = order.first().map(|e| e.entity);
            return;
        };
        if let Some(control) = world.get::<UiControl>(from.entity)
            && control.kind == ControlKind::Slider
            && let Some(sign) = along(control.direction, axis, step)
        {
            let part = match control.step > 0.0 {
                true => control.step,
                false => (control.max - control.min) * KEY_SHARE,
            };
            let value = control.snap(control.value + part * sign);
            return set(world, from.entity, |c| c.value = value);
        }
        let (sign, start) = (f32::from(step), middle(from.rect));
        let score = |e: &PlacedElement| {
            let to = middle(e.rect);
            let ahead = (to[axis] - start[axis]) * sign;
            let aside = (to[1 - axis] - start[1 - axis]).abs();
            (ahead > MIN_MOVE).then_some((ahead + aside * 0.5, e.entity))
        };
        // Of two that are as good the first one counts.
        let best = order
            .iter()
            .filter_map(score)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, entity)) = best {
            self.focus = Some(entity);
            self.key_grab = None;
        }
    }

    /// Writes down who is under the pointer, held and in focus.
    fn show(&self, world: &mut World, frame: &UiFrame, keys: &UiKeys) {
        let over = keys.pointer.and_then(|p| frame.at(world, p));
        let over = over.filter(|e| e.enabled).map(|e| e.entity);
        let mut news = Vec::new();
        for e in &frame.elements {
            let old = world.get::<UiState>(e.entity).copied();
            if old.is_none() && !reacts(world, e.entity) {
                continue;
            }
            let me = Some(e.entity);
            let now = UiState {
                hovered: over == me,
                held: me == self.grab && over == me || me == self.key_grab,
                focused: self.nav && self.focus == me,
                ..old.unwrap_or_default()
            };
            if old != Some(now) {
                news.push((e.entity, now));
            }
        }
        // Who is not on the screen has nothing of it.
        let mut there: Vec<Entity> = frame.elements.iter().map(|e| e.entity).collect();
        there.sort_unstable();
        for (entity, old) in world.iter::<UiState>() {
            let now = UiState {
                clicked: old.clicked,
                changed: old.changed,
                ..UiState::default()
            };
            if now != *old && there.binary_search(&entity).is_err() {
                news.push((entity, now));
            }
        }
        for (entity, state) in news {
            world.insert(entity, state);
        }
    }
}

/// Clears what counts for one step only.
fn forget_last(world: &mut World) {
    let done = |(_, s): &(Entity, &UiState)| s.clicked || s.changed;
    let done: Vec<_> = world.iter::<UiState>().filter(done).collect();
    let done: Vec<_> = done.into_iter().map(|(e, s)| (e, *s)).collect();
    for (entity, state) in done {
        let (clicked, changed) = (false, false);
        world.insert(
            entity,
            UiState {
                clicked,
                changed,
                ..state
            },
        );
    }
}

/// Whether an arrow goes along a slider, and if it does, which way.
fn along(direction: Direction, axis: usize, step: i8) -> Option<f32> {
    let (own, sign) = match direction {
        Direction::Right => (0, 1.0),
        Direction::Left => (0, -1.0),
        Direction::Down => (1, 1.0),
        Direction::Up => (1, -1.0),
    };
    (own == axis).then_some(sign * f32::from(step))
}

fn slide(world: &mut World, frame: &UiFrame, entity: Entity, point: [f32; 2]) {
    let Some(control) = world.get::<UiControl>(entity) else {
        return;
    };
    let Some(place) = frame
        .get(entity)
        .filter(|_| control.kind == ControlKind::Slider)
    else {
        return;
    };
    let share = share_at(control.direction, place.clip, point);
    let value = control.snap(control.min + share * (control.max - control.min));
    set(world, entity, |c| c.value = value);
}

/// How far along a control a point is, from 0 to 1.
fn share_at(direction: Direction, [x, y, w, h]: Area, point: [f32; 2]) -> f32 {
    let right = ((point[0] - x) / w).clamp(0.0, 1.0);
    let down = ((point[1] - y) / h).clamp(0.0, 1.0);
    match direction {
        Direction::Right => right,
        Direction::Left => 1.0 - right,
        Direction::Down => down,
        Direction::Up => 1.0 - down,
    }
}

/// Changes a control and says so if it really is another value.
fn set(world: &mut World, entity: Entity, change: impl Fn(&mut UiControl)) {
    let Some(old) = world.get::<UiControl>(entity).copied() else {
        return;
    };
    let mut new = old;
    change(&mut new);
    if new == old {
        return;
    }
    world.insert(entity, new);
    // Opening a list is no news for the game.
    if (new.value, new.checked) != (old.value, old.checked) {
        let state = world.get::<UiState>(entity).copied().unwrap_or_default();
        let changed = true;
        world.insert(entity, UiState { changed, ..state });
    }
}

/// What a click does, or a key, which has no `point`.
fn click(world: &mut World, frame: &UiFrame, entity: Entity, point: Option<[f32; 2]>) {
    let state = world.get::<UiState>(entity).copied().unwrap_or_default();
    let clicked = true;
    world.insert(entity, UiState { clicked, ..state });
    if let Some((list, _)) = chooser(world, entity) {
        let index = world.get::<UiOption>(entity).map_or(0, |o| o.index);
        return set(world, list, |c| {
            c.value = index.min(c.options() - 1) as f32;
            c.open = false;
        });
    }
    let Some(control) = world.get::<UiControl>(entity).copied() else {
        return;
    };
    match control.kind {
        ControlKind::Slider | ControlKind::Progress => {}
        ControlKind::Checkbox => set(world, entity, |c| {
            c.checked = !c.checked;
            c.value = c.checked as u8 as f32;
        }),
        ControlKind::Radio => {
            let group: Vec<Entity> = world
                .iter::<UiControl>()
                .filter(|(_, c)| c.kind == ControlKind::Radio && c.group == control.group)
                .filter(|(e, _)| !world.has::<Inactive>(*e))
                .map(|(e, _)| e)
                .collect();
            for other in group {
                set(world, other, |c| {
                    c.checked = other == entity;
                    c.value = c.checked as u8 as f32;
                });
            }
        }
        ControlKind::Dropdown | ControlKind::TabBar if point.is_none() => {
            let next = (control.option() + 1) % control.options();
            set(world, entity, |c| c.value = next as f32);
        }
        ControlKind::TabBar => {
            let place = frame.get(entity).zip(point);
            let share = place.map_or(0.0, |(e, p)| share_at(Direction::Right, e.rect, p));
            let tab = (share * control.options() as f32) as u32;
            let tab = tab.min(control.options() - 1);
            set(world, entity, |c| c.value = tab as f32);
        }
        ControlKind::Dropdown => {
            let open: Vec<Entity> = world
                .iter::<UiControl>()
                .filter(|(e, c)| c.open && *e != entity)
                .map(|(e, _)| e)
                .collect();
            for other in open {
                set(world, other, |c| c.open = false);
            }
            set(world, entity, |c| c.open = !c.open);
        }
    }
}
