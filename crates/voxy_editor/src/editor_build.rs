//! Project-scoped export of the last saved authoring state.
use std::{
    path::PathBuf,
    process::{Child, Command, ExitStatus},
    thread::JoinHandle,
};

use crate::{App, GameHost, desktop_bundle, export_project_package_with_host};

#[derive(Debug)]
pub(super) struct BuiltGame {
    package: PathBuf,
    saves: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct CompiledHost {
    pub(super) factory: crate::GameHostFactory,
    pub(super) revision: blake3::Hash,
}

impl CompiledHost {
    fn program(self) -> Result<PathBuf, String> {
        let path = std::env::current_exe().map_err(|e| e.to_string())?;
        if desktop_bundle::fingerprint(&path).map_err(|e| e.to_string())? != self.revision {
            return Err("Game executable changed. Reopen the current build.".into());
        }
        Ok(path)
    }
}

#[derive(Debug, Default)]
pub(super) struct Build {
    pub(super) compiled: Option<CompiledHost>,
    starting: Option<JoinHandle<Result<Child, String>>>,
    pub(super) project: Option<(PathBuf, PathBuf)>,
    pub(super) player: Option<PathBuf>,
    child: Option<Child>,
    #[cfg(feature = "project-browser")]
    graph: Option<Child>,
    #[cfg(feature = "project-browser")]
    pub(super) graph_error: Option<String>,
    pub(super) launch: Option<Result<ExitStatus, String>>,
    pub(super) worker: Option<JoinHandle<Result<BuiltGame, String>>>,
    pub(super) saves: Option<PathBuf>,
    pub(super) result: Option<Result<PathBuf, String>>,
}

impl App {
    pub(super) fn build_label(&self) -> Option<&'static str> {
        let (_, scene) = self.build.project.as_ref()?;
        if self.authoring.scene_path.as_ref() != Some(scene)
            || self.standalone
            || (self.build.compiled.is_none()
                && (self.behavior_setup.is_some() || self.ui_action_setup.is_some()))
        {
            return None;
        }
        Some(if self.build.worker.is_some() {
            "Building game..."
        } else {
            "Build saved game"
        })
    }

    pub(super) fn package_run_label(&self) -> Option<&'static str> {
        self.build_label()?;
        self.build.player.as_ref()?;
        self.build.result.as_ref()?.as_ref().ok()?;
        Some(
            if self.build.child.is_some() || self.build.starting.is_some() {
                "Game running..."
            } else {
                "Run built game"
            },
        )
    }

    pub(super) fn run_built_game(&mut self) {
        if self.package_run_label() != Some("Run built game") || self.play.playing.is_some() {
            return;
        }
        let (Some(player), Some(Ok(package))) = (&self.build.player, &self.build.result) else {
            return;
        };
        if let Some(host) = self.build.compiled {
            let app = desktop_bundle::destination(package);
            #[cfg(target_os = "macos")]
            let app = app.join("Contents/Resources");
            self.build.launch = None;
            let worker = std::thread::Builder::new()
                .name("voxy-rust-launch".into())
                .spawn(move || {
                    // Use the already trusted Rust application, regardless of
                    // which stock editors and players are installed beside it.
                    Command::new(host.program()?)
                        .arg("--package")
                        .arg(app.join("game.vpak"))
                        .arg("--game")
                        .env_remove("VOXY_EDITOR_LIVE_DIR")
                        .spawn()
                        .map_err(|e| e.to_string())
                });
            match worker {
                Ok(worker) => self.build.starting = Some(worker),
                Err(e) => self.build.launch = Some(Err(e.to_string())),
            }
            self.update_edit_title();
            return;
        }
        // Prefer the installed runtime and the package that will ship.
        // Never execute a binary from the editable project directory.
        let mut command = if self.prefab_smoke.is_none()
            && let Ok(installed) = desktop_bundle::player_path()
            && installed.is_file()
        {
            let app = desktop_bundle::destination(package);
            #[cfg(target_os = "macos")]
            let app = app.join("Contents/Resources");
            let mut command = Command::new(installed);
            command.arg(app.join("game.vpak")).arg("--user-saves");
            command
        } else {
            let mode = if self.prefab_smoke.is_some() {
                "--game-native-smoke"
            } else {
                "--game"
            };
            let mut command = Command::new(player);
            command.arg("--package").arg(package).arg(mode);
            command
        };
        self.build.launch = None;
        match command.spawn() {
            Ok(child) => self.build.child = Some(child),
            Err(error) => self.build.launch = Some(Err(error.to_string())),
        }
        self.update_edit_title();
    }

    // The child owns a separate project document and close prompt. A scene
    // shutdown must never terminate a graph window with unsaved edits.
    #[cfg(feature = "project-browser")]
    pub(super) fn open_animation_graph(&mut self) {
        if self.build_label().is_none()
            || self.build.player.is_none()
            || self.build.compiled.is_some()
            || self.build.graph.is_some()
        {
            return;
        }
        let Some((project, _)) = &self.build.project else {
            return;
        };
        let result = std::env::current_exe().and_then(|editor| {
            Command::new(editor)
                .arg("--animation-graph")
                .arg(project)
                .env_remove("VOXY_EDITOR_LIVE_DIR")
                .spawn()
        });
        self.build.graph_error = None;
        match result {
            Ok(graph) => self.build.graph = Some(graph),
            Err(error) => self.build.graph_error = Some(error.to_string()),
        }
        self.update_edit_title();
    }

    #[cfg(feature = "project-browser")]
    fn poll_animation_graph(&mut self) {
        let Some(child) = &mut self.build.graph else {
            return;
        };
        self.build.graph_error = match child.try_wait() {
            Ok(None) => return,
            Ok(Some(status)) if status.success() => None,
            Ok(Some(status)) => Some(status.to_string()),
            Err(error) => Some(error.to_string()),
        };
        self.build.graph = None;
        self.update_edit_title();
    }

    pub(super) fn finish_package_launch(&mut self) {
        if let Some(worker) = self.build.starting.take() {
            match worker
                .join()
                .unwrap_or_else(|_| Err("Game launch worker panicked".into()))
            {
                Ok(child) => self.build.child = Some(child),
                Err(e) => self.build.launch = Some(Err(e)),
            }
            self.update_edit_title();
        }
    }

    pub(super) fn poll_built_game(&mut self) {
        if self
            .build
            .starting
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            self.finish_package_launch();
        }
        #[cfg(feature = "project-browser")]
        self.poll_animation_graph();
        if let Some(child) = &mut self.build.child {
            let result = match child.try_wait() {
                Ok(None) => return,
                Ok(Some(status)) => Ok(status),
                Err(error) => Err(error.to_string()),
            };
            self.build.child = None;
            self.build.launch = Some(result);
            self.update_edit_title();
        }
    }

    pub(super) fn start_project_build(&mut self) {
        if self.build.worker.is_some() {
            return;
        }
        self.build.launch = None;
        let result = self.queue_project_build();
        self.build.result = result.err().map(Err);
        self.build.saves = None;
        self.update_edit_title();
    }

    fn queue_project_build(&mut self) -> Result<(), String> {
        if self.build_label().is_none()
            || self.play.playing.is_some()
            || self.audio.is_pending()
            || self.editor_file_status().is_some()
            || self.restore_barrier.is_some()
            || self.model_relink.is_some()
            || self.parts_are_building()
        {
            return Err("Build unavailable during the current editor operation.".into());
        }
        let (descriptor, _) = self
            .build
            .project
            .as_ref()
            .ok_or("Missing project descriptor.")?;
        let descriptor = descriptor.clone();
        let compiled = self.build.compiled;
        let mut host = GameHost::new((*self.authoring.authoring_project.registry).clone());
        host.behavior_checkpoints = self.behavior_checkpoints.clone();
        host.ui_action_checkpoints = self.ui_action_checkpoints.clone();
        self.build.worker = Some(
            std::thread::Builder::new()
                .name("voxy-project-build".into())
                .spawn(move || {
                    let root = descriptor.parent().ok_or("Missing project directory.")?;
                    let portable = compiled.is_some()
                        || desktop_bundle::player_path().is_ok_and(|path| path.is_file());
                    let available = |path: &std::path::Path| {
                        path.symlink_metadata()
                            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
                    };
                    let output = (1..=1024)
                        .map(|number| {
                            root.join(if number == 1 {
                                "game.vpak".into()
                            } else {
                                format!("game-{number}.vpak")
                            })
                        })
                        .find(|path| {
                            available(path)
                                && (!portable || available(&desktop_bundle::destination(path)))
                        })
                        .ok_or("No free game package name in the project directory.")?;
                    let (host, runtime) = if let Some(registered) = compiled {
                        let exe = registered.program()?;
                        let host = (registered.factory)().map_err(|e| e.to_string())?;
                        let runtime = (exe, registered.revision, host.components.clone());
                        (host, Some(runtime))
                    } else {
                        (host, None)
                    };
                    export_project_package_with_host(&descriptor, &output, host)
                        .map_err(|error| error.to_string())?;
                    let saves = if portable {
                        let app = desktop_bundle::destination(&output);
                        let (_, saves) = match runtime {
                            Some((exe, revision, schemas)) => desktop_bundle::bundle_with_runtime(
                                &output,
                                &app,
                                &exe,
                                &schemas,
                                Some(revision),
                            ),
                            None => desktop_bundle::bundle_for_editor(&output, &app),
                        }
                        .map_err(|error| {
                            format!("Saved {}. Desktop export failed: {error}", output.display())
                        })?;
                        println!("EDITOR APP BUILT {}", app.display());
                        saves
                    } else {
                        None
                    };
                    Ok(BuiltGame {
                        package: output,
                        saves,
                    })
                })
                .map_err(|error| error.to_string())?,
        );
        Ok(())
    }

    pub(super) fn poll_project_build(&mut self) {
        if self
            .build
            .worker
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            self.finish_project_build();
            self.update_edit_title();
        }
    }

    pub(super) fn finish_project_build(&mut self) {
        if let Some(worker) = self.build.worker.take() {
            let result = worker
                .join()
                .unwrap_or_else(|_| Err("Game build worker panicked.".into()))
                .map(|built| {
                    self.build.saves = built.saves;
                    built.package
                });
            match &result {
                Ok(path) => println!("EDITOR GAME BUILT {}", path.display()),
                Err(error) => eprintln!("EDITOR GAME BUILD FAILED: {error}"),
            }
            self.build.result = Some(result);
        }
    }
}
