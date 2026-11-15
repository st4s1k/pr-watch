// The devboard's window has its own icon: a square RGBA picture.
use prw_dev::window::Window;

#[test]
fn the_window_has_an_icon() {
    assert!(Window::viewport().icon.is_some());
}

#[test]
fn the_icon_is_a_square_rgba_picture() {
    let icon = Window::icon();
    assert_eq!(icon.width, icon.height);
    assert_eq!(icon.width, 128);
    assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
}
