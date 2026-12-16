//! Animation request extraction moved out of the viewport draw module.
use crate::*;

impl App {
    pub(crate) fn collect_animation_requests(
        &self,
        styles: &frame_styles::FrameStyles,
    ) -> Vec<animated_models::Request> {
        self.extraction
            .instances()
            .iter()
            .filter_map(|instance| {
                if styles.parts.contains_key(&instance.owner) {
                    return None;
                }
                let published = self
                    .graphics
                    .as_ref()?
                    .models
                    .get(&instance.component.asset)?;
                let model = published.animated_model.as_ref()?.clone();
                let settings = self
                    .scene
                    .component::<ModelAnimation>(instance.owner)
                    .ok()
                    .flatten()
                    .cloned()
                    .unwrap_or(ModelAnimation {
                        clip: (!model.animations.is_empty()).then_some(0),
                        speed: 1.0,
                        ..ModelAnimation::default()
                    });
                let frame = if self.play.playing.is_some() || self.standalone {
                    self.playing_frame(instance.owner, &model)
                } else if let Some(preview) =
                    self.preview_animation_frame(instance.owner, &model, &settings)
                {
                    Some(preview)
                } else if !settings.morph_weights.is_empty() {
                    match self.graphics.as_ref()?.animated_models.authoring_frame(
                        instance.owner,
                        &model,
                        &settings,
                    ) {
                        Ok(frame) => Some(frame),
                        Err(error) => {
                            eprintln!(
                                "MODEL AUTHORING retained previous frame for {:?}: {error}",
                                instance.owner
                            );
                            None
                        }
                    }
                } else {
                    return None;
                };
                Some(animated_models::Request {
                    publication: published.publication.clone(),
                    owner: instance.owner,
                    frame,
                    model,
                    settings,
                    lod: published.animated_lod.clone(),
                    textures: published.animated_textures.clone(),
                    texture_storage: published._images.clone(),
                })
            })
            .collect()
    }
}
