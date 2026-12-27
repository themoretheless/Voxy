//! Zero-dependency `#[derive(Reflect)]` procedural macro.
//!
//! Parses named structs, tuple structs, and unit enums directly from `proc_macro::TokenStream`
//! with no `syn`, `quote`, or `proc-macro2`.

extern crate proc_macro;

use proc_macro::{Delimiter, Group, Ident, Literal, Spacing, TokenStream, TokenTree};
use std::fmt::Write as _;

#[proc_macro_derive(Reflect, attributes(reflect))]
pub fn derive_reflect(input: TokenStream) -> TokenStream {
    match expand(input) {
        Ok(src) => src.parse().unwrap_or_else(|e| {
            compile_error(&format!("v2_reflect_derive generated invalid Rust: {e}"))
        }),
        Err(msg) => compile_error(&msg),
    }
}

fn compile_error(msg: &str) -> TokenStream {
    let escaped = escape_str(msg);
    format!("compile_error!(\"{escaped}\");")
        .parse()
        .expect("compile_error syntax is valid")
}

fn escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

#[derive(Default)]
struct TypeAttrs {
    id: Option<String>,
    category: Option<String>,
    persist: bool,
    validate: Option<String>,
    doc: String,
}

#[derive(Default)]
struct FieldAttrs {
    min: Option<f64>,
    max: Option<f64>,
    speed: Option<f64>,
    color: bool,
    entity: bool,
    skip_serialize: bool,
    read_only: bool,
    doc: String,
}

struct FieldSpec {
    name: String,
    index: usize,
    is_tuple: bool,
    ty: String,
    attrs: FieldAttrs,
}

enum ItemKind {
    NamedStruct(Vec<FieldSpec>),
    TupleStruct(Vec<FieldSpec>),
    UnitEnum(Vec<String>),
}

struct ItemSpec {
    name: String,
    attrs: TypeAttrs,
    kind: ItemKind,
}

fn expand(input: TokenStream) -> Result<String, String> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let mut idx = 0;

    let mut type_attrs = TypeAttrs::default();
    while idx < tokens.len() && is_punct(&tokens[idx], '#') {
        idx += 1;
        let group = expect_group(&tokens, &mut idx, Delimiter::Bracket)?;
        parse_type_attr(group, &mut type_attrs)?;
    }

    skip_visibility(&tokens, &mut idx);

    let kw = expect_ident(&tokens, &mut idx)?;
    let kind_kw = kw.to_string();
    let name = expect_ident(&tokens, &mut idx)?.to_string();

    // Reject unsupported generics cleanly.
    if idx < tokens.len() && is_punct(&tokens[idx], '<') {
        return Err(format!(
            "#[derive(Reflect)] does not support generics on `{name}`"
        ));
    }

    let kind = match kind_kw.as_str() {
        "struct" => {
            if idx >= tokens.len() {
                return Err(format!("unexpected end of struct `{name}`"));
            }
            match &tokens[idx] {
                TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                    ItemKind::NamedStruct(parse_named_fields(g)?)
                }
                TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => {
                    ItemKind::TupleStruct(parse_tuple_fields(g)?)
                }
                TokenTree::Punct(p) if p.as_char() == ';' => ItemKind::NamedStruct(Vec::new()),
                _ => return Err(format!("unsupported struct body for `{name}`")),
            }
        }
        "enum" => {
            let group = expect_group(&tokens, &mut idx, Delimiter::Brace)?;
            ItemKind::UnitEnum(parse_unit_enum(group, &name)?)
        }
        other => {
            return Err(format!(
                "#[derive(Reflect)] only supports struct and unit enum, got `{other}`"
            ));
        }
    };

    let spec = ItemSpec {
        name,
        attrs: type_attrs,
        kind,
    };
    Ok(generate_impl(&spec))
}

fn skip_visibility(tokens: &[TokenTree], idx: &mut usize) {
    if *idx < tokens.len() && is_ident(&tokens[*idx], "pub") {
        *idx += 1;
        if *idx < tokens.len()
            && let TokenTree::Group(g) = &tokens[*idx]
            && g.delimiter() == Delimiter::Parenthesis
        {
            *idx += 1;
        }
    }
}

fn expect_ident(tokens: &[TokenTree], idx: &mut usize) -> Result<Ident, String> {
    match tokens.get(*idx) {
        Some(TokenTree::Ident(id)) => {
            *idx += 1;
            Ok(id.clone())
        }
        other => Err(format!("expected identifier, found {other:?}")),
    }
}

fn expect_group<'a>(
    tokens: &'a [TokenTree],
    idx: &mut usize,
    delim: Delimiter,
) -> Result<&'a Group, String> {
    match tokens.get(*idx) {
        Some(TokenTree::Group(g)) if g.delimiter() == delim => {
            *idx += 1;
            Ok(g)
        }
        other => Err(format!("expected {delim:?} group, found {other:?}")),
    }
}

fn is_punct(tt: &TokenTree, ch: char) -> bool {
    matches!(tt, TokenTree::Punct(p) if p.as_char() == ch)
}

fn is_ident(tt: &TokenTree, name: &str) -> bool {
    matches!(tt, TokenTree::Ident(id) if id.to_string() == name)
}

fn parse_string_literal(lit: &Literal) -> Result<String, String> {
    let raw = lit.to_string();
    if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some(x) => out.push(x),
                    None => break,
                }
            } else {
                out.push(c);
            }
        }
        Ok(out)
    } else if let Some(rest) = raw.strip_prefix("r#") {
        let inner = rest.strip_prefix('"').and_then(|s| s.strip_suffix("\"#"));
        Ok(inner.unwrap_or(&raw).to_string())
    } else if let Some(inner) = raw.strip_prefix("r\"").and_then(|s| s.strip_suffix('"')) {
        Ok(inner.to_string())
    } else {
        Err(format!("expected string literal, found `{raw}`"))
    }
}

fn parse_number(tokens: &[TokenTree], idx: &mut usize) -> Result<f64, String> {
    let mut neg = false;
    if *idx < tokens.len() && is_punct(&tokens[*idx], '-') {
        neg = true;
        *idx += 1;
    }
    match tokens.get(*idx) {
        Some(TokenTree::Literal(lit)) => {
            *idx += 1;
            let s = lit.to_string();
            let clean = s
                .trim_end_matches("f32")
                .trim_end_matches("f64")
                .trim_end_matches("i32")
                .trim_end_matches("i64")
                .trim_end_matches("u32")
                .trim_end_matches("u64")
                .trim_end_matches("usize")
                .replace('_', "");
            let v: f64 = clean
                .parse()
                .map_err(|_| format!("invalid number literal `{s}`"))?;
            Ok(if neg { -v } else { v })
        }
        other => Err(format!("expected number literal, found {other:?}")),
    }
}

fn parse_type_attr(group: &Group, attrs: &mut TypeAttrs) -> Result<(), String> {
    let toks: Vec<TokenTree> = group.stream().into_iter().collect();
    if toks.is_empty() {
        return Ok(());
    }
    if is_ident(&toks[0], "doc") {
        if toks.len() >= 3
            && is_punct(&toks[1], '=')
            && let TokenTree::Literal(lit) = &toks[2]
        {
            let line = parse_string_literal(lit)?;
            if !attrs.doc.is_empty() {
                attrs.doc.push('\n');
            }
            attrs.doc.push_str(line.trim());
        }
        return Ok(());
    }
    if !is_ident(&toks[0], "reflect") {
        return Ok(());
    }
    let Some(TokenTree::Group(inner)) = toks.get(1) else {
        return Err("expected #[reflect(...)]".into());
    };
    let items: Vec<TokenTree> = inner.stream().into_iter().collect();
    let mut i = 0;
    while i < items.len() {
        let key = expect_ident(&items, &mut i)?.to_string();
        match key.as_str() {
            "persist" => attrs.persist = true,
            "id" | "category" | "doc" => {
                if !items.get(i).is_some_and(|t| is_punct(t, '=')) {
                    return Err(format!("expected `=` after `{key}`"));
                }
                i += 1;
                let Some(TokenTree::Literal(lit)) = items.get(i) else {
                    return Err(format!("expected string literal after `{key} =`"));
                };
                i += 1;
                let val = parse_string_literal(lit)?;
                match key.as_str() {
                    "id" => attrs.id = Some(val),
                    "category" => attrs.category = Some(val),
                    "doc" => attrs.doc = val,
                    _ => unreachable!(),
                }
            }
            "validate" => {
                if !items.get(i).is_some_and(|t| is_punct(t, '=')) {
                    return Err("expected `=` after `validate`".into());
                }
                i += 1;
                let mut path = String::new();
                while i < items.len() && !is_punct(&items[i], ',') {
                    path.push_str(&items[i].to_string());
                    i += 1;
                }
                if path.is_empty() {
                    return Err("empty validate path".into());
                }
                attrs.validate = Some(path);
            }
            other => {
                return Err(format!("unknown type attribute `#[reflect({other})]`"));
            }
        }
        if i < items.len() && is_punct(&items[i], ',') {
            i += 1;
        }
    }
    Ok(())
}

fn parse_field_attr(group: &Group, attrs: &mut FieldAttrs) -> Result<(), String> {
    let toks: Vec<TokenTree> = group.stream().into_iter().collect();
    if toks.is_empty() {
        return Ok(());
    }
    if is_ident(&toks[0], "doc") {
        if toks.len() >= 3
            && is_punct(&toks[1], '=')
            && let TokenTree::Literal(lit) = &toks[2]
        {
            let line = parse_string_literal(lit)?;
            if !attrs.doc.is_empty() {
                attrs.doc.push('\n');
            }
            attrs.doc.push_str(line.trim());
        }
        return Ok(());
    }
    if !is_ident(&toks[0], "reflect") {
        return Ok(());
    }
    let Some(TokenTree::Group(inner)) = toks.get(1) else {
        return Err("expected #[reflect(...)]".into());
    };
    let items: Vec<TokenTree> = inner.stream().into_iter().collect();
    let mut i = 0;
    while i < items.len() {
        let key = expect_ident(&items, &mut i)?.to_string();
        match key.as_str() {
            "color" => attrs.color = true,
            "entity" => attrs.entity = true,
            "skip_serialize" => attrs.skip_serialize = true,
            "read_only" => attrs.read_only = true,
            "speed" | "min" | "max" => {
                if !items.get(i).is_some_and(|t| is_punct(t, '=')) {
                    return Err(format!("expected `=` after `{key}`"));
                }
                i += 1;
                let v = parse_number(&items, &mut i)?;
                match key.as_str() {
                    "speed" => attrs.speed = Some(v),
                    "min" => attrs.min = Some(v),
                    "max" => attrs.max = Some(v),
                    _ => unreachable!(),
                }
            }
            "range" => {
                if !items.get(i).is_some_and(|t| is_punct(t, '=')) {
                    return Err("expected `=` after `range`".into());
                }
                i += 1;
                let lo = parse_number(&items, &mut i)?;
                // Expect `..=` or `..`.
                if !items.get(i).is_some_and(|t| is_punct(t, '.')) {
                    return Err("expected `..=` in range".into());
                }
                i += 1;
                if items.get(i).is_some_and(|t| is_punct(t, '.')) {
                    i += 1;
                }
                if items.get(i).is_some_and(|t| is_punct(t, '=')) {
                    i += 1;
                }
                let hi = parse_number(&items, &mut i)?;
                attrs.min = Some(lo);
                attrs.max = Some(hi);
            }
            "doc" => {
                if !items.get(i).is_some_and(|t| is_punct(t, '=')) {
                    return Err("expected `=` after `doc`".into());
                }
                i += 1;
                let Some(TokenTree::Literal(lit)) = items.get(i) else {
                    return Err("expected string literal after `doc =`".into());
                };
                i += 1;
                attrs.doc = parse_string_literal(lit)?;
            }
            other => {
                return Err(format!("unknown field attribute `#[reflect({other})]`"));
            }
        }
        if i < items.len() && is_punct(&items[i], ',') {
            i += 1;
        }
    }
    Ok(())
}

fn parse_named_fields(group: &Group) -> Result<Vec<FieldSpec>, String> {
    let toks: Vec<TokenTree> = group.stream().into_iter().collect();
    let mut i = 0;
    let mut fields = Vec::new();
    while i < toks.len() {
        let mut attrs = FieldAttrs::default();
        while i < toks.len() && is_punct(&toks[i], '#') {
            i += 1;
            let g = expect_group(&toks, &mut i, Delimiter::Bracket)?;
            parse_field_attr(g, &mut attrs)?;
        }
        if i >= toks.len() {
            break;
        }
        skip_visibility(&toks, &mut i);
        let name = expect_ident(&toks, &mut i)?.to_string();
        if !toks.get(i).is_some_and(|t| is_punct(t, ':')) {
            return Err(format!("expected `:` after field `{name}`"));
        }
        i += 1;
        let ty = read_type_until_comma(&toks, &mut i);
        fields.push(FieldSpec {
            name,
            index: fields.len(),
            is_tuple: false,
            ty,
            attrs,
        });
        if i < toks.len() && is_punct(&toks[i], ',') {
            i += 1;
        }
    }
    Ok(fields)
}

fn parse_tuple_fields(group: &Group) -> Result<Vec<FieldSpec>, String> {
    let toks: Vec<TokenTree> = group.stream().into_iter().collect();
    let mut i = 0;
    let mut fields = Vec::new();
    while i < toks.len() {
        let mut attrs = FieldAttrs::default();
        while i < toks.len() && is_punct(&toks[i], '#') {
            i += 1;
            let g = expect_group(&toks, &mut i, Delimiter::Bracket)?;
            parse_field_attr(g, &mut attrs)?;
        }
        if i >= toks.len() {
            break;
        }
        skip_visibility(&toks, &mut i);
        let ty = read_type_until_comma(&toks, &mut i);
        let idx = fields.len();
        fields.push(FieldSpec {
            name: idx.to_string(),
            index: idx,
            is_tuple: true,
            ty,
            attrs,
        });
        if i < toks.len() && is_punct(&toks[i], ',') {
            i += 1;
        }
    }
    Ok(fields)
}

fn parse_unit_enum(group: &Group, enum_name: &str) -> Result<Vec<String>, String> {
    let toks: Vec<TokenTree> = group.stream().into_iter().collect();
    let mut i = 0;
    let mut variants = Vec::new();
    while i < toks.len() {
        while i < toks.len() && is_punct(&toks[i], '#') {
            i += 1;
            let _ = expect_group(&toks, &mut i, Delimiter::Bracket)?;
        }
        if i >= toks.len() {
            break;
        }
        let vname = expect_ident(&toks, &mut i)?.to_string();
        if i < toks.len() && !is_punct(&toks[i], ',') {
            // Skip explicit discriminant `= expr`; reject tuple/struct variants cleanly.
            if is_punct(&toks[i], '=') {
                while i < toks.len() && !is_punct(&toks[i], ',') {
                    i += 1;
                }
            } else {
                return Err(format!(
                    "#[derive(Reflect)] enum `{enum_name}::{vname}` must be a unit variant"
                ));
            }
        }
        variants.push(vname);
        if i < toks.len() && is_punct(&toks[i], ',') {
            i += 1;
        }
    }
    Ok(variants)
}

fn read_type_until_comma(toks: &[TokenTree], idx: &mut usize) -> String {
    let mut depth = 0i32;
    let mut out = String::new();
    while *idx < toks.len() {
        let tt = &toks[*idx];
        match tt {
            TokenTree::Punct(p) if p.as_char() == ',' && depth == 0 => break,
            TokenTree::Punct(p) if p.as_char() == '<' => {
                depth += 1;
                out.push('<');
            }
            TokenTree::Punct(p) if p.as_char() == '>' => {
                depth -= 1;
                out.push('>');
            }
            TokenTree::Punct(p) => {
                out.push(p.as_char());
                if p.spacing() == Spacing::Alone && p.as_char() == ',' {
                    out.push(' ');
                }
            }
            other => out.push_str(&other.to_string()),
        }
        *idx += 1;
    }
    out
}

fn field_access(field: &FieldSpec) -> String {
    if field.is_tuple {
        format!("self.{}", field.index)
    } else {
        format!("self.{}", field.name)
    }
}

fn opt_f32_expr(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("Some({x:?}f32)"),
        None => "None".to_string(),
    }
}

fn generate_impl(spec: &ItemSpec) -> String {
    let name = &spec.name;
    let id = spec.attrs.id.as_deref().unwrap_or(name);
    let category = spec.attrs.category.as_deref().unwrap_or("General");
    let persist = spec.attrs.persist;
    let doc = escape_str(&spec.attrs.doc);
    let escaped_id = escape_str(id);
    let escaped_cat = escape_str(category);

    match &spec.kind {
        ItemKind::NamedStruct(fields) | ItemKind::TupleStruct(fields) => {
            generate_struct_impl(name, &escaped_id, &escaped_cat, persist, &doc, spec, fields)
        }
        ItemKind::UnitEnum(variants) => {
            generate_enum_impl(name, &escaped_id, &escaped_cat, persist, &doc, variants)
        }
    }
}

fn generate_struct_impl(
    name: &str,
    id: &str,
    category: &str,
    persist: bool,
    doc: &str,
    spec: &ItemSpec,
    fields: &[FieldSpec],
) -> String {
    let mut field_infos = String::new();
    let mut to_dyn = String::new();
    let mut apply_dyn = String::new();
    let mut get_field = String::new();
    let mut set_field = String::new();
    let mut visit_ent = String::new();

    for f in fields {
        let acc = field_access(f);
        let fname = escape_str(&f.name);
        let fdoc = escape_str(&f.attrs.doc);
        let ty = &f.ty;
        let min_expr = opt_f32_expr(f.attrs.min);
        let max_expr = opt_f32_expr(f.attrs.max);
        let speed_expr = opt_f32_expr(f.attrs.speed);

        let _ = writeln!(
            field_infos,
            "                ::v2_ecs::FieldInfo {{\n\
             \x20                   name: \"{fname}\",\n\
             \x20                   kind: <{ty} as ::v2_ecs::Reflect>::value_kind(),\n\
             \x20                   variants: <{ty} as ::v2_ecs::Reflect>::type_info().variants,\n\
             \x20                   meta: ::v2_ecs::FieldMeta {{\n\
             \x20                       min: {min_expr},\n\
             \x20                       max: {max_expr},\n\
             \x20                       speed: {speed_expr},\n\
             \x20                       color: {},\n\
             \x20                       entity_ref: {},\n\
             \x20                       skip_serialize: {},\n\
             \x20                       read_only: {},\n\
             \x20                       doc: \"{fdoc}\",\n\
             \x20                   }},\n\
             \x20               }},",
            f.attrs.color, f.attrs.entity, f.attrs.skip_serialize, f.attrs.read_only
        );

        if !f.attrs.skip_serialize {
            let _ = writeln!(
                to_dyn,
                "        map.insert(\"{fname}\".to_string(), ::v2_ecs::Reflect::to_dynamic(&{acc}));"
            );
        }
        let _ = writeln!(
            apply_dyn,
            "            if let Some(v) = map.get(\"{fname}\") {{\n\
             \x20               ::v2_ecs::Reflect::apply_dynamic(&mut {acc}, v)?;\n\
             \x20           }}"
        );
        let _ = writeln!(
            get_field,
            "            \"{fname}\" => Some(::v2_ecs::Reflect::to_dynamic(&{acc})),"
        );
        let _ = writeln!(
            set_field,
            "            \"{fname}\" => ::v2_ecs::Reflect::apply_dynamic(&mut {acc}, value),"
        );
        if f.attrs.entity {
            let _ = writeln!(
                visit_ent,
                "        ::v2_ecs::visit_entity_field(&mut {acc}, f);"
            );
        }
    }

    let validate_body = match &spec.attrs.validate {
        Some(path) => format!("        {path}(self)\n"),
        None => "        Ok(())\n".to_string(),
    };

    format!(
        "impl ::v2_ecs::Reflect for {name} {{\n\
         \x20   fn type_info() -> ::v2_ecs::TypeInfo {{\n\
         \x20       ::v2_ecs::TypeInfo {{\n\
         \x20           id: \"{id}\",\n\
         \x20           name: \"{name}\",\n\
         \x20           category: \"{category}\",\n\
         \x20           persist: {persist},\n\
         \x20           doc: \"{doc}\",\n\
         \x20           kind: ::v2_ecs::ValueKind::Struct,\n\
         \x20           variants: &[],\n\
         \x20           fields: vec![\n{field_infos}\x20           ],\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   fn value_kind() -> ::v2_ecs::ValueKind {{\n\
         \x20       ::v2_ecs::ValueKind::Struct\n\
         \x20   }}\n\
         \x20   fn to_dynamic(&self) -> ::v2_ecs::DynamicValue {{\n\
         \x20       let mut map = ::std::collections::BTreeMap::new();\n{to_dyn}\
         \x20       ::v2_ecs::DynamicValue::Map(map)\n\
         \x20   }}\n\
         \x20   fn apply_dynamic(&mut self, value: &::v2_ecs::DynamicValue) -> Result<(), ::v2_ecs::ReflectError> {{\n\
         \x20       if let ::v2_ecs::DynamicValue::Map(map) = value {{\n{apply_dyn}\
         \x20           Ok(())\n\
         \x20       }} else {{\n\
         \x20           Err(::v2_ecs::ReflectError::TypeMismatch(\"expected map/struct for {name}\"))\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   fn get_field(&self, name: &str) -> Option<::v2_ecs::DynamicValue> {{\n\
         \x20       match name {{\n{get_field}\
         \x20           _ => None,\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   fn set_field(&mut self, name: &str, value: &::v2_ecs::DynamicValue) -> Result<(), ::v2_ecs::ReflectError> {{\n\
         \x20       match name {{\n{set_field}\
         \x20           _ => Err(::v2_ecs::ReflectError::UnknownField(name.to_string())),\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   fn visit_entities(&mut self, f: &mut dyn FnMut(&mut ::v2_ecs::Entity)) {{\n{visit_ent}\
         \x20       let _ = f;\n\
         \x20   }}\n\
         \x20   fn validate(&mut self) -> Result<(), String> {{\n{validate_body}\
         \x20   }}\n\
         }}\n"
    )
}

fn generate_enum_impl(
    name: &str,
    id: &str,
    category: &str,
    persist: bool,
    doc: &str,
    variants: &[String],
) -> String {
    let mut variant_strs = String::new();
    let mut to_match = String::new();
    let mut from_match = String::new();
    for v in variants {
        let ev = escape_str(v);
        let _ = write!(variant_strs, "\"{ev}\", ");
        let _ = writeln!(
            to_match,
            "            Self::{v} => ::v2_ecs::DynamicValue::String(\"{ev}\".to_string()),"
        );
        let _ = writeln!(from_match, "            \"{ev}\" => Self::{v},");
    }
    format!(
        "impl ::v2_ecs::Reflect for {name} {{\n\
         \x20   fn type_info() -> ::v2_ecs::TypeInfo {{\n\
         \x20       ::v2_ecs::TypeInfo {{\n\
         \x20           id: \"{id}\",\n\
         \x20           name: \"{name}\",\n\
         \x20           category: \"{category}\",\n\
         \x20           persist: {persist},\n\
         \x20           doc: \"{doc}\",\n\
         \x20           kind: ::v2_ecs::ValueKind::Enum,\n\
         \x20           variants: &[{variant_strs}],\n\
         \x20           fields: Vec::new(),\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   fn value_kind() -> ::v2_ecs::ValueKind {{\n\
         \x20       ::v2_ecs::ValueKind::Enum\n\
         \x20   }}\n\
         \x20   fn to_dynamic(&self) -> ::v2_ecs::DynamicValue {{\n\
         \x20       match self {{\n{to_match}\
         \x20       }}\n\
         \x20   }}\n\
         \x20   fn apply_dynamic(&mut self, value: &::v2_ecs::DynamicValue) -> Result<(), ::v2_ecs::ReflectError> {{\n\
         \x20       if let ::v2_ecs::DynamicValue::String(s) = value {{\n\
         \x20           *self = match s.as_str() {{\n{from_match}\
         \x20               other => return Err(::v2_ecs::ReflectError::InvalidValue(format!(\"unknown {name} variant `{{other}}`\"))),\n\
         \x20           }};\n\
         \x20           Ok(())\n\
         \x20       }} else {{\n\
         \x20           Err(::v2_ecs::ReflectError::TypeMismatch(\"expected string for enum {name}\"))\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n"
    )
}
