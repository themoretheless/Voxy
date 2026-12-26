use crate::{UiContext, UiTextState};
use v2_ecs::{CommandBus, DynamicValue, EditorCommand, Entity, TypeRegistry, World};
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

/// Automatically draws every reflected component on `entity` and routes mutations through `CommandBus`.
pub fn draw_entity_inspector(
    ui: &mut UiContext,
    text_state: &mut UiTextState,
    world: &mut World,
    types: &TypeRegistry,
    bus: &mut CommandBus,
    entity: Entity,
) {
    if !world.is_alive(entity) {
        ui.label("No entity selected", v2_math::Color::hex(0x8B949E));
        return;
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
        let Some(DynamicValue::Map(map)) = world.get_reflected(types, entity, comp_id) else {
            continue;
        };

        let tag = if info.persist { " [P]" } else { "" };
        ui.section_header(&format!("{}{}", short_name(info.name), tag));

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
                DynamicValue::Entity(Some(e)) => {
                    ui.kv_row(field.name, &format!("#{}", e.index));
                }
                DynamicValue::Entity(None) | DynamicValue::Null => {
                    ui.kv_row(field.name, "None");
                }
                _ => {
                    ui.kv_row(field.name, "<composite>");
                }
            }
        }
        ui.space(4.0);
    }

    if ui.input.mouse_pressed && !ui.clicked_text_field {
        text_state.focused_id = None;
        text_state.buffer.clear();
    }

    for cmd in pending {
        let _ = bus.apply(world, types, cmd);
    }
}
