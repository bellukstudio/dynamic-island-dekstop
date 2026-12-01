//! Siklus hidup jendela Convert mandiri, dipanggil dari shortcut global dan halaman launcher.

use crate::*;
use crate::convert_ui::ConvertHandles;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};

pub(crate) struct ConvertWindowHandle {
    win: ConvertWindow,
    visible: Rc<Cell<bool>>,
    _convert: ConvertHandles,
    _theme_sync: Timer,
}

pub(crate) type ConvertWindowSlot = Rc<RefCell<Option<ConvertWindowHandle>>>;

fn sync_convert_theme(main: &NotchWindow, convert: &ConvertWindow) {
    let source = Theme::get(main);
    let target = Theme::get(convert);
    target.set_body(source.get_body());
    target.set_text(source.get_text());
    target.set_text_dim(source.get_text_dim());
    target.set_text_faint(source.get_text_faint());
    target.set_accent(source.get_accent());
    target.set_on_accent(source.get_on_accent());
    target.set_ok(source.get_ok());
    target.set_chip(source.get_chip());
    target.set_chip_hover(source.get_chip_hover());
    target.set_track(source.get_track());
}

fn center_convert_window(main: &NotchWindow, convert: &ConvertWindow) {
    let position = main.window().position();
    let main_size = main.window().size();
    let monitor_center = (
        position.x + main_size.width as i32 / 2,
        position.y + main_size.height as i32 / 2,
    );
    let area = platform::work_area(Some(monitor_center));
    let size = convert.window().size();
    let width = if size.width == 0 { 840 } else { size.width as i32 };
    let height = if size.height == 0 { 660 } else { size.height as i32 };
    let max_x = (area.x + area.w - width).max(area.x);
    let max_y = (area.y + area.h - height).max(area.y);
    let x = (area.x + (area.w - width) / 2).clamp(area.x, max_x);
    let y = (area.y + (area.h - height) / 2).clamp(area.y, max_y);
    convert.window().set_position(PhysicalPosition::new(x, y));
}

fn request_convert_redraw(convert: &ConvertWindow) {
    convert.window().request_redraw();
    let weak = convert.as_weak();
    Timer::single_shot(Duration::from_millis(90), move || {
        if let Some(convert) = weak.upgrade() {
            convert.window().request_redraw();
        }
    });
}

fn present_convert_window(main: &NotchWindow, convert: &ConvertWindow, visible: &Rc<Cell<bool>>) {
    if let Err(error) = convert.show() {
        eprintln!("[Convert] Gagal menampilkan jendela: {error}");
        return;
    }
    visible.set(true);
    let _ = convert.window().with_winit_window(|window| {
        window.set_minimized(false);
        window.focus_window();
    });
    center_convert_window(main, convert);
    request_convert_redraw(convert);
}

/// Buka atau fokuskan jendela Convert. Dipakai oleh tombol launcher di hub.
pub(crate) fn open_convert_window(main: &NotchWindow, slot: &ConvertWindowSlot) {
    let existing = slot.borrow().as_ref().map(|handle| {
        (handle.win.as_weak(), handle.visible.clone())
    });
    if let Some((weak, visible)) = existing {
        if let Some(convert) = weak.upgrade() {
            sync_convert_theme(main, &convert);
            present_convert_window(main, &convert, &visible);
            return;
        }
        slot.borrow_mut().take();
    }

    let convert = match ConvertWindow::new() {
        Ok(window) => window,
        Err(error) => {
            eprintln!("[Convert] Gagal membuat jendela: {error}");
            return;
        }
    };
    sync_convert_theme(main, &convert);
    let convert_state = convert_ui::setup(&convert);
    let visible = Rc::new(Cell::new(false));

    {
        let weak = convert.as_weak();
        let visible = visible.clone();
        convert.on_close_window(move || {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
            visible.set(false);
        });
    }
    {
        let weak = convert.as_weak();
        convert.on_begin_drag(move || {
            if let Some(window) = weak.upgrade() {
                let _ = platform::begin_window_drag(window.window());
            }
        });
    }
    // File Explorer drop pada jendela Convert: tampilkan overlay, lalu masukkan setiap file
    // ke antrean Convert tanpa mengalihkan event ke jendela Notch utama.
    {
        let weak = convert.as_weak();
        convert.window().on_winit_window_event(move |_native, event| {
            if let Some(window) = weak.upgrade() {
                match event {
                    winit::event::WindowEvent::HoveredFile(_) => {
                        window.set_convert_drag_over(true);
                    }
                    winit::event::WindowEvent::HoveredFileCancelled => {
                        window.set_convert_drag_over(false);
                    }
                    winit::event::WindowEvent::DroppedFile(path) => {
                        window.set_convert_drag_over(false);
                        window.invoke_convert_drop_file(path.to_string_lossy().to_string().into());
                    }
                    _ => {}
                }
            }
            EventResult::Propagate
        });
    }

    {
        let visible = visible.clone();
        convert.window().on_close_requested(move || {
            visible.set(false);
            slint::CloseRequestResponse::HideWindow
        });
    }

    // Tema mengikuti Notch bila pengguna mengubah appearance ketika Convert sedang terbuka.
    let theme_sync = Timer::default();
    {
        let main_weak = main.as_weak();
        let convert_weak = convert.as_weak();
        theme_sync.start(TimerMode::Repeated, Duration::from_millis(350), move || {
            if let (Some(main), Some(convert)) = (main_weak.upgrade(), convert_weak.upgrade()) {
                sync_convert_theme(&main, &convert);
            }
        });
    }

    if let Err(error) = convert.show() {
        eprintln!("[Convert] Gagal menampilkan jendela: {error}");
        return;
    }
    visible.set(true);
    let _ = convert.window().with_winit_window(|window| {
        window.set_minimized(false);
        window.focus_window();
    });
    center_convert_window(main, &convert);
    request_convert_redraw(&convert);
    *slot.borrow_mut() = Some(ConvertWindowHandle {
        win: convert,
        visible,
        _convert: convert_state,
        _theme_sync: theme_sync,
    });
}

/// Shortcut Tauri Ctrl+Alt+Shift+C: jika jendela sedang aktif dan fokus, sembunyikan;
/// selain itu munculkan kembali dan ambil fokus.
pub(crate) fn toggle_convert_window(main: &NotchWindow, slot: &ConvertWindowSlot) {
    let existing = slot.borrow().as_ref().map(|handle| {
        (handle.win.as_weak(), handle.visible.clone())
    });
    if let Some((weak, visible)) = existing {
        if let Some(convert) = weak.upgrade() {
            let focused = convert.window().with_winit_window(|window| window.has_focus()).unwrap_or(false);
            if visible.get() && focused {
                let _ = convert.hide();
                visible.set(false);
            } else {
                sync_convert_theme(main, &convert);
                present_convert_window(main, &convert, &visible);
            }
            return;
        }
        slot.borrow_mut().take();
    }
    open_convert_window(main, slot);
}
