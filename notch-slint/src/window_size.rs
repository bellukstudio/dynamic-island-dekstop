//! Ukuran jendela notch (menciut/melebar) dan aturan drop file ke Shelf.

use crate::*;

// Ruang saat menciut mencakup bubble 280 x 90 px dan pil setengah lingkaran dock bawah.
pub(crate) const COLLAPSED: (u32, u32) = (300, 140);
// HUD memakai badan Notch selebar 300 px + 10 px telinga di setiap sisi.
pub(crate) const COLLAPSED_HUD: (u32, u32) = (320, 140);
// Pesan Conversation Moments / Focus Companion: badan 288 px + telinga,
// sisakan ruang native agar kedua telinga tetap utuh dan tidak terpotong.
pub(crate) const COLLAPSED_NUDGE: (u32, u32) = (320, 140);
// Kartu perangkat Tauri: badan 340 x 74 px + ruang telinga 10 px di kiri/kanan.
pub(crate) const COLLAPSED_DEVICE: (u32, u32) = (360, 140);
// Wajah jam menampilkan waktu dan tanggal berdampingan; sediakan ruang lebih lebar.
pub(crate) const COLLAPSED_CLOCK: (u32, u32) = (360, 140);
// Side dock: window 300 x 262 px memuat pil vertikal 60 x 120 dan bubble 230 px.
pub(crate) const COLLAPSED_SIDE: (u32, u32) = (300, 262);
// Greeting inline memerlukan ruang horizontal tambahan di sekitar badan Notch.
pub(crate) const GREETING_INLINE: (u32, u32) = (420, 112);
// 580 x 202 untuk pil + jalur di bawahnya (celah 8 px + tombol Pusatkan 22 px).
pub(crate) const EXPANDED: (u32, u32) = (612, 240);
/// Dashboard Currency membutuhkan ruang vertikal untuk konverter dan ringkasan pasar.
pub(crate) const EXPANDED_CURRENCY: (u32, u32) = (812, 558);
/// Hub Reminder menyediakan ruang untuk header, banner aktif, form dan daftar tanpa terpotong.
pub(crate) const EXPANDED_REMINDER: (u32, u32) = (812, 540);
/// Hub catatan yang diperluas (300 px) + jalur Pusatkan di bawahnya.
pub(crate) const EXPANDED_TALL: (u32, u32) = (612, 338);

/// Hub Ramadan (780 x 540) + jalur Pusatkan dan telinga.
pub(crate) const EXPANDED_RAMADAN: (u32, u32) = (812, 578);

/// Ukuran native untuk mode notch menciut mengikuti skala UI. Isi Slint sudah memakai
/// ui-scale; tanpa ukuran window yang sama-sama diskalakan, badan/telinga terpotong
/// pada skala besar (terutama mini-player 220 px dan greeting inline 385 px).
pub(crate) fn scaled_window_size(w: &NotchWindow, size: (u32, u32)) -> (u32, u32) {
    let scale = w.get_ui_scale().clamp(0.5, 1.5);
    (
        (size.0 as f32 * scale).round() as u32,
        (size.1 as f32 * scale).round() as u32,
    )
}

pub(crate) fn expanded_size(w: &NotchWindow) -> (u32, u32) {
    let base = if w.get_page_id() == "prayer" && w.get_ramadan_enabled() {
        EXPANDED_RAMADAN
    } else if w.get_page_id() == "currency" {
        EXPANDED_CURRENCY
    } else if w.get_page_id() == "reminder" {
        EXPANDED_REMINDER
    } else if w.get_page_id() == "notes" && w.get_notes_expanded() {
        EXPANDED_TALL
    } else {
        EXPANDED
    };

    // Dock samping memusatkan pill secara vertikal. Berbeda dengan dock atas/bawah,
    // jalur tombol Pusatkan berada di sisi bawah pill, sehingga perlu ruang tambahan.
    // Selisih 62 px memberi ruang untuk gap 8 px + chip 22 px + hit-area 30 px.
    if matches!(w.get_dock(), 3 | 4) {
        (base.0, base.1 + 24)
    } else {
        base
    }
}

/// File yang dilepas ke notch masuk ke Shelf kecuali halaman Convert sedang terbuka (halaman itu punya antrean sendiri)
/// atau halaman Shelf dimatikan di pengaturan. Dibaca langsung dari UI agar mengikuti perubahan pengaturan.
pub(crate) fn shelf_accepts_drop(w: &NotchWindow) -> bool {
    !(w.get_expanded() && w.get_page_id() == "convert") && w.get_active_pages().iter().any(|p| p == "shelf")
}
