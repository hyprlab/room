//! Picture in picture, as the browser's (View › Picture in picture): a
//! small window kept above the others, showing who Speaker view shows
//! large (the spotlight, a pin, or who spoke last) with their camera. It
//! draws the meeting window's own pictures, and closes with the meeting.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, ImageSource, ObjectFit, Render, WeakEntity, Window, WindowBounds, WindowKind, WindowOptions,
    div, img, point, px, size,
};

use super::MeetingView;
use crate::palette::palette;
use crate::ui::avatar;

pub struct PipView {
    meeting: WeakEntity<MeetingView>,
}

impl Render for PipView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let shown = self.meeting.upgrade().and_then(|m| {
            let m = m.read(cx);
            let person = m.speaker()?;
            let picture = person.camera.as_ref().and_then(|_| m.image(&format!("{}:cam", person.identity)));
            Some((person.name.clone(), picture))
        });
        let body = match shown {
            Some((_, Some(image))) => {
                img(ImageSource::Render(image)).size_full().object_fit(ObjectFit::Cover).into_any_element()
            }
            Some((name, None)) => {
                div().size_full().flex().items_center().justify_center().child(avatar(&name, 72.)).into_any_element()
            }
            None => div().into_any_element(),
        };
        div().size_full().bg(p.tile).child(body)
    }
}

impl MeetingView {
    /// Opens the window, or brings it forward.
    pub fn picture_in_picture(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.pip
            && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
        {
            return;
        }
        if self.speaker().is_none_or(|s| s.camera.is_none()) {
            return self.say("Nobody's video is on to show.", cx);
        }
        let meeting = cx.entity().downgrade();
        // Opened once this update is over: its first drawing reads the
        // meeting, which can't be read while it is being changed.
        cx.spawn(async move |this, cx| {
            let opened = cx.update(|cx| {
                let options = WindowOptions {
                    kind: WindowKind::PopUp,
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        point(px(40.), px(40.)),
                        size(px(360.), px(203.)),
                    ))),
                    app_id: Some("org.hyprlab.Room".into()),
                    ..Default::default()
                };
                gpui_kit::open_window(options, cx, |window, cx| {
                    crate::palette::apply(window, cx);
                    let view = cx.new(|_| PipView { meeting });
                    // New pictures as the meeting's own come.
                    let weak = view.downgrade();
                    cx.spawn(async move |cx| {
                        loop {
                            cx.background_executor().timer(Duration::from_millis(40)).await;
                            if weak.update(cx, |_, cx| cx.notify()).is_err() {
                                return;
                            }
                        }
                    })
                    .detach();
                    view
                })
            });
            if let Ok((handle, _)) = opened {
                let _ = this.update(cx, |this, _| this.pip = Some(handle));
            }
        })
        .detach();
    }

    /// The window goes with the meeting.
    pub fn close_pip(&mut self, cx: &mut App) {
        if let Some(handle) = self.pip.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
    }
}
