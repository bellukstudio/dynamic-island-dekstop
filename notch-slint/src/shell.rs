//! Cangkang jendela notch: penempatan, bentuk tepi, hiasan tema, dan transisi melebar/menciut.

use crate::*;

// Ukuran pil saat melebar (px logis); harus sama dengan `pill` di ui/notch.slint.
pub(crate) const PILL_W: f32 = 580.0;
pub(crate) const PILL_H: f32 = 202.0;

/// Penempatan jendela + bentuk tepi + gambar hiasan tema. Hiasan dirender ulang hanya saat mode tepi
/// (atas/melayang/bawah) atau faktor DPI berubah.
pub(crate) struct Shell {
    pub(crate) pos: Cell<Option<(i32, i32)>>, // posisi kustom (pusat x, atas y) atau None = tengah atas
    // Anchor monitor untuk memulihkan dock kiri/kanan; sentinel posisi tidak menyimpan koordinat monitor.
    pub(crate) monitor_hint: Cell<Option<(i32, i32)>>,
    pub(crate) theme: RefCell<String>,
    pub(crate) body: RefCell<Rgba>,
    pub(crate) scale: RefCell<f32>,
    pub(crate) memo: Cell<(Option<Dock>, u32)>, // (dock, bit faktor DPI) yang sedang terpasang
}

impl Shell {
    /// Letakkan jendela sesuai posisi config dan atur bentuk tepinya (menempel atas / melayang / bawah).
    pub(crate) fn place(&self, win: &NotchWindow, requested_size: (u32, u32)) {
        let (origin, dock, size) = self.geometry(win, requested_size);
        if self.memo.get() != (Some(dock), win.window().scale_factor().to_bits()) {
            self.memo.set((Some(dock), win.window().scale_factor().to_bits()));
            win.set_dock(match dock {
                Dock::Top => 0,
                Dock::Floating => 1,
                Dock::Bottom => 2,
                Dock::Left => 3,
                Dock::Right => 4,
            });
            self.rebuild_decor(win, dock, win.window().scale_factor());
        }
        let w = win.window();
        if platform::set_bounds(w, origin.0, origin.1, size.0, size.1) {
            // Selaraskan layout Slint dengan ukuran native saat itu juga, bukan menunggu event Resized.
            w.set_size(PhysicalSize::new(size.0, size.1));
        } else {
            w.set_size(PhysicalSize::new(size.0, size.1));
            w.set_position(PhysicalPosition::new(origin.0, origin.1));
        }
        // Area hit-test harus mengikuti bentuk yang terlihat. Region persegi penuh membuat jendela
        // transparan tetap menangkap klik editor/aplikasi di bawahnya (terutama area kosong 300x140).
        // Untuk dock atas/melayang, batasi region ke badan notch + telinga; hub yang terbuka tetap penuh.
        let region = if (
            requested_size == COLLAPSED
                || requested_size == GREETING_INLINE
                || requested_size == COLLAPSED_HUD
                || requested_size == COLLAPSED_DEVICE
                || requested_size == COLLAPSED_CLOCK
        ) && matches!(dock, Dock::Top | Dock::Floating) {
            let sf = win.window().scale_factor() * win.get_ui_scale().clamp(0.5, 1.5);
            // show_greeting_inline memasang geometri sebelum flag greeting diubah.
            let greeting = requested_size == GREETING_INLINE || win.get_greeting_inline_visible();
            // Adzan memakai pil 220 x 34 (lihat `adhan-inline` di notch.slint); area klik harus mencakup tombol berhenti.
            let adhan = win.get_adhan_active();
            let hud = win.get_hud_visible();
            let device_notice = win.get_device_notice_visible();
            // Kartu "Rapat selesai" di dock atas berukuran 130x34 dan ikut memakai transisi pill.
            let meeting_notice = !win.get_meeting_active() && !win.get_meeting_finished().is_empty();
            // Nudge/pengingat di dock atas berubah menjadi pil inline lebar 288x68 (atau 220x40 saat musik).
            let nudge_inline = matches!(dock, Dock::Top | Dock::Floating)
                && !win.get_expanded() && !win.get_dragging() && !greeting && !adhan
                && !win.get_meeting_active()
                && win.get_nudge_window_expanded();
            // Hit-test harus persis mengikuti badan yang digambar Slint: tanpa padding transparan.
            // mini-player memakai 220 px; status media-playing saja tidak memperlebar notch.
            // Tetap pertahankan lebar compact 220 px selama animasi keluar, saat
            // nudge-visible sudah false tetapi snapshot pesan masih sedang ditutup.
            let compact_nudge_media = nudge_inline && win.get_media_playing();
            let vertical_reveal = win.get_message_animation_active()
                && win.get_message_entering()
                && !win.get_message_expanding();
            // Bentuk compact mengikuti docking: dock atas memakai orb 26 px dengan telinga,
            // sedangkan mode floating mempertahankan pill horizontal 130 x 34 px.
            // Native region mengikuti lebar bentuk agar animasi tidak terpotong oleh SetWindowRgn.
            let orb_width = if dock == Dock::Top { 110.0 } else { 130.0 };
            let orb_height = if dock == Dock::Top { 24.0 } else { 34.0 };
            // Mini-player/jam yang sudah tampil diperkecil ke diameter orb sebelum kartu masuk.
            let collapse_from_width = if win.get_idle_clock() { 300.0 }
                else if (win.get_media_active() && win.get_media_playing()) || win.get_media_mini_collapse_active() { 220.0 }
                else { orb_width };
            let closing_inline = win.get_message_animation_active() && win.get_message_exiting();
            let collapsing_inline = closing_inline && win.get_message_collapsing();
            let retained_message_kind = win.get_message_native_kind();
            let retained_body_w = match retained_message_kind {
                8 => 340.0, // Device notice
                7 => 300.0, // HUD
                6 => 220.0, // Adhan
                5 => 130.0, // Meeting
                4 => 385.0, // Greeting
                3 => if win.get_message_native_compact() { 220.0 } else { 288.0 },
                2 => 288.0, // Reminder
                _ => orb_width,
            };
            let body_w = if vertical_reveal { collapse_from_width }
                else if closing_inline && !collapsing_inline { retained_body_w }
                else if closing_inline { orb_width }
                else if device_notice { 340.0 }
                else if hud { 300.0 }
                else if greeting { 385.0 }
                else if adhan { 220.0 }
                else if meeting_notice { 130.0 }
                else if nudge_inline { if compact_nudge_media { 220.0 } else { 288.0 } }
                else if win.get_idle_clock() { 300.0 }
                else if win.get_media_mini() || win.get_media_mini_collapse_active() { 220.0 }
                else { orb_width };
            let greeting_exit = greeting && win.get_greeting_animation_active() && win.get_greeting_exiting();
            let retained_body_h = match retained_message_kind {
                8 => 74.0, // Device notice
                7 => 52.0, // HUD
                6 | 5 => 34.0, // Adhan / meeting
                4 => 75.0, // Greeting
                3 => if win.get_message_native_compact() { 40.0 } else { 68.0 }, // Conversation / Focus
                2 => 68.0, // Reminder
                _ => if dock == Dock::Top { 24.0 } else { 34.0 },
            };
            // Keep the native clip/hit-test envelope at the original card height throughout
            // the second close phase. Slint animates the visible height over 260 ms; shrinking
            // SetWindowRgn at the start of that phase clips the card halfway through the motion.
            let body_h = if vertical_reveal {
                    orb_height
                } else if closing_inline {
                    retained_body_h
                } else if device_notice { 74.0 }
                else if hud { 52.0 }
                else if greeting { if greeting_exit { 93.0 } else { 75.0 } }
                else if adhan || meeting_notice { 34.0 }
                else if nudge_inline { if compact_nudge_media { 40.0 } else { 68.0 } }
                else if dock == Dock::Top { 24.0 } else { 34.0 };
            // Telinga atas mengikuti position.css: radius 10 px, menonjol 10 px pada tiap sisi.
            // Native hit-test region harus sama dengan dua ekstensi visual, tidak lagi 17 px.
            let ear_extension = if dock == Dock::Top { 20.0 } else { 0.0 };
            let hit_w = ((body_w + ear_extension) * sf).round() as i32;
            let hit_h = (body_h * sf).round() as i32;
            let x = ((size.0 as i32 - hit_w) / 2).max(0);
            Some((x, 0, hit_w.min(size.0 as i32 - x), hit_h.min(size.1 as i32)))
        } else if requested_size == COLLAPSED && matches!(dock, Dock::Left | Dock::Right) {
            // Side dock memakai window 300x262 untuk menampung bubble, tetapi area transparan
            // selebihnya tidak boleh memblokir klik aplikasi di belakangnya.
            let dpi = win.window().scale_factor();
            let scale = dpi * win.get_ui_scale().clamp(0.5, 1.5);
            let pill_w = (40.0 * scale).round() as i32;
            let pill_h = (80.0 * scale).round() as i32;
            let ear_h = (10.0 * scale).round() as i32;
            let pill_x = if dock == Dock::Left { 0 } else { size.0 as i32 - pill_w };
            let pill_y = (size.1 as i32 - pill_h) / 2;
            let mut left = pill_x;
            let mut right = pill_x + pill_w;
            // Side Play menggeser badan sampai ±90 px pada sumbu vertikal.
            // SetWindowRgn memotong hasil gambar, bukan hanya area klik. Jika region
            // tetap mengikuti posisi diam, badan akan tampak terpotong kotak saat bergerak.
            // Sediakan region sepanjang tinggi window sebagai envelope gerakan; lebarnya
            // tetap sebatas notch agar area aplikasi di samping tidak ikut tertutup.
            let motion_enabled = win.get_dock_play_enabled();
            let mut top = if motion_enabled { 0 } else { pill_y - ear_h };
            let mut bottom = if motion_enabled { size.1 as i32 } else { pill_y + pill_h + ear_h };

            let bubble_visible = !win.get_expanded()
                && (win.get_nudge_visible()
                    || win.get_reminder_alert_visible()
                    || win.get_adhan_active()
                    || win.get_meeting_finished() != ""
                    || win.get_greeting_speech_visible()
                    || win.get_greeting_animation_active()
                    || win.get_message_animation_active()
                    || win.get_hud_visible()
                    || win.get_device_notice_visible());
            if bubble_visible {
                // SpeechBubble dan jaraknya memakai px UI biasa (hanya DPI), bukan ui-scale badan pill.
                let closing_bubble = win.get_message_animation_active() && win.get_message_exiting();
                let collapsing_bubble = closing_bubble && win.get_message_collapsing();
                let vertical_reveal = win.get_message_animation_active()
                    && win.get_message_entering()
                    && !win.get_message_expanding();
                let hud_bubble = if closing_bubble {
                    win.get_message_native_kind() == 7
                } else {
                    win.get_hud_visible()
                };
                let compact_bubble = if closing_bubble {
                    win.get_message_native_compact()
                } else {
                    win.get_nudge_visible() && win.get_media_playing()
                };
                // Width has completed its collapse when the second phase starts, but the
                // bubble height still animates for 260 ms. Keep the native envelope tall until
                // message-animation-active is cleared, otherwise SetWindowRgn clips the fade.
                let small_bubble = vertical_reveal || collapsing_bubble;
                let bubble_w = ((if small_bubble { 36.0 } else if hud_bubble || compact_bubble { 184.0 } else { 224.0 }) * dpi).round() as i32;
                let bubble_h = ((if vertical_reveal { 36.0 }
                    else if hud_bubble { 68.0 }
                    else if compact_bubble { 86.0 }
                    else { 132.0 }) * dpi).round() as i32;
                let gap = (11.0 * dpi).round() as i32;
                let tail = (10.0 * dpi).round() as i32;
                let bubble_x = if dock == Dock::Left {
                    pill_x + pill_w + gap
                } else {
                    pill_x - gap - bubble_w
                };
                let bubble_y = (pill_y + pill_h / 2 - bubble_h / 2).clamp(0, (size.1 as i32 - bubble_h).max(0));
                // Bubble kini ditambatkan pada posisi akhirnya; tinggi dibuka ke bawah.
                // Sisakan ruang tambahan hanya saat keluar karena bubble bergerak turun.
                let bubble_top = bubble_y;
                let bubble_bottom = bubble_y + bubble_h
                    + (if win.get_message_animation_active() && win.get_message_exiting() {
                        (18.0 * dpi).round() as i32
                    } else {
                        0
                    });
                left = left.min(bubble_x - (if dock == Dock::Left { tail } else { 0 }));
                right = right.max(bubble_x + bubble_w + (if dock == Dock::Right { tail } else { 0 }));
                top = top.min(bubble_top);
                bottom = bottom.max(bubble_bottom);
            }
            Some((
                left.max(0),
                top.max(0),
                (right.min(size.0 as i32) - left.max(0)).max(0),
                (bottom.min(size.1 as i32) - top.max(0)).max(0),
            ))
        } else {
            Some((0, 0, size.0 as i32, size.1 as i32))
        };
        let compact_horizontal_window = matches!(
            requested_size,
            COLLAPSED | GREETING_INLINE | COLLAPSED_HUD | COLLAPSED_DEVICE | COLLAPSED_CLOCK
        );
        if dock == Dock::Floating && compact_horizontal_window {
            // SetWindowRgn yang persegi menangkap sudut transparan di luar pill.
            // Radius harus sejalan dengan bentuk UI tiap overlay, serta dikalikan DPI + skala UI.
            let greeting = requested_size == GREETING_INLINE || win.get_greeting_inline_visible();
            let adhan = win.get_adhan_active();
            let hud = win.get_hud_visible();
            let device_notice = win.get_device_notice_visible();
            let nudge_inline = matches!(dock, Dock::Top | Dock::Floating)
                && !win.get_expanded() && !win.get_dragging() && !greeting && !adhan
                && !win.get_meeting_active()
                && win.get_nudge_window_expanded();
            let small_orb_phase = win.get_message_animation_active()
                && ((win.get_message_entering() && !win.get_message_expanding())
                    || (win.get_message_exiting() && win.get_message_collapsing()));
            let logical_radius = if small_orb_phase { 17.0 }
                else if device_notice { 37.0 }
                else if hud { 26.0 }
                else if greeting { 17.0 }
                else if adhan { 17.0 }
                else if nudge_inline && win.get_media_playing() { 20.0 }
                else if nudge_inline { 24.0 }
                else { 17.0 };
            let radius = (logical_radius * win.window().scale_factor()
                * win.get_ui_scale().clamp(0.5, 1.5)).round() as i32;
            platform::set_rounded_region(w, region, radius);
        } else {
            platform::set_region(w, region);
        }
    }

    /// Posisi layar, dock, dan ukuran fisik jendela untuk `size` (piksel logis), tanpa menerapkannya.
    pub(crate) fn geometry(&self, win: &NotchWindow, size: (u32, u32)) -> ((i32, i32), Dock, (u32, u32)) {
        let pos = self.pos.get();
        // Sentinel sisi bukan koordinat monitor. Saat drag ke sisi, pertahankan monitor
        // tempat jendela sedang berada (posisi fisik sebelum ukuran/docking diterapkan).
        // Jika belum ada posisi jendela yang valid, fallback tetap ke monitor utama.
        let side_docked = pos.is_some_and(|(x, _)| x == layout::LEFT_TX || x == layout::RIGHT_TX);
        let monitor_hint = if let Some(anchor) = self.monitor_hint.get() {
            Some(anchor)
        } else if side_docked {
            // Config lama belum menyimpan anchor: gunakan monitor tempat window berada.
            let current = win.window().position();
            let current_size = win.window().size();
            (current_size.width > 0 && current_size.height > 0).then_some((
                current.x + current_size.width as i32 / 2,
                current.y + current_size.height as i32 / 2,
            ))
        } else {
            // Sentinel BOTTOM_TY bukan koordinat desktop. Tanpa anchor lama, fallback ke monitor utama.
            pos.filter(|(_, y)| *y < layout::BOTTOM_TY / 2)
        };
        let work = platform::work_area(monitor_hint);
        // COLLAPSED/EXPANDED dalam piksel logis; jendela diukur dalam piksel fisik
        let sf = win.window().scale_factor();
        let side = pos.is_some_and(|(x, _)| x == layout::LEFT_TX || x == layout::RIGHT_TX);
        // Greeting inline sometimes keeps GREETING_INLINE as the native window size while it closes.
        // Retain the same message snapshot for both collapsed and greeting-sized windows.
        let retained_message_kind = if matches!(size, COLLAPSED | GREETING_INLINE)
            && win.get_message_animation_active() && win.get_message_exiting()
        {
            win.get_message_native_kind()
        } else {
            0
        };
        let logical_size = if side && size == COLLAPSED {
            COLLAPSED_SIDE
        } else if size == COLLAPSED && (win.get_device_notice_visible() || retained_message_kind == 8)
            && !side && win.get_dock() < 2
        {
            COLLAPSED_DEVICE
        } else if size == COLLAPSED && (win.get_hud_visible() || retained_message_kind == 7) && !side {
            COLLAPSED_HUD
        } else if size == COLLAPSED && (win.get_nudge_window_expanded() || matches!(retained_message_kind, 2 | 3))
            && !side && win.get_dock() < 2
        {
            COLLAPSED_NUDGE
        } else if size == COLLAPSED && win.get_idle_clock() && !side {
            COLLAPSED_CLOCK
        } else {
            size
        };
        // Skala notch berlaku pada semua geometri menciut, termasuk mode mini-player,
        // greeting inline, dan dock samping. Ukuran native harus sama dengan ukuran isi Slint.
        let mut logical_size = if size == COLLAPSED || size == GREETING_INLINE {
            scaled_window_size(win, logical_size)
        } else {
            logical_size
        };
        // SpeechBubble memakai lebar tetap (224 px untuk dock bawah, 200 px untuk sisi),
        // sedangkan ukuran jendela mengikuti ui-scale. Sisakan ruang agar balon dan teks
        // tidak terpotong ketika skala notch di bawah 100%.
        if size == COLLAPSED && win.get_greeting_speech_visible() {
            let ui_scale = win.get_ui_scale().clamp(0.5, 1.5);
            let side_bubble_width = (60.0 * ui_scale + 11.0 + 200.0 + 12.0).ceil() as u32;
            logical_size.0 = logical_size.0.max(if side { side_bubble_width } else { 224 });
        }
        let size = ((logical_size.0 as f32 * sf).round() as u32, (logical_size.1 as f32 * sf).round() as u32);
        let (origin, dock) = layout::place(&work, size.0 as i32, size.1 as i32, pos);
        (origin, dock, size)
    }

    /// Tampilkan notch menciut TANPA mengubah ukuran jendela: jendela tetap seukuran hub dan hanya persegi notch
    /// yang terlihat (lihat `clip`). Mengembalikan false bila notch tidak bisa disejajarkan dengan pasti (dock
    /// samping, atau jendela besar terjepit tepi layar); pemanggil lalu mengecilkan jendela seperti biasa.
    pub(crate) fn clip_to_collapsed(&self, win: &NotchWindow, size: (u32, u32)) -> bool {
        // Saklar uji: jalankan dengan variabel lingkungan NOTCH_NO_CLIP=1 untuk memakai cara lama (jendela diperkecil).
        static DISABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *DISABLED.get_or_init(|| std::env::var_os("NOTCH_NO_CLIP").is_some()) {
            return false;
        }
        let (origin, dock, csize) = self.geometry(win, size);
        // Dock samping dan bawah menempel di tepi lain (dan tatapan mata memakai tepi atas jendela): tetap diperkecil.
        if !matches!(dock, Dock::Top | Dock::Floating) {
            return false;
        }
        let w = win.window();
        let (bpos, bsize) = (w.position(), w.size());
        let Some(rect) = clip::collapsed_rect(
            origin,
            (csize.0 as i32, csize.1 as i32),
            (bpos.x, bpos.y),
            (bsize.width as i32, bsize.height as i32),
        ) else {
            return false;
        };
        platform::set_region(w, Some(rect))
    }

    pub(crate) fn rebuild_decor(&self, win: &NotchWindow, dock: Dock, sf: f32) {
        if matches!(dock, Dock::Left | Dock::Right) {
            win.set_has_decor(false);
            return;
        }
        let (w, h) = ((PILL_W * sf).round() as u32, (PILL_H * sf).round() as u32);
        let r = (if dock == Dock::Floating { 28.0 } else { 32.0 }) * *self.scale.borrow() * sf;
        match decor::render(&self.theme.borrow(), *self.body.borrow(), dock, w, h, r, sf) {
            Some(buf) => {
                win.set_decor(Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&buf, w, h)));
                win.set_has_decor(true);
            }
            None => win.set_has_decor(false), // tema default: tanpa hiasan
        }
    }
}

/// Pastikan ukuran jendela native mengikuti hub yang terbuka. Pada hover pertama setelah startup, `set_size`
/// bisa diabaikan atau ditimpa (jendela native belum siap, atau hide/show untuk menyembunyikan taskbar), sehingga
/// hub tergambar terpotong di jendela 300 x 140. Cek ulang beberapa kali dan pasang ulang ukuran bila tidak cocok.
pub(crate) fn settle_expanded_geometry(weak: slint::Weak<NotchWindow>, shell: Rc<Shell>, tries_left: u8) {
    if tries_left == 0 {
        return;
    }
    Timer::single_shot(Duration::from_millis(80), move || {
        let Some(w) = weak.upgrade() else { return };
        if !w.get_expanded() {
            return;
        }
        let (lw, lh) = expanded_size(&w);
        let sf = w.window().scale_factor();
        let want = ((lw as f32 * sf).round() as i32, (lh as f32 * sf).round() as i32);
        let got = w.window().size();
        if (got.width as i32 - want.0).abs() > 2 || (got.height as i32 - want.1).abs() > 2 {
            eprintln!("[Geometry] ukuran hub {}x{} != {}x{}, dipasang ulang", got.width, got.height, want.0, want.1);
            shell.memo.set((None, 0));
            shell.place(&w, (lw, lh));
            settle_expanded_geometry(weak.clone(), shell.clone(), tries_left - 1);
        }
    });
}

/// Perkecil jendela ke ukuran menciut setelah animasi menciut selesai (notch tetap terlihat, seperti Tauri).
/// Saat jendela native berubah ukuran/posisi, Windows bisa menampilkan frame terakhir pada koordinat baru sampai
/// Slint menggambar ulang. Perubahan dijatuhkan tepat setelah vsync DWM supaya gambar ulang (jendela kecil, cepat)
/// selesai sebelum komposisi berikutnya dan frame basi hampir tidak sempat tampil.
pub(crate) fn shrink_window_synced(weak: slint::Weak<NotchWindow>, shell: Rc<Shell>) {
    let Some(w) = weak.upgrade() else { return };
    if w.get_expanded() {
        return;
    }
    // Greeting inline (385 px) masih tampil: jangan potong ke 300 px.
    let target = |w: &NotchWindow| if w.get_greeting_inline_visible() { GREETING_INLINE } else { COLLAPSED };
    let size = target(&w);
    if !window_needs_resize(&w, size) {
        // Ukuran sama (hanya posisi/dekorasi yang bisa berubah): tidak ada frame basi yang perlu disembunyikan.
        shell.place(&w, size);
        return;
    }
    // Cara utama: jendela dibiarkan besar dan hanya persegi notch yang tampil. Tanpa perubahan ukuran tidak ada
    // frame basi, jadi notch tidak berkedip. Jendela baru benar-benar diperkecil bila ini tidak mungkin.
    if shell.clip_to_collapsed(&w, size) {
        return;
    }
    // Jendela akan mengecil sementara notch (mata) masih tampak: frame lama jendela besar tampil di koordinat baru
    // sebagai notch/mata ganda ("hantu"), sama seperti sisi expand(). Sembunyikan notch dulu, beri beberapa frame
    // agar frame kosong sempat sampai ke layar, baru ubah ukuran jendela tepat setelah vsync.
    w.set_geometry_hold(true);
    Timer::single_shot(Duration::from_millis(40), move || {
        let Some(w) = weak.upgrade() else { return };
        // Hub dibuka lagi selama jeda: expand() yang mengatur ukuran, cukup lepas penahan.
        if w.get_expanded() {
            w.set_geometry_hold(false);
            return;
        }
        platform::wait_vsync();
        // Jendela sudah berganti ukuran di bawah frame kosong, jadi notch boleh tampil seketika (tanpa fade-in).
        w.set_hold_instant(true);
        w.set_geometry_hold(false);
        shell.place(&w, target(&w));
        // Kembalikan fade-in normal (dipakai saat hub membuka) setelah animasi pill sempat dievaluasi.
        let weak = w.as_weak();
        Timer::single_shot(Duration::from_millis(200), move || {
            if let Some(w) = weak.upgrade() {
                w.set_hold_instant(false);
            }
        });
    });
}

/// Tampilkan kartu greeting inline (dock atas) dengan aman. Jendela harus membesar 300 -> 385 px; bila itu dilakukan
/// saat notch masih tampak, frame lama muncul di koordinat baru sebagai notch ganda ("hantu"), sama seperti pada
/// `expand()`. Karena itu notch disembunyikan dulu, beberapa frame diberi waktu sampai ke layar, jendela dibesarkan
/// tepat setelah vsync, lalu kartu ditampilkan di jendela yang sudah berukuran benar.
pub(crate) fn begin_greeting_entry(win: &NotchWindow) {
    win.set_greeting_animation_active(true);
    win.set_greeting_entering(true);
    win.set_greeting_exiting(false);
}

/// Lepaskan posisi awal setelah satu frame agar greeting benar-benar turun dari atas.
pub(crate) fn finish_greeting_entry(weak: slint::Weak<NotchWindow>) {
    Timer::single_shot(Duration::from_millis(16), move || {
        if let Some(win) = weak.upgrade() {
            if win.get_greeting_animation_active() && !win.get_greeting_exiting() {
                win.set_greeting_entering(false);
            }
        }
    });
}

/// Pertahankan layer greeting selama animasi keluar bergerak ke bawah.
pub(crate) fn begin_greeting_exit(win: &NotchWindow, weak: slint::Weak<NotchWindow>) {
    win.set_greeting_entering(false);
    win.set_greeting_exiting(true);
    Timer::single_shot(Duration::from_millis(360), move || {
        if let Some(win) = weak.upgrade() {
            if !win.get_greeting_inline_visible() && !win.get_greeting_speech_visible()
                && win.get_greeting_exiting()
            {
                win.set_greeting_animation_active(false);
                win.set_greeting_exiting(false);
            }
        }
    });
}

pub(crate) fn show_greeting_inline(weak: slint::Weak<NotchWindow>, shell: Rc<Shell>) {
    let Some(w) = weak.upgrade() else { return };
    if w.get_expanded() {
        return;
    }
    begin_greeting_entry(&w);
    if !window_needs_resize(&w, GREETING_INLINE) {
        shell.place(&w, GREETING_INLINE);
        w.set_greeting_inline_visible(true);
        finish_greeting_entry(w.as_weak());
        return;
    }
    w.set_geometry_hold(true);
    Timer::single_shot(Duration::from_millis(40), move || {
        let Some(w) = weak.upgrade() else { return };
        // Hub dibuka selama jeda: expand() yang mengatur ukuran, cukup lepas penahan.
        if w.get_expanded() {
            w.set_geometry_hold(false);
            return;
        }
        platform::wait_vsync();
        w.set_hold_instant(true);
        shell.place(&w, GREETING_INLINE);
        w.set_greeting_inline_visible(true);
        w.set_geometry_hold(false);
        finish_greeting_entry(w.as_weak());
        let weak = w.as_weak();
        Timer::single_shot(Duration::from_millis(200), move || {
            if let Some(w) = weak.upgrade() {
                w.set_hold_instant(false);
            }
        });
    });
}

/// True bila ukuran jendela native berbeda dari `size` (piksel logis) setelah dikali skala layar.
pub(crate) fn window_needs_resize(w: &NotchWindow, size: (u32, u32)) -> bool {
    let sf = w.window().scale_factor();
    let got = w.window().size();
    let side = w.get_dock() == 3 || w.get_dock() == 4;
    // Samakan pemeriksaan dengan Shell::geometry: COLLAPSED memilih ukuran efektif
    // berdasarkan overlay aktif, sehingga window_needs_resize tidak menganggap jendela
    // sudah benar ketika HUD/device card membutuhkan ruang tambahan.
    let logical_size = if side && size == COLLAPSED {
        COLLAPSED_SIDE
    } else if size == COLLAPSED && w.get_device_notice_visible() && !side && w.get_dock() < 2 {
        COLLAPSED_DEVICE
    } else if size == COLLAPSED && w.get_hud_visible() && !side {
        COLLAPSED_HUD
    } else if size == COLLAPSED && w.get_nudge_window_expanded() && !side && w.get_dock() < 2 {
        COLLAPSED_NUDGE
    } else if size == COLLAPSED && w.get_idle_clock() && !side {
        COLLAPSED_CLOCK
    } else {
        size
    };
    // Perbandingan ukuran native harus memakai skala UI yang sama dengan geometri aktual.
    let is_collapsed_family = size == COLLAPSED
        || size == GREETING_INLINE
        || size == COLLAPSED_DEVICE
        || size == COLLAPSED_HUD
        || size == COLLAPSED_CLOCK;
    let logical_size = if is_collapsed_family {
        scaled_window_size(w, logical_size)
    } else {
        logical_size
    };
    let want = ((logical_size.0 as f32 * sf).round() as i32, (logical_size.1 as f32 * sf).round() as i32);
    (got.width as i32 - want.0).abs() > 2 || (got.height as i32 - want.1).abs() > 2
}

/// Bagian akhir `expand()`: besarkan jendela, buka hub, dan tampilkan notch lagi (memudar masuk).
pub(crate) fn finish_expand(weak: &slint::Weak<NotchWindow>, shell: &Rc<Shell>, sync: &dyn Fn()) {
    let Some(w) = weak.upgrade() else { return };
    let size = expanded_size(&w);

    // Siapkan ukuran dan posisi native saat Notch masih tersembunyi. Ubah state expanded
    // setelah geometry siap, lalu lepaskan hold paling akhir agar frame pertama sudah memakai
    // ukuran target dan animasi Slint dimulai dari geometri collapsed yang benar.
    shell.place(&w, size);
    w.set_expanded(true);
    sync();
    w.set_geometry_hold(false);

    settle_expanded_geometry(weak.clone(), shell.clone(), 8);
}
