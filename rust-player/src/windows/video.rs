use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
    render::{BlendMode, Canvas, Texture, TextureCreator},
    video::{Window, WindowContext},
};
use vlc_rust_player::media::VideoFrame;

pub fn upload<'a>(
    creator: &'a TextureCreator<WindowContext>,
    frame: &VideoFrame,
) -> Result<Texture<'a>, String> {
    let (w, h) = frame.dimensions;
    let mut texture = creator
        .create_texture_streaming(PixelFormatEnum::RGB24, w, h)
        .map_err(|e| e.to_string())?;
    texture
        .update(None, &frame.rgb, w as usize * 3)
        .map_err(|e| e.to_string())?;
    Ok(texture)
}
pub fn present(
    canvas: &mut Canvas<Window>,
    video: Option<&Texture>,
    caption: Option<&Texture>,
) -> Result<(), String> {
    let (w, h) = canvas.output_size()?;
    if w == 0 || h == 0 {
        return Ok(());
    }
    canvas.set_draw_color(Color::RGB(13, 16, 21));
    canvas.clear();
    if let Some(texture) = video {
        let info = texture.query();
        let scale =
            (f64::from(w) / f64::from(info.width)).min(f64::from(h) / f64::from(info.height));
        let vw = (f64::from(info.width) * scale).round() as u32;
        let vh = (f64::from(info.height) * scale).round() as u32;
        canvas.copy(
            texture,
            None,
            Rect::new(((w - vw) / 2) as i32, ((h - vh) / 2) as i32, vw, vh),
        )?;
    }
    if let Some(texture) = caption {
        let info = texture.query();
        let cw = info.width.min(w.saturating_sub(12)).max(1);
        let ch = ((u64::from(info.height) * u64::from(cw) / u64::from(info.width)) as u32)
            .min(h)
            .max(1);
        let x = (w - cw) / 2;
        let y = h.saturating_sub(ch).saturating_sub(16);
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 190));
        canvas.fill_rect(Rect::new(
            x.saturating_sub(5) as i32,
            y.saturating_sub(2) as i32,
            cw + 10,
            ch + 4,
        ))?;
        canvas.copy(texture, None, Rect::new(x as i32, y as i32, cw, ch))?;
    }
    canvas.present();
    Ok(())
}
pub fn font() -> Option<fontdue::Font> {
    let path = std::env::var_os("VLC_RUST_SUBTITLE_FONT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            if cfg!(windows) {
                std::path::PathBuf::from(
                    std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
                )
                .join("Fonts")
                .join("segoeui.ttf")
            } else {
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into()
            }
        });
    std::fs::read(path)
        .ok()
        .and_then(|bytes| fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok())
}
pub fn caption<'a>(
    creator: &'a TextureCreator<WindowContext>,
    font: &fontdue::Font,
    text: &str,
) -> Result<Option<Texture<'a>>, String> {
    let text: String = text.chars().take(512).collect();
    if text.is_empty() {
        return Ok(None);
    }
    let mut layout = fontdue::layout::Layout::new(fontdue::layout::CoordinateSystem::PositiveYDown);
    layout.reset(&fontdue::layout::LayoutSettings {
        max_width: Some(780.0),
        ..Default::default()
    });
    layout.append(&[font], &fontdue::layout::TextStyle::new(&text, 24.0, 0));
    let glyphs = layout.glyphs();
    let w = glyphs
        .iter()
        .map(|g| g.x as i32 + g.width as i32)
        .max()
        .unwrap_or(0)
        .max(1) as usize;
    let h = glyphs
        .iter()
        .map(|g| g.y as i32 + g.height as i32)
        .max()
        .unwrap_or(0)
        .max(1) as usize;
    let mut rgba = vec![0_u8; w * h * 4];
    for g in glyphs {
        let (m, bitmap) = font.rasterize_config(g.key);
        for (idx, alpha) in bitmap.into_iter().enumerate() {
            let x = g.x as i32 + (idx % m.width) as i32;
            let y = g.y as i32 + (idx / m.width) as i32;
            if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                let dst = ((y as usize) * w + x as usize) * 4;
                if alpha > rgba[dst + 3] {
                    rgba[dst..dst + 4].copy_from_slice(&[255, 255, 255, alpha]);
                }
            }
        }
    }
    let mut tex = creator
        .create_texture_streaming(PixelFormatEnum::RGBA32, w as u32, h as u32)
        .map_err(|e| e.to_string())?;
    tex.set_blend_mode(BlendMode::Blend);
    tex.update(None, &rgba, w * 4).map_err(|e| e.to_string())?;
    Ok(Some(tex))
}
