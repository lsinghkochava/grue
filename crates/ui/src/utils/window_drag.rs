use gpui::{App, ElementId, InteractiveElement, MouseButton, Window};

/// Lets a drag that begins in this element move the window. A drag that began elsewhere, such as
/// a selection, a tab or a file, only passes over it.
pub fn moves_window<E: InteractiveElement>(
    element: E,
    id: impl Into<ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> E {
    let pressed = window.use_keyed_state(id, cx, |_, _| false);
    let set = |value: bool| {
        let pressed = pressed.clone();
        move |cx: &mut App| pressed.update(cx, |pressed, _| *pressed = value)
    };
    let (press, release, leave) = (set(true), set(false), set(false));
    element
        .on_mouse_down(MouseButton::Left, move |_, _, cx| press(cx))
        .on_mouse_up(MouseButton::Left, move |_, _, cx| release(cx))
        .on_mouse_down_out(move |_, _, cx| leave(cx))
        .on_mouse_move(move |event, window, cx| {
            if event.dragging() && !cx.has_active_drag() && *pressed.read(cx) {
                pressed.update(cx, |pressed, _| *pressed = false);
                window.start_window_move();
            }
        })
}
