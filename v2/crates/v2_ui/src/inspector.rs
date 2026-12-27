use crate::{UiContext, UiTextState};
use v2_ecs::{
    DynamicValue, EditorCommand, Entity, TypeRegistry, ValueKind, World, clear_dead_refs,
};
use v2_math::{DVec3, Vec3};

fn short_name(name: &str) -> &str {
    name.split("::").last().unwrap_or(name)
}

fn field_widget_id(entity: Entity, comp_id: &str, field: &str, sub: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h ^= b as u64;
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    mix(&mut h, &entity.index.to_le_bytes());
    mix(&mut h, &entity.generation.to_le_bytes());
    mix(&mut h, comp_id.as_bytes());
    mix(&mut h, b":");
    mix(&mut h, field.as_bytes());
    mix(&mut h, sub.as_bytes());
    h
}

/// Values that have no widget. The length of a list comes first, as the rest may not fit.
fn brief(value: &DynamicValue) -> String {
    match value {
        DynamicValue::Entity(Some(e)) => format!("#{}", e.index),
        DynamicValue::List(items) if !items.is_empty() => {
            let items: Vec<_> = items.iter().map(brief).collect();
            format!("{}: {}", items.len(), items.join(" "))
        }
        DynamicValue::Entity(None) | DynamicValue::Null | DynamicValue::List(_) => "None".into(),
        _ => "<composite>".into(),
    }
}

/// Automatically draws every reflected component on `entity` and returns the edits made this frame.
pub fn draw_entity_inspector(
    ui: &mut UiContext,
    text_state: &mut UiTextState,
    world: &World,
    types: &TypeRegistry,
    entity: Entity,
) -> Vec<EditorCommand> {
    if !world.is_alive(entity) {
        ui.label("No entity selected", v2_math::Color::hex(0x8B949E));
        return Vec::new();
    }
    ui.kv_row(
        "Entity",
        &format!("#{} (gen {})", entity.index, entity.generation),
    );
    ui.separator();

    let comp_ids = world.component_ids_for(types, entity);
    let mut pending: Vec<EditorCommand> = Vec::new();

    for comp_id in comp_ids {
        let Some(info) = types.info(comp_id) else {
            continue;
        };
        let mut value = world.get_reflected(types, entity, comp_id);
        value.iter_mut().for_each(|v| clear_dead_refs(world, v));
        let Some(DynamicValue::Map(map)) = value else {
            continue;
        };

        let tag = if info.persist { " [P]" } else { "" };
        if ui.removable_header(&format!("{}{}", short_name(info.name), tag)) {
            pending.push(EditorCommand::RemoveComponent {
                entity,
                component_id: comp_id.to_string(),
            });
        }

        for field in &info.fields {
            let Some(val) = map.get(field.name) else {
                continue;
            };
            let step = field.meta.speed.unwrap_or(0.1);
            let ro = field.meta.read_only;

            match val {
                DynamicValue::Bool(b) => {
                    if let Some(nb) = ui.checkbox(field.name, *b)
                        && !ro
                    {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::Bool(nb),
                            merge_key: None,
                        });
                    }
                }
                DynamicValue::F32(v) => {
                    let id = field_widget_id(entity, comp_id, field.name, "");
                    if let Some(nv) = ui.number_edit_row(
                        id,
                        field.name,
                        *v,
                        step,
                        field.meta.min,
                        field.meta.max,
                        ro,
                        text_state,
                    ) {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::F32(nv),
                            merge_key: Some(id),
                        });
                    }
                }
                DynamicValue::F64(v) => {
                    let id = field_widget_id(entity, comp_id, field.name, "");
                    if let Some(nv) = ui.number_edit_row(
                        id,
                        field.name,
                        *v as f32,
                        step,
                        field.meta.min,
                        field.meta.max,
                        ro,
                        text_state,
                    ) {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::F64(nv as f64),
                            merge_key: Some(id),
                        });
                    }
                }
                DynamicValue::I64(v) => {
                    let id = field_widget_id(entity, comp_id, field.name, "");
                    if let Some(nv) = ui.number_edit_row(
                        id,
                        field.name,
                        *v as f32,
                        1.0,
                        field.meta.min,
                        field.meta.max,
                        ro,
                        text_state,
                    ) {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::I64(nv.round() as i64),
                            merge_key: Some(id),
                        });
                    }
                }
                DynamicValue::U64(v) => {
                    let id = field_widget_id(entity, comp_id, field.name, "");
                    if let Some(nv) = ui.number_edit_row(
                        id,
                        field.name,
                        *v as f32,
                        1.0,
                        Some(field.meta.min.unwrap_or(0.0).max(0.0)),
                        field.meta.max,
                        ro,
                        text_state,
                    ) {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::U64(nv.round().max(0.0) as u64),
                            merge_key: Some(id),
                        });
                    }
                }
                DynamicValue::String(s) if !field.variants.is_empty() => {
                    if let Some(choice) = ui.choice_row(field.name, s, field.variants)
                        && !ro
                    {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::String(choice.to_string()),
                            merge_key: None,
                        });
                    }
                }
                DynamicValue::String(s) => {
                    let id = field_widget_id(entity, comp_id, field.name, "");
                    if let Some(ns) = ui.text_edit_row(id, field.name, s, ro, text_state) {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::String(ns),
                            merge_key: None,
                        });
                    }
                }
                DynamicValue::Vec3(v) => {
                    let mut nv = *v;
                    let mut changed = false;
                    let ix = field_widget_id(entity, comp_id, field.name, ".x");
                    let iy = field_widget_id(entity, comp_id, field.name, ".y");
                    let iz = field_widget_id(entity, comp_id, field.name, ".z");
                    if let Some(x) = ui.number_edit_row(
                        ix,
                        &format!("{}.x", field.name),
                        v.x,
                        step,
                        None,
                        None,
                        ro,
                        text_state,
                    ) {
                        nv.x = x;
                        changed = true;
                    }
                    if let Some(y) = ui.number_edit_row(
                        iy,
                        &format!("{}.y", field.name),
                        v.y,
                        step,
                        None,
                        None,
                        ro,
                        text_state,
                    ) {
                        nv.y = y;
                        changed = true;
                    }
                    if let Some(z) = ui.number_edit_row(
                        iz,
                        &format!("{}.z", field.name),
                        v.z,
                        step,
                        None,
                        None,
                        ro,
                        text_state,
                    ) {
                        nv.z = z;
                        changed = true;
                    }
                    if changed {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::Vec3(Vec3::new(nv.x, nv.y, nv.z)),
                            merge_key: Some(ix),
                        });
                    }
                }
                DynamicValue::DVec3(v) => {
                    let mut nv = *v;
                    let mut changed = false;
                    let ix = field_widget_id(entity, comp_id, field.name, ".x");
                    let iy = field_widget_id(entity, comp_id, field.name, ".y");
                    let iz = field_widget_id(entity, comp_id, field.name, ".z");
                    if let Some(x) = ui.number_edit_row(
                        ix,
                        &format!("{}.x", field.name),
                        v.x as f32,
                        step,
                        None,
                        None,
                        ro,
                        text_state,
                    ) {
                        nv.x = x as f64;
                        changed = true;
                    }
                    if let Some(y) = ui.number_edit_row(
                        iy,
                        &format!("{}.y", field.name),
                        v.y as f32,
                        step,
                        None,
                        None,
                        ro,
                        text_state,
                    ) {
                        nv.y = y as f64;
                        changed = true;
                    }
                    if let Some(z) = ui.number_edit_row(
                        iz,
                        &format!("{}.z", field.name),
                        v.z as f32,
                        step,
                        None,
                        None,
                        ro,
                        text_state,
                    ) {
                        nv.z = z as f64;
                        changed = true;
                    }
                    if changed {
                        pending.push(EditorCommand::SetField {
                            entity,
                            component_id: comp_id.to_string(),
                            field: field.name.to_string(),
                            new_value: DynamicValue::DVec3(DVec3::new(nv.x, nv.y, nv.z)),
                            merge_key: Some(ix),
                        });
                    }
                }
                DynamicValue::Quat(q) => {
                    ui.kv_row(
                        field.name,
                        &format!("({:.2},{:.2},{:.2},{:.2})", q.x, q.y, q.z, q.w),
                    );
                }
                DynamicValue::Color(c) => {
                    ui.color_swatch_row(field.name, *c);
                }
                other => ui.kv_row(field.name, &brief(other)),
            }
        }
        ui.space(4.0);
    }

    let green = v2_math::Color::hex(0x1F4B43);
    if ui.button("Add component", green) {
        text_state.adding_component = !text_state.adding_component;
    } else if text_state.adding_component {
        // Registered enums are field types, not components of their own.
        let structs = types.all_infos().filter(|i| i.kind == ValueKind::Struct);
        for info in structs {
            let present = world.get_reflected(types, entity, info.id).is_some();
            if present || !ui.button(short_name(info.name), v2_math::Color::hex(0x212832)) {
                continue;
            }
            if let Some(ops) = types.ops(info.id) {
                text_state.adding_component = false;
                pending.push(EditorCommand::InsertComponent {
                    entity,
                    component_id: info.id.to_string(),
                    value: (ops.default_dynamic)(),
                });
            }
        }
    }

    if ui.input.mouse_pressed && !ui.clicked_text_field {
        text_state.focused_id = None;
        text_state.buffer.clear();
    }

    pending
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_shown_with_their_length() {
        let entity = |index| {
            let generation = 1;
            DynamicValue::Entity(Some(Entity { index, generation }))
        };
        assert_eq!(brief(&entity(3)), "#3");
        assert_eq!(brief(&DynamicValue::List(Vec::new())), "None");
        let gone = DynamicValue::Entity(None);
        let list = DynamicValue::List(vec![entity(3), entity(17), gone]);
        assert_eq!(brief(&list), "3: #3 #17 None");
    }
}
