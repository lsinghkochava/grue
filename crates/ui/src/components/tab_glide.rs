use std::{cell::RefCell, rc::Rc};

use gpui::{Bounds, Hsla, Pixels, ScrollHandle, canvas, fill, point, size};

use crate::prelude::*;
use crate::styles::motion::{Moving, SMOOTH};

const SETTLED: f32 = 0.25;

/// Slides the pill behind the selected tab from one tab to the next. Keep one per row of tabs.
#[derive(Clone, Default)]
pub struct TabGlide(Rc<RefCell<Row>>);

#[derive(Default)]
struct Row {
    origin: Pixels,
    pill: Option<(Moving, Moving)>,
}

impl TabGlide {
    /// How far from the start of the row the pill is drawn.
    pub fn pill_left(&self) -> Option<f32> {
        Some(self.0.borrow().pill.as_ref()?.0.position())
    }

    /// Marks where the row starts, so that moving the whole row does not move the pill in it.
    pub(crate) fn row_start(&self) -> impl IntoElement + use<> {
        let row = self.0.clone();
        canvas(
            move |bounds, _, _| row.borrow_mut().origin = bounds.left(),
            |_, _, _, _| {},
        )
        .absolute()
        .size_0()
    }

    /// The pill of the selected tab. `scroll` is what the tab scrolls in, if anything.
    pub(crate) fn pill(
        &self,
        scroll: Option<ScrollHandle>,
        color: Hsla,
    ) -> impl IntoElement + use<> {
        let row = self.0.clone();
        canvas(
            move |bounds, window, cx| {
                let mut row = row.borrow_mut();
                let origin = row.origin + scroll.map_or(px(0.), |scroll| scroll.offset().x);
                let left = f32::from(bounds.left() - origin);
                let width = f32::from(bounds.size.width);
                let now = cx.background_executor().now();
                let rest = (Moving::at(left, now), Moving::at(width, now));
                let pill = row.pill.get_or_insert(rest);
                if cx.reduce_motion() {
                    *pill = rest;
                }
                let moving = pill.0.step(SMOOTH, left, SETTLED, now)
                    | pill.1.step(SMOOTH, width, SETTLED, now);
                if moving {
                    window.request_animation_frame();
                }
                Bounds::new(
                    point(origin + px(pill.0.position()), bounds.top()),
                    size(px(pill.1.position()), bounds.size.height),
                )
            },
            move |_, pill, window, _| {
                window.paint_quad(fill(pill, color).corner_radii(super::tab::TAB_RADIUS))
            },
        )
        .absolute()
        .inset_0()
    }
}
