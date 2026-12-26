//! Editor screenshot request/readback for the presented surface.
use crate::*;

impl App {
    pub(crate) fn request_screenshot(&mut self) {
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        let Some(host) = &mut graphics.host else {
            return;
        };
        match host.request_frame_capture() {
            Ok(()) => self.screenshot_pending = true,
            Err(error) => eprintln!("EDITOR SCREENSHOT: request failed: {error}"),
        }
    }

    pub(crate) fn finish_screenshot(&mut self) {
        if !self.screenshot_pending {
            return;
        }
        let Some(graphics) = &mut self.graphics else {
            self.screenshot_pending = false;
            return;
        };
        let Some(host) = &mut graphics.host else {
            self.screenshot_pending = false;
            return;
        };
        let Some((frame, capture)) = host.take_frame_capture() else {
            return;
        };
        self.screenshot_pending = false;
        match capture {
            Ok((pixels, size)) => {
                let folder = self
                    .build
                    .project
                    .as_ref()
                    .and_then(|(descriptor, _)| descriptor.parent())
                    .map(|root| root.join("screenshots"))
                    .unwrap_or_default();
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_nanos());
                let path = folder.join(format!("voxy-editor-{stamp}-{frame}.png"));
                match write_screenshot_png(&path, &pixels, size) {
                    Ok(()) => eprintln!("EDITOR SCREENSHOT: {}", path.display()),
                    Err(error) => eprintln!("EDITOR SCREENSHOT: write failed: {error}"),
                }
            }
            Err(error) => eprintln!("EDITOR SCREENSHOT: readback failed: {error}"),
        }
    }
}

pub(crate) fn write_screenshot_png(
    path: &std::path::Path,
    pixels: &[u8],
    size: [u32; 2],
) -> Result<(), String> {
    let png = voxy_render::screenshot_png(pixels, size)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    voxy_assets::save_atomic_new_file(path, &png, 272 * 1024 * 1024).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_screenshot_png_encoder_rejects_bad_buffers() {
        let path = std::env::temp_dir().join(format!(
            "voxy-editor-shot-{}-{}.png",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        write_screenshot_png(&path, &[0, 255, 0, 255], [1, 1]).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 8);
        let png = std::fs::read(&path).unwrap();
        assert!(write_screenshot_png(&path, &[0; 4], [1, 1]).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), png);
        std::fs::remove_file(&path).unwrap();
        assert!(write_screenshot_png(&path, &png, [2, 1]).is_err());
        assert!(write_screenshot_png(&path, &png[..png.len() - 1], [1, 1]).is_err());
        write_screenshot_png(&path, &png, [1, 1]).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), png);
        std::fs::remove_file(&path).unwrap();
        assert!(write_screenshot_png(&path, &[0; 3], [1, 1]).is_err());
    }
}
