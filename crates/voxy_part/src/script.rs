//! The functions that a part file can call.

use crate::Size;
use rush::{
    CancellationToken, ExecutionLimits, HostObject, HostRegistration, Program, Value,
    ValueType as Type,
};
use std::cell::RefCell;
use std::rc::Rc;
use voxy_cad::{Axis, Profile, Solid};

const SOLID: &str = "solid";
const PROFILE: &str = "profile";

/// Enough for any sensible part, and a stop for endless loops.
const STEPS: usize = 2_000_000;
const ITEMS: usize = 100_000;
/// Triangles and corners that a file can make in all its steps, since none of
/// them is freed before the end.
const WEIGHT: usize = 4_000_000;

pub type Named = (String, [u8; 3], Solid);

#[derive(Default)]
struct State {
    changes: Vec<(String, f64)>,
    sizes: Vec<Size>,
    parts: Vec<Named>,
    /// Objects of the program live until it ends, since Rush does not own them.
    solids: Vec<Rc<Solid>>,
    profiles: Vec<Rc<Profile>>,
    weight: usize,
}

impl State {
    fn carry(&mut self, weight: usize) -> Result<(), String> {
        self.weight += weight;
        if self.weight > WEIGHT {
            return Err("the file makes too many shapes".into());
        }
        Ok(())
    }
}

type Shared = Rc<RefCell<State>>;
type Answer = Result<Value<'static>, String>;

/// Arguments of a call. Rush has checked their types already.
struct Arguments<'a, 'v>(&'a [Value<'v>]);

impl Arguments<'_, '_> {
    fn number(&self, at: usize) -> f64 {
        match self.0[at] {
            Value::Number(number) => number,
            _ => f64::NAN,
        }
    }

    fn text(&self, at: usize) -> &str {
        match &self.0[at] {
            Value::String(text) => text,
            _ => "",
        }
    }

    fn object<T: Clone + 'static>(value: &Value<'_>) -> Result<T, String> {
        match value {
            Value::HostObject(object) => object.upgrade::<T>().map(|owner| (*owner).clone()),
            _ => None,
        }
        .ok_or_else(|| "expected a solid or a profile of this file".to_owned())
    }

    fn solid(&self, at: usize) -> Result<Solid, String> {
        Self::object(&self.0[at])
    }

    fn profile(&self, at: usize) -> Result<Profile, String> {
        Self::object(&self.0[at])
    }

    fn list<T>(
        &self,
        at: usize,
        item: impl Fn(&Value<'_>) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        match &self.0[at] {
            Value::List(values) => values.iter().map(item).collect(),
            _ => Err("expected a list".into()),
        }
    }

    fn solids(&self, at: usize) -> Result<Vec<Solid>, String> {
        self.list(at, Self::object)
    }

    fn axis(&self, at: usize) -> Result<Axis, String> {
        match self.text(at) {
            "x" => Ok(Axis::X),
            "y" => Ok(Axis::Y),
            "z" => Ok(Axis::Z),
            other => Err(format!("an axis is \"x\", \"y\" or \"z\", not \"{other}\"")),
        }
    }
}

struct Functions {
    state: Shared,
    all: Vec<HostRegistration>,
}

impl Functions {
    fn add(
        &mut self,
        name: &'static str,
        parameters: &[Type],
        result: Type,
        call: impl Fn(&mut State, &Arguments<'_, '_>) -> Answer + 'static,
    ) {
        let state = self.state.clone();
        self.all.push(HostRegistration::new(
            name,
            parameters.to_vec(),
            result,
            move |values, _| call(&mut state.borrow_mut(), &Arguments(values)),
        ));
    }

    fn solid(
        &mut self,
        name: &'static str,
        parameters: &[Type],
        make: impl Fn(&Arguments<'_, '_>) -> Result<Solid, String> + 'static,
    ) {
        self.add(
            name,
            parameters,
            Type::HostObject(SOLID),
            move |state, arguments| {
                let made = make(arguments)?;
                said(made.check())?;
                state.carry(made.weight())?;
                let owner = Rc::new(made);
                let value = Value::HostObject(HostObject::new(SOLID, &owner));
                state.solids.push(owner);
                Ok(value)
            },
        );
    }

    fn profile(
        &mut self,
        name: &'static str,
        parameters: &[Type],
        make: impl Fn(&Arguments<'_, '_>) -> Result<Profile, String> + 'static,
    ) {
        self.add(
            name,
            parameters,
            Type::HostObject(PROFILE),
            move |state, arguments| {
                let made = make(arguments)?;
                state.carry(made.weight())?;
                let owner = Rc::new(made);
                let value = Value::HostObject(HostObject::new(PROFILE, &owner));
                state.profiles.push(owner);
                Ok(value)
            },
        );
    }
}

fn said<T>(result: voxy_cad::Result<T>) -> Result<T, String> {
    result.map_err(|error| error.to_string())
}

fn functions(state: Shared) -> Vec<HostRegistration> {
    use Type::{Number, String as Text};
    let solid = || Type::HostObject(SOLID);
    let profile = || Type::HostObject(PROFILE);
    let solids = || Type::List(Box::new(Type::HostObject(SOLID)));
    let mut f = Functions {
        state,
        all: Vec::new(),
    };

    for (name, whole) in [("size", false), ("count", true)] {
        f.add(
            name,
            &[Text, Number, Number, Number],
            Number,
            move |state, a| choose(state, a, whole),
        );
    }
    f.add("part", &[Text, Text, solid()], Type::Null, |state, a| {
        let (name, color) = (a.text(0).to_owned(), color(a.text(1))?);
        if name.trim().is_empty() || state.parts.iter().any(|(other, ..)| *other == name) {
            return Err(format!("every part needs its own name, not \"{name}\""));
        }
        state.parts.push((name, color, a.solid(2)?));
        Ok(Value::Null)
    });

    f.profile("circle", &[Number], |a| said(Profile::circle(a.number(0))));
    f.profile("rectangle", &[Number, Number, Number], |a| {
        said(Profile::rectangle(a.number(0), a.number(1), a.number(2)))
    });
    f.profile("outline", &[Type::List(Box::new(Type::Vector(2)))], |a| {
        said(Profile::polygon(a.list(0, |point| match point {
            Value::Vector(at) => Ok([at[0], at[1]]),
            _ => Err("expected a point".into()),
        })?))
    });
    f.profile("hole", &[profile(), profile()], |a| {
        Ok(a.profile(0)?.with_hole(a.profile(1)?))
    });
    f.profile("shift", &[profile(), Number, Number], |a| {
        Ok(a.profile(0)?.moved([a.number(1), a.number(2)]))
    });

    f.solid("extrude", &[profile(), Number], |a| {
        said(Solid::extrude(&a.profile(0)?, a.number(1)))
    });
    f.solid("revolve", &[profile()], |a| {
        said(Solid::revolve(&a.profile(0)?))
    });
    f.solid("block", &[Number, Number, Number], |a| {
        said(Solid::block([a.number(0), a.number(1), a.number(2)], 0.0))
    });
    f.solid("rounded", &[Number, Number, Number, Number], |a| {
        said(Solid::block(
            [a.number(0), a.number(1), a.number(2)],
            a.number(3),
        ))
    });
    f.solid("cylinder", &[Number, Number], |a| {
        said(Solid::cylinder(a.number(0), a.number(1)))
    });
    f.solid("cone", &[Number, Number, Number], |a| {
        said(Solid::cone(a.number(0), a.number(1), a.number(2)))
    });
    f.solid("sphere", &[Number], |a| said(Solid::sphere(a.number(0))));

    f.solid("join", &[solids()], |a| said(Solid::join(a.solids(0)?)));
    f.solid("common", &[solids()], |a| said(Solid::common(a.solids(0)?)));
    f.solid("cut", &[solid(), solids()], |a| {
        Ok(a.solid(0)?.cut(a.solids(1)?))
    });
    f.solid("move", &[solid(), Number, Number, Number], |a| {
        Ok(a.solid(0)?.moved([a.number(1), a.number(2), a.number(3)]))
    });
    f.solid("turn", &[solid(), Text, Number], |a| {
        Ok(a.solid(0)?.turned(a.axis(1)?, a.number(2)))
    });
    f.solid("mirror", &[solid(), Text], |a| {
        Ok(a.solid(0)?.mirrored(a.axis(1)?))
    });
    f.all
}

fn choose(state: &mut State, a: &Arguments<'_, '_>, whole: bool) -> Answer {
    let name = a.text(0).to_owned();
    let (least, most) = (a.number(2), a.number(3));
    if state.sizes.iter().any(|size| size.name == name) {
        return Err(format!("the size `{name}` is asked for twice"));
    }
    let changed = state.changes.iter().rfind(|(other, _)| *other == name);
    let value = changed.map_or(a.number(1), |(_, value)| *value);
    let size = Size {
        name,
        value,
        least,
        most,
        whole,
    };
    size.check(value)?;
    state.sizes.push(size);
    Ok(Value::Number(value))
}

fn color(text: &str) -> Result<[u8; 3], String> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6);
    digits
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .map(|number| [(number >> 16) as u8, (number >> 8) as u8, number as u8])
        .ok_or_else(|| format!("a colour looks like \"#c89058\", not \"{text}\""))
}

pub struct Run {
    pub sizes: Vec<Size>,
    pub parts: Vec<Named>,
    /// The first change to a size that the file did not ask for.
    pub unknown: Option<String>,
}

pub fn run(
    source: &str,
    changes: &[(String, f64)],
    stop: &CancellationToken,
) -> Result<Run, String> {
    let explain = |error: rush::RuntimeError| match error.location {
        Some(at) => format!("line {}, column {}: {}", at.line, at.column, error.message),
        None => error.message,
    };
    let state = Shared::new(RefCell::new(State {
        changes: changes.to_vec(),
        ..State::default()
    }));
    let limits = ExecutionLimits {
        max_collection_items: ITEMS,
        ..ExecutionLimits::new(STEPS)
    };
    Program::compile(source)
        .map_err(explain)?
        .instantiate(limits, stop, &[], &[], &functions(state.clone()), &[])
        .map_err(explain)?;
    let state = state.take();
    if state.parts.is_empty() {
        return Err("the file has no `part(name, color, solid)`".into());
    }
    let asked = |name: &String| state.sizes.iter().any(|size| size.name == *name);
    let unknown = changes.iter().map(|(name, _)| name).find(|n| !asked(n));
    Ok(Run {
        unknown: unknown.cloned(),
        sizes: state.sizes,
        parts: state.parts,
    })
}
