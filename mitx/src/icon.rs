//! Biểu tượng thương hiệu thống nhất cho Sổ tay Cuộc họp · Transcrible Hub.
//! Khối vuông bo góc màu mực (#18181B), 4 cột sóng âm (#F6F5F0) và chấm tròn hổ phách (#F59E0B).

use eframe::egui::{self, Color32, CornerRadius, Rect, Vec2};
use std::sync::Arc;

fn sdf_rrect(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let dx = (x - cx).abs() - (hw - r);
    let dy = (y - cy).abs() - (hh - r);
    let outside = dx.max(0.0).hypot(dy.max(0.0));
    let inside = dx.max(dy).min(0.0);
    outside + inside - r
}

fn alpha_over(dst: [f32; 4], src: [f32; 3], a: f32) -> [f32; 4] {
    let a = a.clamp(0.0, 1.0);
    if a <= 0.0 {
        return dst;
    }
    let ia = 1.0 - a;
    let out_a = a + dst[3] * ia;
    if out_a <= 1e-6 {
        return [0.0; 4];
    }
    [
        (src[0] * a + dst[0] * dst[3] * ia) / out_a,
        (src[1] * a + dst[1] * dst[3] * ia) / out_a,
        (src[2] * a + dst[2] * dst[3] * ia) / out_a,
        out_a,
    ]
}

/// Tạo `IconData` 64×64 RGBA anti-aliased cho thanh tiêu đề & taskbar Windows.
pub fn app_icon() -> Arc<egui::IconData> {
    const SIZE: usize = 64;
    let bg = [24.0 / 255.0, 24.0 / 255.0, 27.0 / 255.0];      // #18181B
    let fg = [246.0 / 255.0, 245.0 / 255.0, 240.0 / 255.0];   // #F6F5F0
    let dot = [245.0 / 255.0, 158.0 / 255.0, 11.0 / 255.0];   // #F59E0B
    let bars: [(f32, f32, f32, f32, f32); 4] = [
        (17.0, 32.0, 3.0, 7.0, 3.0),
        (27.0, 32.0, 3.0, 16.0, 3.0),
        (37.0, 32.0, 3.0, 12.0, 3.0),
        (47.0, 32.0, 3.0, 5.0, 3.0),
    ];

    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for iy in 0..SIZE {
        let y = iy as f32 + 0.5;
        for ix in 0..SIZE {
            let x = ix as f32 + 0.5;
            let mut col = [0.0f32; 4];
            let a_bg = (0.5 - sdf_rrect(x, y, 32.0, 32.0, 32.0, 32.0, 14.0)).clamp(0.0, 1.0);
            col = alpha_over(col, bg, a_bg);
            if a_bg > 0.0 {
                for (cx, cy, hw, hh, r) in bars {
                    let a_bar = (0.5 - sdf_rrect(x, y, cx, cy, hw, hh, r)).clamp(0.0, 1.0) * a_bg;
                    col = alpha_over(col, fg, a_bar);
                }
                let d_dot = (x - 51.0).hypot(y - 14.0) - 4.5;
                let a_dot = (0.5 - d_dot).clamp(0.0, 1.0) * a_bg;
                col = alpha_over(col, dot, a_dot);
            }
            let idx = (iy * SIZE + ix) * 4;
            rgba[idx] = (col[0] * 255.0).round() as u8;
            rgba[idx + 1] = (col[1] * 255.0).round() as u8;
            rgba[idx + 2] = (col[2] * 255.0).round() as u8;
            rgba[idx + 3] = (col[3] * 255.0).round() as u8;
        }
    }

    Arc::new(egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    })
}

/// Vẽ đúng cùng biểu tượng brand mark dạng vector sắc nét trên Sidebar.
pub fn draw_brand_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let s = size / 64.0;
    let p = ui.painter();
    let ox = rect.left();
    let oy = rect.top();

    let bg = Color32::from_rgb(0x18, 0x18, 0x1B);
    let fg = Color32::from_rgb(0xF6, 0xF5, 0xF0);
    let dot = Color32::from_rgb(0xF5, 0x9E, 0x0B);

    p.rect_filled(rect, CornerRadius::same((14.0 * s).round() as u8), bg);

    let bar_r = CornerRadius::same((3.0 * s).round().max(1.0) as u8);
    for (bx, by, bw, bh) in [
        (14.0, 25.0, 6.0, 14.0),
        (24.0, 16.0, 6.0, 32.0),
        (34.0, 20.0, 6.0, 24.0),
        (44.0, 27.0, 6.0, 10.0),
    ] {
        let r = Rect::from_min_size(
            egui::pos2(ox + bx * s, oy + by * s),
            Vec2::new(bw * s, bh * s),
        );
        p.rect_filled(r, bar_r, fg);
    }

    p.circle_filled(egui::pos2(ox + 51.0 * s, oy + 14.0 * s), 4.5 * s, dot);
}
