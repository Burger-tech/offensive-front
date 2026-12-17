//! The campaign's enamel medallions and hand-cut brass frames.
use super::*;

pub(super) fn plate(x: f32, y: f32, w: f32, h: f32, cut: f32, c: Color) {
    let k = cut.min(h * 0.45).min(w * 0.45);
    draw_rectangle(x + k, y, w - 2. * k, h, c);
    for (left, s) in [(x, 1.), (x + w, -1.)] {
        let right = left + s * k;
        draw_rectangle(left.min(right), y + k, k, h - 2. * k, c);
        draw_triangle(vec2(left, y + k), vec2(right, y), vec2(right, y + k), c);
        draw_triangle(
            vec2(left, y + h - k),
            vec2(right, y + h - k),
            vec2(right, y + h),
            c,
        );
    }
}

pub(super) fn frame(x: f32, y: f32, w: f32, h: f32) {
    let k = if h > 43. { 10. } else { 5. };
    plate(x, y + 3., w, h, k, Color::new(0.01, 0.025, 0.05, 0.48));
    plate(x, y, w, h, k, rgb(0x392b20));
    plate(x + 1., y + 1., w - 2., h - 2., k - 1., rgb(0xb29055));
    plate(x + 2., y + 2., w - 4., h - 4., k - 1., rgb(0x0c1e30));
    plate(x + 4., y + 4., w - 8., h - 8., k - 2., rgb(0x142e42));
    draw_line(x + k, y + 1., x + w - k, y + 1., 1., rgb(0xffde91));
    if h > 43. {
        for (a, dx) in [(x + 7., 1.), (x + w - 7., -1.)] {
            for (b, dy) in [(y + 7., 1.), (y + h - 7., -1.)] {
                draw_line(a, b + dy * 7., a + dx * 7., b, 1., rgb(0xcd9f5b));
                draw_line(a + dx * 7., b, a + dx * 21., b, 1., rgb(0x826c49));
                draw_poly(a + dx * 3., b + dy * 3., 4, 2.1, 0., GOLD);
            }
        }
    }
}

impl Ui<'_> {
    pub(super) fn seal(&self, id: usize, x: f32, y: f32, size: f32) {
        let source = Rect::new((id % 5) as f32 * 128., (id / 5) as f32 * 128., 128., 128.);
        draw_texture_ex(
            self.regalia,
            x - size / 2.,
            y - size / 2.,
            WHITE,
            DrawTextureParams {
                source: Some(source),
                dest_size: Some(Vec2::splat(size)),
                ..Default::default()
            },
        );
    }
    pub(super) fn command(
        &mut self,
        index: usize,
        label: &str,
        x: f32,
        y: f32,
        selected: bool,
    ) -> bool {
        let hover = self.area(x, y + 4., 88., 80.);
        if selected || hover {
            plate(
                x + 1.,
                y + 6.,
                86.,
                76.,
                8.,
                if selected {
                    rgb(0xe0b66c)
                } else {
                    rgb(0x728e94)
                },
            );
            plate(
                x + 2.,
                y + 7.,
                84.,
                74.,
                7.,
                if selected {
                    rgb(0x215479)
                } else {
                    rgb(0x274556)
                },
            );
        }
        self.seal(5 + index, x + 44., y + 29., if hover { 47. } else { 43. });
        let ink = if selected { GOLD } else { rgb(0xf8ebce) };
        let sz = if label.len() > 7 { 12. } else { 13. };
        let width = measure_text(label, Some(self.title), 40, sz / 40.).width;
        engraved(self.title, label, x + 44. - width / 2., y + 69., sz, ink);
        let key = access::current()
            .hint([KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4][index]);
        self.text(
            &key,
            x + 5.,
            y + 19.,
            if key.len() > 2 { 9. } else { 12. },
            FAINT,
        );
        if hover && self.click {
            crate::audio::play(crate::audio::Sfx::Click);
            return true;
        }
        false
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Banner placement needs independent player, ally and human flags"
    )]
    pub(super) fn banner(
        &self,
        id: usize,
        p: Vec2,
        army: i64,
        player: bool,
        ally: bool,
        human: bool,
        placed: &mut Vec<Rect>,
    ) {
        let text = NAMES[id];
        let size = 17.;
        let soldiers = if army >= 1_000_000 {
            format!("{:.1}m", army as f32 / 1e6)
        } else if army >= 1000 {
            format!("{:.1}k", army as f32 / 1000.)
        } else {
            army.to_string()
        };
        let tw = measure_text(text, Some(self.title), 40, size / 40.).width;
        let width = tw + self.width_of(&soldiers, 14.) + 79.;
        let x = p.x - width / 2.;
        let y = p.y - 17.;
        let rect = Rect::new(x - 10., y - 6., width + 20., 50.);
        if placed.iter().any(|r| r.overlaps(&rect)) {
            return;
        }
        placed.push(rect);
        let c = team(id);
        let rim = if player || ally { GOLD } else { rgb(0xb99965) };
        let side = vec2(7., 0.);
        draw_triangle(
            p - side + Vec2::Y * 15.,
            p + side + Vec2::Y * 15.,
            p + Vec2::Y * 24.,
            rim,
        );
        plate(x, y + 2., width, 34., 10., rgb(0x201f25));
        plate(x, y, width, 34., 10., rim);
        plate(x + 1.5, y + 1.5, width - 3., 31., 9., rgb(0x102037));
        plate(
            x + 3.,
            y + 3.,
            tw + 35.,
            28.,
            7.,
            Color::new(c.r * 0.48, c.g * 0.48, c.b * 0.52, 1.),
        );
        draw_line(x + 18., y + 29., x + tw + 32., y + 29., 2., c);
        engraved(self.title, text, x + 26., y + 23., size, WHITE);
        self.text(&soldiers, x + tw + 54., y + 22., 14., GOLD);
        let at = vec2(x + tw + 44., p.y);
        draw_triangle(
            at + vec2(-5., -4.),
            at + vec2(5., -4.),
            at + vec2(0., 6.),
            FAINT,
        );
        draw_rectangle(at.x - 5., at.y - 6., 10., 4., FAINT);
        if player {
            self.seal(4, x + 2., p.y, 42.)
        } else {
            draw_circle(x + 2., p.y, 19., rim);
            draw_circle(x + 2., p.y, 17., rgb(0x13263b));
            crest(x + 2., p.y, c);
            if human {
                draw_circle(x + 15., p.y - 13., 4., WHITE)
            }
        }
    }
}
