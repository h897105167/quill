//! QUILL: pictures painted in place of stretches of text (Quill's chosen
//! emoji set). The swap happens only when glyphs are painted: shaping,
//! measuring, wrapping, truncation, direction, hit testing, selection and the
//! text itself stay exactly as without it.

use std::{ops::Range, rc::Rc, sync::Arc};

use super::{LineLayout, ShapedGlyph};
use crate::{
    App, Bounds, Corners, Global, Pixels, Point, RenderImage, Result, Window, point, px, size,
};

/// The stretches of a text to paint as pictures: sorted, not overlapping,
/// each a whole grapheme.
pub type TextPictureList = Vec<(Range<usize>, Arc<RenderImage>)>;

/// The application's source of [`TextPictureList`]s, asked for every line of
/// text as it is painted. It must be cheap for text with nothing to draw.
pub struct TextPictures(pub Rc<dyn Fn(&str) -> TextPictureList>);

impl Global for TextPictures {}

/// The picture's edge relative to the font size: what an emoji's placeholder in
/// message text takes (an em, drawn a tenth larger).
const EDGE: f32 = 1.1;

/// The pictures of one line, and which of them are already painted.
pub(crate) struct LinePictures {
    list: TextPictureList,
    painted: Vec<bool>,
}

impl LinePictures {
    pub(crate) fn of(text: &str, window: &Window, cx: &App) -> Option<Self> {
        if window.plain_text_depth > 0 || text.is_ascii() {
            return None;
        }
        let find = cx.try_global::<TextPictures>()?.0.clone();
        let list = find(text);
        (!list.is_empty()).then(|| Self {
            painted: vec![false; list.len()],
            list,
        })
    }

    /// Whether `glyph` is part of a stretch drawn as a picture. The first one
    /// met paints it, centred on what the stretch's glyphs take in `layout`;
    /// `glyph_origin` is where `glyph` would have gone (top of its row).
    pub(crate) fn take(
        &mut self,
        glyph: &ShapedGlyph,
        layout: &LineLayout,
        glyph_origin: Point<Pixels>,
        line_height: Pixels,
        window: &mut Window,
    ) -> Result<bool> {
        let ix = self
            .list
            .partition_point(|(range, _)| range.end <= glyph.index);
        let Some((range, image)) = self
            .list
            .get(ix)
            .filter(|(range, _)| range.start <= glyph.index)
        else {
            return Ok(false);
        };
        let Some(painted) = self.painted.get_mut(ix) else {
            return Ok(true);
        };
        if std::mem::replace(painted, true) {
            return Ok(true);
        }
        let glyphs = || layout.runs.iter().flat_map(|run| run.glyphs.iter());
        let start = glyphs()
            .filter(|g| range.contains(&g.index))
            .map(|g| g.position.x)
            .fold(glyph.position.x, Pixels::min);
        let end = glyphs()
            .filter(|g| !range.contains(&g.index) && g.position.x > start)
            .map(|g| g.position.x)
            .fold(layout.width.max(start), Pixels::min);
        let edge = layout.font_size * EDGE;
        let left = glyph_origin.x - (glyph.position.x - start);
        let origin = point(
            left + (end - start - edge) / 2.,
            glyph_origin.y + (line_height - edge) / 2.,
        );
        let bounds = Bounds::new(origin, size(edge, edge));
        window.paint_image(
            bounds,
            bounds,
            Corners::all(px(0.)),
            image.clone(),
            0,
            false,
        )?;
        Ok(true)
    }
}
