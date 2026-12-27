//! Tapes and saves of the running game.

use crate::EditorState;
use std::path::{Path, PathBuf};
use v2_ecs::JsonValue;
use v2_runtime::{GamePlugin, Observation, Tape, write_text};

impl EditorState {
    /// Where the "Record" button puts its tape.
    pub fn tape_path(&self) -> PathBuf {
        self.project_dir.join("replays").join("last.replay.json")
    }

    /// Starts the open scene anew and writes down what the player does.
    pub fn start_recording(&mut self, plugin: &mut dyn GamePlugin) -> Result<(), String> {
        self.stop_play();
        self.enter_play(plugin)?;
        if let Some(play) = &mut self.play_runtime {
            play.record(&self.ctx)?;
            self.recording = true;
            self.last_status = "Recording. Press Record again to stop".into();
        }
        Ok(())
    }

    /// Writes the tape, if there is one, and tells about it. The game goes on.
    pub fn stop_recording(&mut self) -> Option<String> {
        self.recording = false;
        let recorder = self.play_runtime.as_mut()?.recorder.take()?;
        let early = recorder.problem().map(String::from);
        let (tape, path) = (recorder.finish(), self.tape_path());
        if tape.ticks == 0 {
            return Some("Nothing was recorded".into());
        }
        if let Err(e) = write_text(&path, &tape.to_json()) {
            return Some(e);
        }
        let short = path.strip_prefix(&self.project_dir).unwrap_or(&path);
        let done = format!("{} ticks in {}", tape.ticks, Path::display(short));
        Some(early.map_or(done.clone(), |why| format!("{done}, then {why}")))
    }

    /// Starts the open scene anew and plays a tape there. The game goes on from its end.
    pub fn replay(
        &mut self,
        plugin: &mut dyn GamePlugin,
        mut tape: Tape,
        samples: Option<&JsonValue>,
    ) -> Result<Vec<Observation>, String> {
        if let Some(samples) = samples {
            tape.set_samples(samples)?;
        }
        tape.check()?;
        self.stop_play();
        // The language of the tape, as in the player.
        let own = std::mem::replace(&mut self.ctx.language, tape.language.clone());
        let started = self.enter_play(plugin);
        self.ctx.language = own;
        started?;
        let play = self.play_runtime.as_mut().ok_or("the game did not start")?;
        let seen = play.replay(&mut self.ctx, plugin, &tape);
        play.input.release_all();
        if seen.is_err() {
            self.stop_play();
            return seen;
        }
        self.follow_scene();
        self.last_status = format!("Played a tape of {} ticks", tape.ticks);
        seen
    }

    /// Lets the running game go on from a save.
    pub fn load_game(&mut self, slot: &str) -> Result<(), String> {
        let play = self.play_runtime.as_mut().ok_or("call editor.play first")?;
        play.resume_slot(&mut self.ctx, slot)?;
        self.seen_transitions = play.transitions;
        // Its objects are others, also where they have the same handles.
        self.play_bus.clear();
        self.select(None);
        Ok(())
    }
}
