//! Drawing of a shape into a strip of the display, and the place that it takes.

use crate::draw::scene::{Area, Shape};
use ecam_pictures::{album::Album, canvas::Strip, layer::Window};

impl From<Area> for Window {
    #[inline]
    fn from(own: Area) -> Self { Self { from: [own.x, own.y], size: [own.width, own.height] } }
}

impl Shape {
    /// Get the part of the display that it can change, `None` if it changes
    /// nothing.
    #[inline]
    #[must_use = "the area is only read"]
    pub fn bounds(&self, album: Option<&Album<'_>>) -> Option<Area> {
        let size = |part| album?.find(part).map(|own| [own.entry.width, own.entry.height]);
        let (place, [width, height]) = match *self {
            Self::Body(own) => {
                let entry = album?.find(own.part)?.entry;
                ([entry.x, entry.y], [entry.width, entry.height])
            },
            Self::Dial(own) => (own.place, size(own.part)?),
            Self::Fill(area, _) | Self::Glow(_, area) => return area.visible(),
            Self::Layer(own) => (own.place, own.window.map_or_else(|| size(own.part), |window| Some(window.size))?),
            Self::Lens(own) => own.frame(),
            Self::Letter(own) => (own.place, own.size.map(u16::from)),
            Self::Mask(place, glyph, _) => (place.map(u16::saturating_cast), glyph.size().map(u16::from)),
            Self::Rings(own) => own.edge.frame(0, 0),
            Self::Scaled(own) => own.frame(size(own.part)?),
            Self::Solid(own) => (own.place, size(own.colour)?),
            Self::Steam(own) => (own.place, size(own.part)?.map(|length| length.saturating_mul(2))),
            Self::Surface(own) => own.edge.frame(own.above, own.below),
        };
        let [left, top] = place.map(i32::from);
        let clip = |first: i32, length: u16, most: u16| {
            let end = first.saturating_add(length.into()).clamp(0_i32, most.into());
            let begin = first.clamp(0_i32, most.into());
            (begin.saturating_cast::<u16>(), end.saturating_sub(begin).saturating_cast::<u16>())
        };
        let (x, columns) = clip(left, width, Area::ALL.width);
        let (y, lines) = clip(top, height, Area::ALL.height);
        (columns > 0 && lines > 0).then_some(Area { height: lines, width: columns, x, y })
    }

    /// Draw it into a `strip`. The masks have their `points`.
    #[inline]
    pub fn draw(&self, strip: &mut Strip<'_>, points: &[u8], album: Option<&Album<'_>>) -> Option<()> {
        match *self {
            Self::Body(own) => strip.body(&own, album?)?,
            Self::Dial(own) => strip.dial(&own, album?)?,
            Self::Fill(area, colour) => strip.fill(area.into(), colour.parts()),
            Self::Glow(own, area) => strip.glow(own, area.into()),
            Self::Layer(own) => strip.layer(&own, album?)?,
            // The painter draws its group beside the display.
            Self::Lens(_) => return None,
            Self::Letter(own) => strip.letter(&own, album?)?,
            Self::Mask(place, glyph, colour) => {
                let own = points.get(glyph.points())?;
                strip.mask(place.map(u16::saturating_cast), glyph.size(), own, colour.parts(), u8::MAX);
            },
            Self::Rings(own) => strip.rings(&own, album?)?,
            Self::Scaled(own) => strip.scaled(&own, album?)?,
            Self::Solid(own) => strip.solid(&own, album?)?,
            Self::Steam(own) => strip.steam(&own, album?)?,
            Self::Surface(own) => strip.surface(&own, album?)?,
        }
        Some(())
    }
}
