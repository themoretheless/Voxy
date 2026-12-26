//! One private resume slot per content identity. A damaged slot is preserved.
use crate::{
    loader::{LoadedPlayerProject, build_player_registry},
    runtime::StandaloneRuntime,
};
use std::path::Path;
use voxy_player::desktop::slots::{SlotStore, bundled_slot_root_at};

const NAME: &str = "resume";

pub(super) struct Session {
    pub runtime: StandaloneRuntime,
    slots: Option<SlotStore>,
    pub save_failed: bool,
    pub restored: Option<u64>,
}

fn unstarted(bytes: &[u8]) -> Result<(LoadedPlayerProject, voxy_scene::ComponentRegistry), String> {
    let registry = build_player_registry()?;
    let project = LoadedPlayerProject::from_vpak_bytes(bytes, &registry)?;
    Ok((project, registry))
}

impl Session {
    pub(super) fn start(bytes: &[u8], data: Option<&Path>) -> Result<Self, String> {
        let (project, registry) = unstarted(bytes)?;
        let Some(root) = data else {
            let runtime = StandaloneRuntime::start(registry, project, true)?;
            return Ok(Self {
                runtime,
                slots: None,
                save_failed: false,
                restored: None,
            });
        };
        let package = &project
            .packaged
            .as_ref()
            .ok_or("missing package identity")?
            .package;
        let slots = SlotStore::new(bundled_slot_root_at(root, package)?, 1, 16 * 1024 * 1024)?;
        let previous = slots.list().and_then(|list| {
            if list.is_empty() {
                return Ok(None);
            }
            if list[0].name != NAME {
                return Err("unexpected resume slot".to_string());
            }
            slots.read(NAME).map(Some)
        });
        let restored = match previous {
            Ok(None) => {
                let runtime = StandaloneRuntime::start(registry, project, true)?;
                return Ok(Self {
                    runtime,
                    slots: Some(slots),
                    save_failed: false,
                    restored: None,
                });
            }
            Ok(Some(slot)) => {
                StandaloneRuntime::load_bytes(&slot, project, registry).map_err(|e| e.to_string())
            }
            Err(error) => {
                drop(project);
                Err(error)
            }
        };
        match restored {
            Ok(mut runtime) => {
                // Do not inherit keys held in a different process.
                runtime.set_focused(false);
                runtime.set_focused(true);
                let tick = runtime.ticks;
                Ok(Self {
                    runtime,
                    slots: Some(slots),
                    save_failed: false,
                    restored: Some(tick),
                })
            }
            Err(err) => {
                eprintln!("Resume unavailable. Keeping existing slot untouched. {err}");
                let (project, registry) = unstarted(bytes)?;
                let runtime = StandaloneRuntime::start(registry, project, true)?;
                Ok(Self {
                    runtime,
                    slots: None,
                    save_failed: true,
                    restored: None,
                })
            }
        }
    }

    pub(super) fn suspend(&mut self) {
        self.runtime.set_focused(false);
        if let Some(store) = &self.slots {
            let result = self
                .runtime
                .save_bytes()
                .map_err(|e| e.to_string())
                .and_then(|bytes| store.write(NAME, &bytes));
            self.save_failed = result.is_err();
            if let Err(error) = result {
                eprintln!("Game resume save failed. {error}");
            }
        }
    }
}
