//! Scene design MCP tools over one `.scene.json` (voxy_scene::SceneDocument).
//! Edits live in session memory with undo/redo until `scene_save`.
use base64::Engine as _;
use image::ImageEncoder as _;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    path::{Path, PathBuf},
};
use voxy_scene::{ComponentRegistry, ObjectId, SceneDocument, SceneHistory, SceneObject};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const LIMIT: usize = 8 * 1024 * 1024;
const CAPACITY: usize = 4096;
const PROTOCOL: &str = "2025-06-18";

pub struct Server {
    scene_path: PathBuf,
    dir: PathBuf,
    registry: ComponentRegistry,
    history: SceneHistory,
    saved: SceneDocument,
    disk: Vec<u8>,
    revision: u64,
    initialized: bool,
}

fn decode<T: serde::de::DeserializeOwned>(v: Value) -> Result<T> {
    Ok(serde_json::from_value(v)?)
}
fn digest(scene: &SceneDocument) -> Result<String> {
    Ok(blake3::hash(&serde_json::to_vec(scene)?).to_hex()[..16].to_owned())
}
fn read_disk(path: &Path) -> Result<Vec<u8>> {
    let bytes = fs::read(path)?;
    if bytes.len() > LIMIT {
        return Err("scene file exceeds 8 MiB".into());
    }
    Ok(bytes)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Guard {
    expected_revision: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Apply {
    expected_revision: u64,
    edits: Vec<Edit>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Edit {
    /// New object; omitted fields default (identity transform, active, no parent).
    Create {
        id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        parent: Option<String>,
        #[serde(default)]
        translation: Option<[f32; 3]>,
        #[serde(default)]
        rotation: Option<[f32; 4]>,
        #[serde(default)]
        scale: Option<[f32; 3]>,
        #[serde(default)]
        components: BTreeMap<String, Value>,
    },
    Remove {
        id: String,
    },
    Transform {
        id: String,
        #[serde(default)]
        translation: Option<[f32; 3]>,
        #[serde(default)]
        rotation: Option<[f32; 4]>,
        #[serde(default)]
        rotation_euler_degrees: Option<[f32; 3]>,
        #[serde(default)]
        scale: Option<[f32; 3]>,
    },
    Rename {
        id: String,
        name: String,
    },
    Reparent {
        id: String,
        parent: Option<String>,
    },
    Active {
        id: String,
        active: bool,
    },
    SetComponent {
        id: String,
        key: String,
        value: Value,
    },
    RemoveComponent {
        id: String,
        key: String,
    },
}
fn object<'a>(scene: &'a mut SceneDocument, id: &str) -> Result<&'a mut SceneObject> {
    scene
        .objects
        .iter_mut()
        .find(|o| o.id.0 == id)
        .ok_or_else(|| format!("unknown object id: {id}").into())
}

impl Server {
    pub fn open(path: &Path) -> Result<Self> {
        let scene_path = path.canonicalize()?;
        let dir = scene_path
            .parent()
            .ok_or("scene has no directory")?
            .to_owned();
        let registry = voxy_editor::editor_component_registry()?;
        let disk = read_disk(&scene_path)?;
        let scene = SceneDocument::from_json(std::str::from_utf8(&disk)?)?;
        let history = SceneHistory::new(scene.clone(), &registry, CAPACITY, 64, 8 * LIMIT)?;
        Ok(Self {
            scene_path,
            dir,
            registry,
            history,
            saved: scene,
            disk,
            revision: 0,
            initialized: false,
        })
    }
    fn scene(&self) -> &SceneDocument {
        self.history.current()
    }
    fn guard(&self, revision: u64) -> Result<()> {
        if revision != self.revision {
            return Err(format!(
                "stale revision {revision}; current is {}; call scene_get",
                self.revision
            )
            .into());
        }
        Ok(())
    }
    fn disk_changed(&self) -> bool {
        read_disk(&self.scene_path).map_or(true, |b| b != self.disk)
    }
    fn validate(&self, scene: &SceneDocument) -> Result<()> {
        let loaded = scene.load(&self.registry, CAPACITY)?;
        for o in &scene.objects {
            loaded
                .graph
                .world_matrix(loaded.resolve(&o.id).ok_or("missing node")?)?;
            if let Some(m) = o.components.get("editor.model.v1") {
                let id = m.as_str().ok_or("editor.model.v1 must be a string")?;
                super::render::model_source(&self.dir, id)?;
            }
        }
        Ok(())
    }
    fn header(&self) -> Result<Value> {
        Ok(json!({
            "scene_path": self.scene_path, "revision": self.revision,
            "scene_hash": digest(self.scene())?,
            "dirty": self.scene() != &self.saved,
            "disk_changed_externally": self.disk_changed(),
            "object_count": self.scene().objects.len(),
        }))
    }
    /// Per-object derived data: world transform, effective activity, children.
    fn describe(&self, filter: impl Fn(&SceneObject) -> bool, full: bool) -> Result<Vec<Value>> {
        let scene = self.scene();
        let loaded = scene.load(&self.registry, CAPACITY)?;
        let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for o in &scene.objects {
            if let Some(p) = &o.parent {
                children.entry(p.0.as_str()).or_default().push(&o.id.0);
            }
        }
        let mut out = Vec::new();
        for o in scene.objects.iter().filter(|o| filter(o)) {
            let node = loaded.resolve(&o.id).ok_or("missing node")?;
            let (s, r, t) = loaded
                .graph
                .world_matrix(node)?
                .to_scale_rotation_translation();
            let (ex, ey, ez) = r.to_euler(glam::EulerRot::YXZ);
            let mut v = json!({
                "id": o.id.0, "name": o.name,
                "parent": o.parent.as_ref().map(|p| &p.0),
                "children": children.get(o.id.0.as_str()).cloned().unwrap_or_default(),
                "active": o.active,
                "active_in_hierarchy": loaded.graph.active_in_hierarchy(node).unwrap_or(false),
                "local": {"translation": o.translation, "rotation": o.rotation, "scale": o.scale},
                "world": {"translation": t.to_array(), "rotation": r.to_array(), "scale": s.to_array(),
                          "euler_yxz_degrees": [ey.to_degrees(), ex.to_degrees(), ez.to_degrees()]},
            });
            if full {
                v["components"] = json!(o.components);
            } else {
                v["component_keys"] = json!(o.components.keys().collect::<Vec<_>>());
            }
            out.push(v);
        }
        Ok(out)
    }
    fn tree(&self) -> Value {
        use std::fmt::Write as _;
        fn walk(scene: &SceneDocument, parent: Option<&ObjectId>, depth: usize, out: &mut String) {
            for o in scene.objects.iter().filter(|o| o.parent.as_ref() == parent) {
                let keys: Vec<_> = o.components.keys().map(String::as_str).collect();
                let _ = writeln!(
                    out,
                    "{}{} [{}]{} t={:?} {}",
                    "  ".repeat(depth),
                    o.name,
                    o.id.0,
                    if o.active { "" } else { " (inactive)" },
                    o.translation,
                    keys.join(",")
                );
                walk(scene, Some(&o.id), depth + 1, out);
            }
        }
        let mut s = String::new();
        walk(self.scene(), None, 0, &mut s);
        json!(s)
    }
    fn apply(&mut self, args: Apply) -> Result<Value> {
        self.guard(args.expected_revision)?;
        if args.edits.is_empty() || args.edits.len() > 256 {
            return Err("apply requires 1..256 edits".into());
        }
        let mut c = self.scene().clone();
        for edit in args.edits {
            match edit {
                Edit::Create {
                    id,
                    name,
                    parent,
                    translation,
                    rotation,
                    scale,
                    components,
                } => {
                    if c.objects.iter().any(|o| o.id.0 == id) {
                        return Err(format!("object id already exists: {id}").into());
                    }
                    c.objects.push(SceneObject {
                        name: name.unwrap_or_else(|| id.clone()),
                        id: ObjectId(id),
                        parent: parent.map(ObjectId),
                        active: true,
                        translation: translation.unwrap_or([0.; 3]),
                        precise_translation_bits: None,
                        rotation: rotation.unwrap_or([0., 0., 0., 1.]),
                        scale: scale.unwrap_or([1.; 3]),
                        components,
                    });
                }
                Edit::Remove { id } => {
                    object(&mut c, &id)?;
                    let mut removed = BTreeSet::from([id]);
                    loop {
                        let before = removed.len();
                        for o in &c.objects {
                            if o.parent.as_ref().is_some_and(|p| removed.contains(&p.0)) {
                                removed.insert(o.id.0.clone());
                            }
                        }
                        if removed.len() == before {
                            break;
                        }
                    }
                    c.objects.retain(|o| !removed.contains(&o.id.0));
                }
                Edit::Transform {
                    id,
                    translation,
                    rotation,
                    rotation_euler_degrees,
                    scale,
                } => {
                    let o = object(&mut c, &id)?;
                    if let Some(v) = translation {
                        o.translation = v;
                        o.precise_translation_bits = None;
                    }
                    if let Some(v) = rotation {
                        o.rotation = glam::Quat::from_array(v).normalize().to_array();
                    }
                    if let Some([y, x, z]) = rotation_euler_degrees {
                        o.rotation = glam::Quat::from_euler(
                            glam::EulerRot::YXZ,
                            y.to_radians(),
                            x.to_radians(),
                            z.to_radians(),
                        )
                        .to_array();
                    }
                    if let Some(v) = scale {
                        o.scale = v;
                    }
                }
                Edit::Rename { id, name } => object(&mut c, &id)?.name = name,
                Edit::Reparent { id, parent } => {
                    object(&mut c, &id)?.parent = parent.map(ObjectId);
                }
                Edit::Active { id, active } => object(&mut c, &id)?.active = active,
                Edit::SetComponent { id, key, value } => {
                    object(&mut c, &id)?.components.insert(key, value);
                }
                Edit::RemoveComponent { id, key } => {
                    object(&mut c, &id)?
                        .components
                        .remove(&key)
                        .ok_or_else(|| format!("{id} has no component {key}"))?;
                }
            }
        }
        self.validate(&c)?;
        if self.history.commit(c, &self.registry)? {
            self.revision += 1;
        }
        self.header()
    }
    fn render(&self, args: Value) -> Result<Value> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Args {
            #[serde(default)]
            size: Option<u32>,
            #[serde(default)]
            camera: Option<super::render::CameraOverride>,
        }
        let args: Args = decode(args)?;
        let size = args.size.unwrap_or(768).clamp(128, 2048) / 64 * 64;
        let out =
            super::render::render(self.scene(), &self.registry, &self.dir, args.camera, size)?;
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png).write_image(
            &out.rgb,
            size,
            size,
            image::ExtendedColorType::Rgb8,
        )?;
        let mut meta = out.info;
        meta["revision"] = json!(self.revision);
        meta["size"] = json!(size);
        Ok(json!({"content":[
            {"type":"text","text":serde_json::to_string_pretty(&meta)?},
            {"type":"image","mimeType":"image/png","data":base64::engine::general_purpose::STANDARD.encode(&png)}
        ],"structuredContent":meta,"isError":false}))
    }
    #[allow(clippy::too_many_lines)] // Flat dispatch over the tool names.
    fn call(&mut self, params: &Value) -> Result<Value> {
        let name = params["name"].as_str().ok_or("missing tool name")?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let value = match name {
            "scene_get" => {
                let mut v = self.header()?;
                v["tree"] = self.tree();
                if args["include_document"].as_bool().unwrap_or(false) {
                    v["document"] = json!(self.scene());
                }
                v
            }
            "scene_objects" => {
                let ids: Option<BTreeSet<String>> =
                    args.get("ids").map(|v| decode(v.clone())).transpose()?;
                let name_q = args["name_contains"].as_str().map(str::to_lowercase);
                let comp = args["component"].as_str();
                let full = args["full"].as_bool().unwrap_or(true);
                let objects = self.describe(
                    |o| {
                        ids.as_ref().is_none_or(|s| s.contains(&o.id.0))
                            && name_q
                                .as_ref()
                                .is_none_or(|q| o.name.to_lowercase().contains(q))
                            && comp.is_none_or(|k| o.components.contains_key(k))
                    },
                    full,
                )?;
                json!({"revision": self.revision, "count": objects.len(), "objects": objects})
            }
            "scene_components" => json!({
                "registered": ["editor.model.v1","editor.material.v1","editor.camera.v1","editor.light.v1","scene.fog.v1"],
                "examples": {
                    "editor.model.v1": "\"cube\" | \"plane\" | \"sphere\" | asset id from assets.json | relative path to .obj",
                    "editor.material.v1": {"tint":[0.8,0.2,0.2,1.0],"lit":true},
                    "editor.camera.v1": {"legacy":false,"perspective":true,"target":[0,0,0],"distance":8,"yaw":0.6,"pitch":0.4},
                },
                "in_use": self.scene().objects.iter().flat_map(|o| o.components.iter())
                    .map(|(k, v)| (k.clone(), v.clone())).collect::<BTreeMap<_, _>>(),
            }),
            "scene_apply" => {
                let mut v = self.apply(decode(args)?)?;
                v["tree"] = self.tree();
                v
            }
            "scene_undo" | "scene_redo" => {
                let g: Guard = decode(args)?;
                self.guard(g.expected_revision)?;
                let changed = if name == "scene_undo" {
                    self.history.undo()
                } else {
                    self.history.redo()
                };
                if changed {
                    self.revision += 1;
                }
                let mut v = self.header()?;
                v["changed"] = json!(changed);
                v["tree"] = self.tree();
                v
            }
            "scene_save" => {
                let g: Guard = decode(args.clone())?;
                self.guard(g.expected_revision)?;
                if self.disk_changed() && !args["overwrite_external"].as_bool().unwrap_or(false) {
                    return Err(
                        "file changed on disk since load; scene_reload or pass overwrite_external"
                            .into(),
                    );
                }
                let scene = self.scene().clone();
                voxy_scene::save_scene_file(
                    &self.scene_path,
                    &scene,
                    &self.registry,
                    CAPACITY,
                    LIMIT,
                )?;
                self.disk = read_disk(&self.scene_path)?;
                self.saved = scene;
                self.header()?
            }
            "scene_reload" => {
                if self.scene() != &self.saved
                    && !args["discard_unsaved"].as_bool().unwrap_or(false)
                {
                    return Err("unsaved edits; pass discard_unsaved:true".into());
                }
                let fresh = Server::open(&self.scene_path)?;
                self.history = fresh.history;
                self.saved = fresh.saved;
                self.disk = fresh.disk;
                self.revision += 1;
                let mut v = self.header()?;
                v["tree"] = self.tree();
                v
            }
            "scene_render" => return self.render(args),
            _ => return Err(format!("unknown tool {name}").into()),
        };
        Ok(
            json!({"content":[{"type":"text","text":serde_json::to_string_pretty(&value)?}],"structuredContent":value,"isError":false}),
        )
    }
    pub fn dispatch(&mut self, request: &Value) -> Value {
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let error = |code: i64, message: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}});
        let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
        let result = match request["method"].as_str().unwrap_or("") {
            "initialize" => {
                self.initialized = true;
                let version = params["protocolVersion"].as_str().unwrap_or(PROTOCOL);
                json!({"protocolVersion":version,"capabilities":{"tools":{}},
                    "serverInfo":{"name":"voxy-scene","version":"0.2.0"},
                    "instructions":"Voxy scene designer. Start with scene_get (tree + revision). Read full data with scene_objects (local+world transforms, components, hierarchy). Edit atomically with scene_apply using expected_revision. Look with scene_render (PNG + per-object screen positions). Edits are in memory until scene_save; scene_get reports disk_changed_externally when the editor rewrote the file — use scene_reload."})
            }
            "ping" => json!({}),
            "tools/list" if self.initialized => tools(),
            "tools/call" if self.initialized => match self.call(&params) {
                Ok(v) => v,
                Err(e) => json!({"content":[{"type":"text","text":e.to_string()}],"isError":true}),
            },
            "tools/list" | "tools/call" => return error(-32000, "Initialize first"),
            _ => return error(-32601, "Method not found"),
        };
        json!({"jsonrpc":"2.0","id":id,"result":result})
    }
}

fn tools() -> Value {
    let guard = json!({"type":"object","properties":{"expected_revision":{"type":"integer"}},"required":["expected_revision"]});
    let v3 = json!({"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3});
    let v4 = json!({"type":"array","items":{"type":"number"},"minItems":4,"maxItems":4});
    let edit = json!({"type":"object","description":"op: create{id,name?,parent?,translation?,rotation?,scale?,components?} | remove{id} (subtree) | transform{id,translation?,rotation?(quat xyzw),rotation_euler_degrees?([yaw,pitch,roll]),scale?} | rename{id,name} | reparent{id,parent|null} | active{id,active} | set_component{id,key,value} | remove_component{id,key}",
        "properties":{"op":{"type":"string","enum":["create","remove","transform","rename","reparent","active","set_component","remove_component"]},
            "id":{"type":"string"},"name":{"type":"string"},"parent":{"type":["string","null"]},
            "translation":v3,"rotation":v4,"rotation_euler_degrees":v3,"scale":v3,
            "active":{"type":"boolean"},"key":{"type":"string"},"value":{},"components":{"type":"object"}},
        "required":["op","id"]});
    json!({"tools":[
        {"name":"scene_get","description":"Scene summary: revision, hash, dirty, external-change flag and an indented hierarchy tree. include_document:true adds the raw SceneDocument JSON.",
         "inputSchema":{"type":"object","properties":{"include_document":{"type":"boolean"}}},"annotations":{"readOnlyHint":true}},
        {"name":"scene_objects","description":"Full data per object: local and world transform (incl. euler), parent/children, effective activity, components. Filter by ids, name_contains, component key; full:false lists only component keys.",
         "inputSchema":{"type":"object","properties":{"ids":{"type":"array","items":{"type":"string"}},"name_contains":{"type":"string"},"component":{"type":"string"},"full":{"type":"boolean"}}},"annotations":{"readOnlyHint":true}},
        {"name":"scene_components","description":"Registered component schemas with examples, plus every component value currently in use.",
         "inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true}},
        {"name":"scene_apply","description":"Apply 1..256 edits atomically (all or nothing, validated against the editor component registry).",
         "inputSchema":{"type":"object","properties":{"expected_revision":{"type":"integer"},"edits":{"type":"array","items":edit}},"required":["expected_revision","edits"]}},
        {"name":"scene_undo","description":"Undo last change.","inputSchema":guard},
        {"name":"scene_redo","description":"Redo.","inputSchema":guard},
        {"name":"scene_save","description":"Atomically write the scene file. Refuses if the file changed on disk unless overwrite_external.",
         "inputSchema":{"type":"object","properties":{"expected_revision":{"type":"integer"},"overwrite_external":{"type":"boolean"}},"required":["expected_revision"]}},
        {"name":"scene_reload","description":"Re-read the scene file from disk (e.g. after the editor saved). discard_unsaved:true drops in-memory edits.",
         "inputSchema":{"type":"object","properties":{"discard_unsaved":{"type":"boolean"}}}},
        {"name":"scene_render","description":"Offscreen render of the in-memory scene: PNG plus camera and per-object screen pixel/depth data. Camera: optional override {eye,target,fov_degrees}, else active editor.camera.v1, else auto-frame.",
         "inputSchema":{"type":"object","properties":{"size":{"type":"integer","minimum":128,"maximum":2048},
            "camera":{"type":"object","properties":{"eye":v3,"target":v3,"fov_degrees":{"type":"number"}},"required":["eye","target"]}}},"annotations":{"readOnlyHint":true}}
    ]})
}
