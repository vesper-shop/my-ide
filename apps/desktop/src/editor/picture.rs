use std::sync::Arc;

use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

/// The least length of a drawing's longer side: most are icons, and they stay sharp.
const DRAWING: f32 = 320.0;
const SQUARE: f32 = 8.0;

pub struct Picture {
    source: Arc<Image>,
    decoded: Option<Result<Decoded, SharedString>>,
    decoding: Task<()>,
    focus: FocusHandle,
}

struct Decoded {
    image: Arc<RenderImage>,
    size: Size<f32>,
    shown: Size<Pixels>,
}

impl Picture {
    pub fn new(source: Image, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| this.replace(None, cx)).detach();
        let mut picture = Self {
            source: Arc::new(source),
            decoded: None,
            decoding: Task::ready(()),
            focus: cx.focus_handle(),
        };
        picture.decode(cx);
        picture
    }

    pub fn set_source(&mut self, source: Image, cx: &mut Context<Self>) {
        if *self.source != source {
            self.source = Arc::new(source);
            self.decode(cx);
        }
    }

    /// Its own size, which it is not shown at when the page is smaller.
    pub fn size(&self) -> Option<Size<f32>> {
        let decoded = self.decoded.as_ref()?.as_ref().ok()?;
        Some(decoded.size)
    }

    fn decode(&mut self, cx: &mut Context<Self>) {
        let (source, renderer) = (self.source.clone(), cx.svg_renderer());
        let decoded = cx.background_spawn(async move { decode(&source, renderer) });
        self.decoding = cx.spawn(async move |this, cx| {
            let decoded = decoded.await.map_err(|error| error.to_string().into());
            this.update(cx, |this, cx| {
                this.replace(Some(decoded), cx);
                cx.notify();
            })
            .ok();
        });
    }

    fn replace(&mut self, decoded: Option<Result<Decoded, SharedString>>, cx: &mut App) {
        if let Some(Ok(old)) = std::mem::replace(&mut self.decoded, decoded) {
            cx.drop_image(old.image, None);
        }
    }
}

fn decode(source: &Image, renderer: SvgRenderer) -> anyhow::Result<Decoded> {
    let image = source.to_image_data(renderer.clone())?;
    let size = image.size(0).map(|side| i32::from(side) as f32);
    if source.format != ImageFormat::Svg {
        let shown = size.map(px);
        return Ok(Decoded { image, size, shown });
    }
    let size = size.map(|side| side / SMOOTH_SVG_SCALE_FACTOR);
    let scale = (DRAWING / size.width.max(size.height)).max(1.0);
    Ok(Decoded {
        image: renderer.render_single_frame(&source.bytes, scale)?,
        size,
        shown: size.map(|side| px(side * scale)),
    })
}

pub fn format(bytes: &[u8]) -> Option<ImageFormat> {
    use image::ImageFormat as Format;
    Some(match image::guess_format(bytes).ok()? {
        Format::Png => ImageFormat::Png,
        Format::Jpeg => ImageFormat::Jpeg,
        Format::Gif => ImageFormat::Gif,
        Format::WebP => ImageFormat::Webp,
        Format::Bmp => ImageFormat::Bmp,
        Format::Tiff => ImageFormat::Tiff,
        Format::Ico => ImageFormat::Ico,
        Format::Pnm => ImageFormat::Pnm,
        _ => return None,
    })
}

impl Focusable for Picture {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Picture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div().size_full().p_6().track_focus(&self.focus);
        let decoded = match &self.decoded {
            None => return page,
            Some(Ok(decoded)) => decoded,
            Some(Err(error)) => {
                let error = div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("This picture cannot be shown: {error}"));
                return page.flex().items_center().justify_center().child(error);
            }
        };
        let (image, shown) = (decoded.image.clone(), decoded.shown);
        // Both dark and light pictures stand out from it.
        let gray = cx.theme().muted_foreground;
        let (ground, squares) = (gray.opacity(0.25), gray.opacity(0.15));
        let picture = canvas(
            move |bounds, window, cx| {
                let room = bounds.size;
                let scale = (room.width / shown.width).min(room.height / shown.height);
                let size = shown.map(|side| side * scale.min(1.0));
                let origin = bounds.center() - point(size.width / 2.0, size.height / 2.0);
                let picture = img(image)
                    .id("picture")
                    .size_full()
                    .bg(checkerboard(squares, SQUARE));
                let mut picture = div()
                    .w(size.width)
                    .h(size.height)
                    .bg(ground)
                    .child(picture)
                    .into_any_element();
                picture.prepaint_as_root(origin, size.into(), window, cx);
                picture
            },
            |_, mut picture, window, cx| picture.paint(window, cx),
        );
        page.child(picture.size_full())
    }
}
