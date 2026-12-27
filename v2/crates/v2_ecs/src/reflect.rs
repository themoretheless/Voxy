use crate::{ComponentStorage, Entity, JsonValue, World};
use std::collections::BTreeMap;
use std::fmt;
use v2_math::{Color, DVec3, Quat, Vec2, Vec3, Vec4};

#[derive(Clone, Debug, PartialEq)]
pub enum ReflectError {
    UnknownType(String),
    UnknownField(String),
    TypeMismatch(&'static str),
    InvalidValue(String),
    Validation(String),
}

impl fmt::Display for ReflectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownType(t) => write!(f, "unknown reflected type `{t}`"),
            Self::UnknownField(k) => write!(f, "unknown field `{k}`"),
            Self::TypeMismatch(m) => write!(f, "type mismatch: {m}"),
            Self::InvalidValue(m) => write!(f, "invalid value: {m}"),
            Self::Validation(m) => write!(f, "validation failed: {m}"),
        }
    }
}

impl std::error::Error for ReflectError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueKind {
    Bool,
    I64,
    U64,
    F32,
    F64,
    String,
    Vec2,
    Vec3,
    Vec4,
    DVec3,
    Quat,
    Color,
    Entity,
    Option,
    List,
    Struct,
    Enum,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FieldMeta {
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub speed: Option<f32>,
    pub color: bool,
    pub entity_ref: bool,
    pub skip_serialize: bool,
    pub read_only: bool,
    pub doc: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldInfo {
    pub name: &'static str,
    pub kind: ValueKind,
    /// Allowed values of an enum field, otherwise empty.
    pub variants: &'static [&'static str],
    pub meta: FieldMeta,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub persist: bool,
    pub doc: &'static str,
    pub kind: ValueKind,
    pub variants: &'static [&'static str],
    pub fields: Vec<FieldInfo>,
}

/// Type-erased runtime value backing serialization, Inspector, Undo/Redo, and MCP.
#[derive(Clone, Debug, PartialEq)]
pub enum DynamicValue {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    String(String),
    Vec2(Vec2),
    Vec3(Vec3),
    Vec4(Vec4),
    DVec3(DVec3),
    Quat(Quat),
    Color(Color),
    Entity(Option<Entity>),
    List(Vec<DynamicValue>),
    Map(BTreeMap<String, DynamicValue>),
}

/// Core reflection contract implemented by `#[derive(Reflect)]` and primitives.
pub trait Reflect: 'static + Send + Sync {
    fn type_info() -> TypeInfo
    where
        Self: Sized,
    {
        TypeInfo {
            id: std::any::type_name::<Self>(),
            name: std::any::type_name::<Self>(),
            category: "Primitive",
            persist: false,
            doc: "",
            kind: Self::value_kind(),
            variants: &[],
            fields: Vec::new(),
        }
    }

    fn value_kind() -> ValueKind
    where
        Self: Sized;

    fn to_dynamic(&self) -> DynamicValue;

    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError>;

    fn get_field(&self, _name: &str) -> Option<DynamicValue> {
        None
    }

    fn set_field(&mut self, name: &str, _value: &DynamicValue) -> Result<(), ReflectError> {
        Err(ReflectError::UnknownField(name.to_string()))
    }

    fn visit_entities(&mut self, _f: &mut dyn FnMut(&mut Entity)) {}

    fn validate(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// Helper trait so `#[reflect(entity)]` works uniformly for `Entity`, `Option<Entity>`, `Vec<Entity>`.
pub trait EntityVisitable {
    fn visit_entity_refs(&mut self, f: &mut dyn FnMut(&mut Entity));
}

impl EntityVisitable for Entity {
    fn visit_entity_refs(&mut self, f: &mut dyn FnMut(&mut Entity)) {
        f(self);
    }
}

impl EntityVisitable for Option<Entity> {
    fn visit_entity_refs(&mut self, f: &mut dyn FnMut(&mut Entity)) {
        if let Some(e) = self {
            f(e);
        }
    }
}

impl EntityVisitable for Vec<Entity> {
    fn visit_entity_refs(&mut self, f: &mut dyn FnMut(&mut Entity)) {
        for e in self {
            f(e);
        }
    }
}

pub fn visit_entity_field<T: EntityVisitable>(field: &mut T, f: &mut dyn FnMut(&mut Entity)) {
    field.visit_entity_refs(f);
}

// --- Primitive & Math Reflect impls ---

impl Reflect for bool {
    fn value_kind() -> ValueKind {
        ValueKind::Bool
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::Bool(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::Bool(b) => {
                *self = *b;
                Ok(())
            }
            _ => Err(ReflectError::TypeMismatch("expected bool")),
        }
    }
}

impl Reflect for i64 {
    fn value_kind() -> ValueKind {
        ValueKind::I64
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::I64(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::I64(v) => *self = *v,
            DynamicValue::U64(v) => *self = *v as i64,
            DynamicValue::F64(v) => *self = *v as i64,
            DynamicValue::F32(v) => *self = *v as i64,
            _ => return Err(ReflectError::TypeMismatch("expected integer")),
        }
        Ok(())
    }
}

impl Reflect for i32 {
    fn value_kind() -> ValueKind {
        ValueKind::I64
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::I64(*self as i64)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        let mut tmp = *self as i64;
        tmp.apply_dynamic(value)?;
        *self = tmp as i32;
        Ok(())
    }
}

impl Reflect for u64 {
    fn value_kind() -> ValueKind {
        ValueKind::U64
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::U64(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::U64(v) => *self = *v,
            DynamicValue::I64(v) if *v >= 0 => *self = *v as u64,
            DynamicValue::F64(v) if *v >= 0.0 => *self = *v as u64,
            DynamicValue::F32(v) if *v >= 0.0 => *self = *v as u64,
            _ => return Err(ReflectError::TypeMismatch("expected unsigned integer")),
        }
        Ok(())
    }
}

impl Reflect for u32 {
    fn value_kind() -> ValueKind {
        ValueKind::U64
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::U64(*self as u64)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        let mut tmp = *self as u64;
        tmp.apply_dynamic(value)?;
        let small = u32::try_from(tmp);
        *self = small.map_err(|_| ReflectError::TypeMismatch("expected at most 4294967295"))?;
        Ok(())
    }
}

impl Reflect for f32 {
    fn value_kind() -> ValueKind {
        ValueKind::F32
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::F32(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        let v = match value {
            DynamicValue::F32(v) => *v,
            DynamicValue::F64(v) => *v as f32,
            DynamicValue::I64(v) => *v as f32,
            DynamicValue::U64(v) => *v as f32,
            _ => return Err(ReflectError::TypeMismatch("expected f32")),
        };
        if !v.is_finite() {
            return Err(ReflectError::InvalidValue("non-finite f32".into()));
        }
        *self = v;
        Ok(())
    }
}

impl Reflect for f64 {
    fn value_kind() -> ValueKind {
        ValueKind::F64
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::F64(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        let v = match value {
            DynamicValue::F64(v) => *v,
            DynamicValue::F32(v) => *v as f64,
            DynamicValue::I64(v) => *v as f64,
            DynamicValue::U64(v) => *v as f64,
            _ => return Err(ReflectError::TypeMismatch("expected f64")),
        };
        if !v.is_finite() {
            return Err(ReflectError::InvalidValue("non-finite f64".into()));
        }
        *self = v;
        Ok(())
    }
}

impl Reflect for String {
    fn value_kind() -> ValueKind {
        ValueKind::String
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::String(self.clone())
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::String(s) => {
                *self = s.clone();
                Ok(())
            }
            _ => Err(ReflectError::TypeMismatch("expected string")),
        }
    }
}

fn dyn_f32(v: &DynamicValue) -> Result<f32, ReflectError> {
    let mut out = 0.0f32;
    out.apply_dynamic(v)?;
    Ok(out)
}

fn dyn_f64(v: &DynamicValue) -> Result<f64, ReflectError> {
    let mut out = 0.0f64;
    out.apply_dynamic(v)?;
    Ok(out)
}

impl Reflect for Vec2 {
    fn value_kind() -> ValueKind {
        ValueKind::Vec2
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::Vec2(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::Vec2(v) => *self = *v,
            DynamicValue::List(a) if a.len() == 2 => {
                *self = Vec2::new(dyn_f32(&a[0])?, dyn_f32(&a[1])?);
            }
            _ => return Err(ReflectError::TypeMismatch("expected vec2")),
        }
        Ok(())
    }
}

impl Reflect for Vec3 {
    fn value_kind() -> ValueKind {
        ValueKind::Vec3
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::Vec3(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::Vec3(v) => *self = *v,
            DynamicValue::List(a) if a.len() == 3 => {
                *self = Vec3::new(dyn_f32(&a[0])?, dyn_f32(&a[1])?, dyn_f32(&a[2])?);
            }
            _ => return Err(ReflectError::TypeMismatch("expected vec3")),
        }
        Ok(())
    }
}

impl Reflect for Vec4 {
    fn value_kind() -> ValueKind {
        ValueKind::Vec4
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::Vec4(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::Vec4(v) => *self = *v,
            DynamicValue::List(a) if a.len() == 4 => {
                *self = Vec4::new(
                    dyn_f32(&a[0])?,
                    dyn_f32(&a[1])?,
                    dyn_f32(&a[2])?,
                    dyn_f32(&a[3])?,
                );
            }
            _ => return Err(ReflectError::TypeMismatch("expected vec4")),
        }
        Ok(())
    }
}

impl Reflect for DVec3 {
    fn value_kind() -> ValueKind {
        ValueKind::DVec3
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::DVec3(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::DVec3(v) => *self = *v,
            DynamicValue::Vec3(v) => *self = v.as_dvec3(),
            DynamicValue::List(a) if a.len() == 3 => {
                *self = DVec3::new(dyn_f64(&a[0])?, dyn_f64(&a[1])?, dyn_f64(&a[2])?);
            }
            _ => return Err(ReflectError::TypeMismatch("expected dvec3")),
        }
        Ok(())
    }
}

impl Reflect for Quat {
    fn value_kind() -> ValueKind {
        ValueKind::Quat
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::Quat(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            // A copy of another one, which has to stay the same to the last bit.
            DynamicValue::Quat(q) => *self = *q,
            DynamicValue::Vec4(v) => *self = Quat::new(v.x, v.y, v.z, v.w).normalize(),
            DynamicValue::List(a) if a.len() == 4 => {
                *self = Quat::new(
                    dyn_f32(&a[0])?,
                    dyn_f32(&a[1])?,
                    dyn_f32(&a[2])?,
                    dyn_f32(&a[3])?,
                )
                .normalize();
            }
            _ => return Err(ReflectError::TypeMismatch("expected quat")),
        }
        Ok(())
    }
}

impl Reflect for Color {
    fn value_kind() -> ValueKind {
        ValueKind::Color
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::Color(*self)
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::Color(c) => *self = *c,
            DynamicValue::Vec4(v) => *self = Color::rgba(v.x, v.y, v.z, v.w),
            DynamicValue::List(a) if a.len() == 4 => {
                *self = Color::rgba(
                    dyn_f32(&a[0])?,
                    dyn_f32(&a[1])?,
                    dyn_f32(&a[2])?,
                    dyn_f32(&a[3])?,
                );
            }
            DynamicValue::List(a) if a.len() == 3 => {
                *self = Color::rgb(dyn_f32(&a[0])?, dyn_f32(&a[1])?, dyn_f32(&a[2])?);
            }
            _ => return Err(ReflectError::TypeMismatch("expected color")),
        }
        Ok(())
    }
}

impl Reflect for Entity {
    fn value_kind() -> ValueKind {
        ValueKind::Entity
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::Entity(self.is_valid().then_some(*self))
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        match value {
            DynamicValue::Entity(Some(e)) => *self = *e,
            DynamicValue::Entity(None) | DynamicValue::Null => *self = Entity::INVALID,
            DynamicValue::U64(id) => {
                *self = Entity {
                    index: *id as u32,
                    generation: 1,
                }
            }
            DynamicValue::I64(id) if *id >= 0 => {
                *self = Entity {
                    index: *id as u32,
                    generation: 1,
                }
            }
            DynamicValue::F64(id) if *id >= 0.0 => {
                *self = Entity {
                    index: *id as u32,
                    generation: 1,
                }
            }
            _ => return Err(ReflectError::TypeMismatch("expected entity")),
        }
        Ok(())
    }
}

impl<T: Reflect + Default> Reflect for Option<T> {
    fn value_kind() -> ValueKind {
        ValueKind::Option
    }
    fn to_dynamic(&self) -> DynamicValue {
        match self {
            Some(v) => v.to_dynamic(),
            None => DynamicValue::Null,
        }
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        if matches!(value, DynamicValue::Null | DynamicValue::Entity(None)) {
            *self = None;
            return Ok(());
        }
        if let Some(existing) = self {
            existing.apply_dynamic(value)
        } else {
            let mut inner = T::default();
            inner.apply_dynamic(value)?;
            *self = Some(inner);
            Ok(())
        }
    }
}

impl<T: Reflect + Default> Reflect for Vec<T> {
    fn value_kind() -> ValueKind {
        ValueKind::List
    }
    fn to_dynamic(&self) -> DynamicValue {
        DynamicValue::List(self.iter().map(Reflect::to_dynamic).collect())
    }
    fn apply_dynamic(&mut self, value: &DynamicValue) -> Result<(), ReflectError> {
        let DynamicValue::List(items) = value else {
            return Err(ReflectError::TypeMismatch("expected list"));
        };
        let mut next = Vec::with_capacity(items.len());
        for item in items {
            let mut elem = T::default();
            elem.apply_dynamic(item)?;
            next.push(elem);
        }
        *self = next;
        Ok(())
    }
}

// --- DynamicValue <-> JsonValue ---

pub fn dynamic_to_json(val: &DynamicValue) -> JsonValue {
    match val {
        DynamicValue::Null | DynamicValue::Entity(None) => JsonValue::Null,
        DynamicValue::Bool(b) => JsonValue::Bool(*b),
        DynamicValue::I64(v) => JsonValue::whole(*v as i128),
        DynamicValue::U64(v) => JsonValue::whole(*v as i128),
        DynamicValue::F32(v) => JsonValue::Number(*v as f64),
        DynamicValue::F64(v) => JsonValue::Number(*v),
        DynamicValue::String(s) => JsonValue::String(s.clone()),
        DynamicValue::Vec2(v) => JsonValue::Array(vec![
            JsonValue::Number(v.x as f64),
            JsonValue::Number(v.y as f64),
        ]),
        DynamicValue::Vec3(v) => JsonValue::Array(vec![
            JsonValue::Number(v.x as f64),
            JsonValue::Number(v.y as f64),
            JsonValue::Number(v.z as f64),
        ]),
        DynamicValue::Vec4(v) => JsonValue::Array(vec![
            JsonValue::Number(v.x as f64),
            JsonValue::Number(v.y as f64),
            JsonValue::Number(v.z as f64),
            JsonValue::Number(v.w as f64),
        ]),
        DynamicValue::DVec3(v) => JsonValue::Array(vec![
            JsonValue::Number(v.x),
            JsonValue::Number(v.y),
            JsonValue::Number(v.z),
        ]),
        DynamicValue::Quat(q) => JsonValue::Array(vec![
            JsonValue::Number(q.x as f64),
            JsonValue::Number(q.y as f64),
            JsonValue::Number(q.z as f64),
            JsonValue::Number(q.w as f64),
        ]),
        DynamicValue::Color(c) => JsonValue::Array(vec![
            JsonValue::Number(c.r as f64),
            JsonValue::Number(c.g as f64),
            JsonValue::Number(c.b as f64),
            JsonValue::Number(c.a as f64),
        ]),
        DynamicValue::Entity(Some(e)) => {
            let mut m = BTreeMap::new();
            m.insert("entity".into(), JsonValue::Number(e.index as f64));
            JsonValue::Object(m)
        }
        DynamicValue::List(a) => JsonValue::Array(a.iter().map(dynamic_to_json).collect()),
        DynamicValue::Map(m) => {
            let mut out = BTreeMap::new();
            for (k, v) in m {
                out.insert(k.clone(), dynamic_to_json(v));
            }
            JsonValue::Object(out)
        }
    }
}

pub fn dynamic_from_json(json: &JsonValue) -> DynamicValue {
    match json {
        JsonValue::Null => DynamicValue::Null,
        JsonValue::Bool(b) => DynamicValue::Bool(*b),
        JsonValue::Number(n) => DynamicValue::F64(*n),
        JsonValue::Integer(n) => match (i64::try_from(*n), u64::try_from(*n)) {
            (Ok(n), _) => DynamicValue::I64(n),
            (_, Ok(n)) => DynamicValue::U64(n),
            _ => DynamicValue::F64(*n as f64),
        },
        JsonValue::String(s) => DynamicValue::String(s.clone()),
        JsonValue::Array(a) => DynamicValue::List(a.iter().map(dynamic_from_json).collect()),
        JsonValue::Object(m) => {
            if m.len() == 1
                && let Some(JsonValue::Number(n)) = m.get("entity")
            {
                return DynamicValue::Entity(Some(Entity {
                    index: *n as u32,
                    generation: 1,
                }));
            }
            let mut out = BTreeMap::new();
            for (k, v) in m {
                out.insert(k.clone(), dynamic_from_json(v));
            }
            DynamicValue::Map(out)
        }
    }
}

// --- TypeRegistry & ComponentOps ---

/// The entity slot of a component, when it was added and changed, and its value.
pub(crate) type Stored = (u32, [u64; 2], DynamicValue);

type LoadFn = fn(&mut World, Entity, &DynamicValue, [u64; 2]) -> Result<(), ReflectError>;
type VisitEntitiesFn = fn(&mut World, Entity, &mut dyn FnMut(&mut Entity));

pub struct ComponentOps {
    pub insert_from_dynamic: fn(&mut World, Entity, &DynamicValue) -> Result<(), ReflectError>,
    pub extract_dynamic: fn(&World, Entity) -> Option<DynamicValue>,
    pub remove_dynamic: fn(&mut World, Entity) -> Option<DynamicValue>,
    pub get_field: fn(&World, Entity, &str) -> Option<DynamicValue>,
    pub set_field:
        fn(&mut World, Entity, &str, &DynamicValue) -> Result<DynamicValue, ReflectError>,
    pub visit_entities: VisitEntitiesFn,
    pub default_dynamic: fn() -> DynamicValue,
    /// All components of the type in their order.
    pub(crate) column: fn(&World) -> Vec<Stored>,
    /// Puts back one of `column`. The game may have made it something that the editor refuses.
    pub(crate) load: LoadFn,
}

impl std::fmt::Debug for ComponentOps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComponentOps").finish_non_exhaustive()
    }
}

struct RegisteredType {
    info: TypeInfo,
    ops: ComponentOps,
}

fn string_list(items: &[&str]) -> JsonValue {
    let items = items.iter().map(|v| JsonValue::String((*v).into()));
    JsonValue::Array(items.collect())
}

/// Central registry of reflected component types for Inspector, Save/Load, Undo/Redo, and MCP.
#[derive(Default)]
pub struct TypeRegistry {
    types: BTreeMap<&'static str, RegisteredType>,
}

impl std::fmt::Debug for TypeRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TypeRegistry")
            .field("count", &self.types.len())
            .finish()
    }
}

impl TypeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<T: Reflect + Default + Clone>(&mut self) {
        let info = T::type_info();
        let id = info.id;
        let ops = ComponentOps {
            insert_from_dynamic: |world, entity, value| {
                let mut val = T::default();
                val.apply_dynamic(value)?;
                val.validate().map_err(ReflectError::Validation)?;
                world.insert(entity, val);
                Ok(())
            },
            extract_dynamic: |world, entity| world.get::<T>(entity).map(Reflect::to_dynamic),
            remove_dynamic: |world, entity| world.remove::<T>(entity).map(|v| v.to_dynamic()),
            get_field: |world, entity, field| world.get::<T>(entity)?.get_field(field),
            set_field: |world, entity, field, value| {
                let current = world
                    .get::<T>(entity)
                    .ok_or_else(|| ReflectError::UnknownType(std::any::type_name::<T>().into()))?;
                let old_field = current
                    .get_field(field)
                    .ok_or_else(|| ReflectError::UnknownField(field.to_string()))?;
                let mut candidate = current.clone();
                candidate.set_field(field, value)?;
                candidate.validate().map_err(ReflectError::Validation)?;
                *world.get_mut::<T>(entity).expect("checked live") = candidate;
                Ok(old_field)
            },
            visit_entities: |world, entity, f| {
                if let Some(c) = world.get_mut::<T>(entity) {
                    c.visit_entities(f);
                }
            },
            default_dynamic: || T::default().to_dynamic(),
            column: |world| {
                let column = world.column::<T>().into_iter();
                let column = column.flat_map(ComponentStorage::iter_ticks);
                // Files do without some fields, but the next step may need them.
                let fields = T::type_info().fields.into_iter();
                let left_out: Vec<_> = fields.filter(|f| f.meta.skip_serialize).collect();
                let whole = |value: &T| {
                    let mut all = value.to_dynamic();
                    if let DynamicValue::Map(map) = &mut all {
                        let more = left_out.iter().map(|f| f.name);
                        map.extend(more.filter_map(|n| Some((n.into(), value.get_field(n)?))));
                    }
                    all
                };
                column
                    .map(|(e, ticks, value)| (e.index, ticks, whole(value)))
                    .collect()
            },
            load: |world, entity, value, ticks| {
                if world.has::<T>(entity) {
                    return Err(ReflectError::Validation("it is there twice".into()));
                }
                let mut val = T::default();
                val.apply_dynamic(value)?;
                world.put(entity, val, ticks);
                Ok(())
            },
        };
        self.types.insert(id, RegisteredType { info, ops });
    }

    pub fn info(&self, id: &str) -> Option<&TypeInfo> {
        self.types.get(id).map(|t| &t.info)
    }

    pub fn ops(&self, id: &str) -> Option<&ComponentOps> {
        self.types.get(id).map(|t| &t.ops)
    }

    pub fn all_infos(&self) -> impl Iterator<Item = &TypeInfo> {
        self.types.values().map(|t| &t.info)
    }

    pub fn len(&self) -> usize {
        self.types.len()
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    /// Generates a JSON Schema directly from `TypeInfo` (zero manual schema files!).
    pub fn json_schema(&self, id: &str) -> Option<JsonValue> {
        let info = self.info(id)?;
        let mut root = BTreeMap::new();
        root.insert("$id".into(), JsonValue::String(info.id.into()));
        root.insert("title".into(), JsonValue::String(info.name.into()));
        root.insert("category".into(), JsonValue::String(info.category.into()));
        root.insert("persist".into(), JsonValue::Bool(info.persist));
        if !info.doc.is_empty() {
            root.insert("description".into(), JsonValue::String(info.doc.into()));
        }
        match info.kind {
            ValueKind::Enum => {
                root.insert("type".into(), JsonValue::String("string".into()));
                root.insert("enum".into(), string_list(info.variants));
            }
            _ => {
                root.insert("type".into(), JsonValue::String("object".into()));
                let mut props = BTreeMap::new();
                for f in &info.fields {
                    let mut fp = BTreeMap::new();
                    let ty = match f.kind {
                        ValueKind::Bool => "boolean",
                        ValueKind::I64 | ValueKind::U64 => "integer",
                        ValueKind::F32 | ValueKind::F64 => "number",
                        ValueKind::String | ValueKind::Enum => "string",
                        ValueKind::Vec2
                        | ValueKind::Vec3
                        | ValueKind::Vec4
                        | ValueKind::DVec3
                        | ValueKind::Quat
                        | ValueKind::Color
                        | ValueKind::List => "array",
                        _ => "object",
                    };
                    fp.insert("type".into(), JsonValue::String(ty.into()));
                    if f.kind == ValueKind::Entity {
                        let index = JsonValue::Object(BTreeMap::from([(
                            "type".into(),
                            JsonValue::String("integer".into()),
                        )]));
                        let shape = BTreeMap::from([("entity".into(), index)]);
                        fp.insert("properties".into(), JsonValue::Object(shape));
                    }
                    if !f.variants.is_empty() {
                        fp.insert("enum".into(), string_list(f.variants));
                    }
                    if let Some(min) = f.meta.min {
                        fp.insert("minimum".into(), JsonValue::Number(min as f64));
                    }
                    if let Some(max) = f.meta.max {
                        fp.insert("maximum".into(), JsonValue::Number(max as f64));
                    }
                    if !f.meta.doc.is_empty() {
                        fp.insert("description".into(), JsonValue::String(f.meta.doc.into()));
                    }
                    props.insert(f.name.into(), JsonValue::Object(fp));
                }
                root.insert("properties".into(), JsonValue::Object(props));
            }
        }
        Some(JsonValue::Object(root))
    }
}
