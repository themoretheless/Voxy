//! One row for each size of a part, with its allowed values.
use super::*;
use crate::app::part_sizes::PAGE;

impl Panels {
    pub(super) fn build_part_sizes(
        &mut self,
        batch: &mut SpriteBatch,
        page: usize,
        playing: bool,
        field: Option<(usize, &str)>,
        [left, width]: [f32; 2],
        size: Vec2,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let part = self.part.clone().unwrap_or_default();
        let pages = part.rows.len().div_ceil(PAGE).max(1);
        // The selection can move to a part with fewer sizes.
        let page = page.min(pages - 1);
        let note = if let Some(error) = &part.error {
            error
        } else if part.rows.is_empty() {
            "This model has no part file"
        } else {
            ""
        };
        self.text(batch, note, Vec2::new(left + 10., 134.), width - 16., size)?;
        let reset: f32 = self.measure("Reset");
        let reset = reset.ceil() + 12.;
        for (line, (index, row)) in part
            .rows
            .iter()
            .enumerate()
            .skip(page * PAGE)
            .take(PAGE)
            .enumerate()
        {
            let y = 116. + line as f32 * 26.;
            let resets = row.changed && !playing;
            let width = width - if resets { reset + 12. } else { 8. };
            let typed = field.filter(|(id, _)| *id == index);
            let value = typed.map_or_else(|| row.size.value.to_string(), |(_, text)| text.into());
            let mut label = format!("{}: {value}", row.size.name);
            let limits = format!("{label}   {}..{}", row.size.least, row.size.most);
            // Half a limit would look like another limit.
            let needed: f32 = self.measure(&limits);
            if needed <= width - 8. {
                label = limits;
            }
            self.text(
                batch,
                &label,
                Vec2::new(left + 10., y + 18.),
                width - 8.,
                size,
            )?;
            self.regions
                .push(([left + 4., y, width, 25.], Action::Field(index)));
            if resets {
                let rect = [left + 4. + width + 4., y, reset, 25.];
                Self::solid(batch, rect, size, [0.18, 0.24, 0.3, 1.0])?;
                self.text(
                    batch,
                    "Reset",
                    Vec2::new(rect[0] + 6., y + 18.),
                    reset - 12.,
                    size,
                )?;
                self.regions.push((rect, Action::ResetField(index)));
            }
        }
        let y = 116. + PAGE as f32 * 26.;
        let status = if part.building { "Building… " } else { "" };
        let next = if pages > 1 {
            self.regions.push((
                [left + 4., y, width - 8., 25.],
                Action::PartSizes((page + 1) % pages),
            ));
            format!("More sizes ({} of {pages})", page + 1)
        } else {
            String::new()
        };
        self.text(
            batch,
            &format!("{status}{next}"),
            Vec2::new(left + 10., y + 18.),
            width - 16.,
            size,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::part_sizes::{Row, View};
    use voxy_part::Size;

    fn view(count: usize) -> View {
        let names = ["width", "depth", "height", "wall", "screw"];
        let row = |index: usize| Row {
            size: Size {
                name: names
                    .get(index)
                    .map_or_else(|| format!("size {index}"), |name| (*name).into()),
                value: 40.5,
                least: 20.,
                most: 120.,
                whole: false,
            },
            changed: index.is_multiple_of(2),
        };
        View {
            rows: (0..count).map(row).collect(),
            ..View::default()
        }
    }

    fn draw(panels: &mut Panels, page: usize, size: Vec2) -> Vec<Action> {
        let document = SceneDocument::from_json(r#"{"version":1,"objects":[{"id":"part","parent":null,"name":"Part","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"editor.model.v1":"part"}}]}"#).unwrap();
        let mode = InspectorMode::PartSizes(page);
        panels
            .build(
                &document, 0, size, false, None, 0, false, mode, "", "", None,
            )
            .unwrap();
        for (i, (a, _)) in panels.regions.iter().enumerate() {
            for (b, action) in &panels.regions[i + 1..] {
                assert!(
                    a[0] + a[2] <= b[0]
                        || b[0] + b[2] <= a[0]
                        || a[1] + a[3] <= b[1]
                        || b[1] + b[3] <= a[1],
                    "{a:?} overlaps {action:?} at {b:?}"
                );
            }
        }
        panels.regions.iter().map(|(_, action)| *action).collect()
    }

    #[test]
    fn sizes_are_shown_in_pages_without_overlaps() {
        let mut panels = Panels::new().unwrap();
        for size in [
            Vec2::new(640., 640.),
            Vec2::new(1180., 672.),
            Vec2::new(1280., 800.),
        ] {
            panels.part = Some(view(PAGE + 3));
            let first = draw(&mut panels, 0, size);
            assert!(first.contains(&Action::Field(0)));
            assert!(first.contains(&Action::ResetField(0)));
            assert!(!first.contains(&Action::ResetField(1)));
            assert!(!first.contains(&Action::Field(PAGE)));
            assert!(first.contains(&Action::PartSizes(1)));
            let second = draw(&mut panels, 1, size);
            assert!(second.contains(&Action::Field(PAGE + 2)));
            assert!(!second.contains(&Action::Field(PAGE - 1)));

            // Another part can have fewer sizes than the page that is open.
            panels.part = Some(view(2));
            assert!(draw(&mut panels, 1, size).contains(&Action::Field(1)));
            panels.part = None;
            assert!(!draw(&mut panels, 1, size).contains(&Action::Field(0)));
        }
    }
}
