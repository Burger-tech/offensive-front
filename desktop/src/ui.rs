use crate::{access, game::*, world::*, App, Place, ACCESS, CHAT, KEYS, RESIGN};
use macroquad::prelude::*;
#[path = "regalia.rs"]
mod regalia;
use regalia::plate;
type HoverCard = (String, Vec<(String, Color)>, Color);
pub const GOLD: Color = Color::new(1., 0.822, 0.488, 1.);
const FAINT: Color = Color::new(0.69, 0.776, 0.82, 1.);
fn engraved(font: &Font, s: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text_ex(
        s,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: 40,
            font_scale: size / 40.,
            color,
            ..Default::default()
        },
    );
}
pub fn box_at(x: f32, y: f32, w: f32, h: f32) {
    regalia::frame(x, y, w, h);
}
fn crest(x: f32, y: f32, c: Color) {
    let p = vec2(x, y);
    draw_triangle(
        p + vec2(-10., -7.),
        p + vec2(10., -7.),
        p + vec2(0., 12.),
        c,
    );
    draw_rectangle(x - 10., y - 11., 20., 11., c);
    draw_triangle(
        p + vec2(0., -11.),
        p + vec2(10., -11.),
        p + vec2(0., 12.),
        Color::new(0., 0., 0., 0.17),
    )
}
pub struct Ui<'a> {
    regalia: &'a Texture2D,
    body: &'a Font,
    title: &'a Font,
    pub mouse: Vec2,
    pub used: bool,
    click: bool,
    pub w: f32,
    pub h: f32,
}
impl<'a> Ui<'a> {
    fn width_of(&self, s: &str, size: f32) -> f32 {
        measure_text(s, Some(self.body), 40, size / 40.).width
    }
    fn text(&self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        engraved(self.body, s, x, y, size, c)
    }
    fn center(&self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        self.text(s, x - self.width_of(s, size) / 2., y, size, c)
    }
    pub fn new(body: &'a Font, title: &'a Font, regalia: &'a Texture2D) -> Self {
        Self::scaled(body, title, regalia, false)
    }
    fn scaled(body: &'a Font, title: &'a Font, regalia: &'a Texture2D, modal: bool) -> Self {
        let s = access::current().factor(screen_width(), screen_height(), modal);
        let w = screen_width() / s;
        let h = screen_height() / s;
        let mut camera = Camera2D::from_display_rect(Rect::new(0., 0., w, h));
        camera.zoom.y *= -1.;
        set_camera(&camera);
        Self {
            regalia,
            body,
            title,
            mouse: Vec2::from(mouse_position()) / s,
            used: false,
            click: is_mouse_button_released(MouseButton::Left),
            w,
            h,
        }
    }
    fn area(&mut self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let hover = Rect::new(x, y, w, h).contains(self.mouse);
        self.used |= hover;
        hover
    }
    fn button(&mut self, s: &str, x: f32, y: f32, w: f32, selected: bool) -> bool {
        let hover = self.area(x, y, w, 38.);
        let rim = if selected {
            rgb(0xffe29e)
        } else if hover {
            GOLD
        } else {
            rgb(0x697c83)
        };
        let fill = if selected {
            rgb(0xe9ba67)
        } else if hover {
            rgb(0x365e71)
        } else {
            rgb(0x1d3d52)
        };
        plate(x, y + 2., w, 38., 6., rgb(0x091b2d));
        plate(x, y, w, 38., 6., rim);
        plate(x + 1., y + 1., w - 2., 36., 5., fill);
        draw_line(
            x + 6.,
            y + 2.,
            x + w - 6.,
            y + 2.,
            1.,
            if selected {
                rgb(0xffefb5)
            } else {
                rgb(0x456679)
            },
        );
        if selected && w >= 120. {
            for cx in [x + 10., x + w - 10.] {
                draw_poly(cx, y + 19., 4, 3., 0., rgb(0x8c6029));
            }
        }
        let ink = if selected { rgb(0x162637) } else { WHITE };
        if w > 400. || w == 88. {
            {
                let f = self.title;
                let sz = if w > 400. { 18. } else { 13. };
                let tw = measure_text(s, Some(f), 40, sz / 40.).width;
                engraved(f, s, x + (w - tw) / 2., y + 25., sz, ink)
            }
        } else {
            let size = 18. * ((w - 18.) / self.width_of(s, 18.)).min(1.);
            self.center(s, x + w / 2., y + 25., size, ink)
        }
        if hover && self.click {
            crate::audio::play(crate::audio::Sfx::Click)
        }
        hover && self.click
    }
    fn slider(&mut self, x: f32, y: f32, w: f32, n: usize, lo: usize, hi: usize) -> usize {
        let k = (n - lo) as f32 / (hi - lo) as f32;
        draw_rectangle(x, y - 2., w, 4., rgb(0x3a5362));
        draw_rectangle(x, y - 2., w * k, 4., GOLD);
        draw_poly(x + w * k, y, 4, 9., 0., rgb(0x273242));
        draw_poly(x + w * k, y, 4, 7., 0., GOLD);
        draw_poly(x + w * k, y, 4, 3., 0., rgb(0x815128));
        if self.area(x - 5., y - 13., w + 10., 26.) && is_mouse_button_down(MouseButton::Left) {
            return lo
                + (((self.mouse.x - x) / w).clamp(0., 1.) * (hi - lo) as f32).round() as usize;
        }
        n
    }
    pub fn performance(&self, fps: f64, fast: bool, trace: bool, near: bool) {
        if !cfg!(target_arch = "wasm32") {
            box_at(self.w - 219., 120., 204., 29.);
            let state = if fast || !trace {
                "Off"
            } else if near {
                "On"
            } else {
                "Distant view"
            };
            self.center(
                &format!("F4: Ray tracing • {state}"),
                self.w - 117.,
                140.,
                15.,
                GOLD,
            );
        }
        box_at(self.w - 219., 88., 204., 29.);
        self.center(
            &format!(
                "{fps:.0} FPS  •  F2: {}",
                if fast { "Performance" } else { "Quality" }
            ),
            self.w - 117.,
            108.,
            15.,
            GOLD,
        );
    }
    pub fn hud(&mut self, a: &mut App, font: &Font, mat: Mat4) {
        let (w, h) = (self.w, self.h);
        if a.panel == 7 {
            self.welcome(a, font);
            return;
        }
        let watching = a.watching();
        let pause_menu = a.panel >= 3 && a.panel != 8;
        if pause_menu {
            self.click = false
        }
        let screen = |i: usize, high: f32| {
            let p = coord(i) + Vec3::Y * high;
            let v = mat * p.extend(1.);
            vec2(w * (1. + v.x / v.w) * 0.5, h * (1. - v.y / v.w) * 0.5)
        };
        let project = |p: Vec3| -> Option<Vec2> {
            let v = mat * p.extend(1.);
            (v.w > 1.).then(|| vec2(w * (1. + v.x / v.w) * 0.5, h * (1. - v.y / v.w) * 0.5))
        };
        // Attack routes: yours in gold, invasions of your land in red.
        let t = get_time() as f32;
        for (id, o) in a
            .game
            .realms
            .iter()
            .enumerate()
            .skip(1)
            .flat_map(|(id, r)| r.waves.iter().map(move |o| (id, o)))
        {
            let mine = id == a.id;
            if !watching && !mine && o.enemy != a.id {
                continue;
            }
            let Some(from) = a.labels[id].map(|l| l.at) else {
                continue;
            };
            let to = coord(o.target) + Vec3::Y * a.ground[o.target];
            let span = from.distance(to);
            if span < 12. {
                continue;
            }
            let c = if watching {
                team(id)
            } else if mine {
                GOLD
            } else {
                rgb(0xff5a4a)
            };
            let lift = (span * 0.22).clamp(6., 140.);
            let arc = |k: f32| from.lerp(to, k) + Vec3::Y * (4. + lift * 4. * k * (1. - k));
            let pts: Vec<_> = (0..=24)
                .filter_map(|i| project(arc(i as f32 / 24.)))
                .collect();
            if pts.len() < 25 {
                continue;
            }
            for pair in pts.windows(2) {
                draw_line(
                    pair[0].x,
                    pair[0].y,
                    pair[1].x,
                    pair[1].y,
                    7.,
                    Color::new(0., 0., 0., 0.35),
                );
            }
            for (i, pair) in pts.windows(2).enumerate() {
                let dash = ((i as f32 - t * 7.).rem_euclid(4.)) < 2.3;
                let mut col = c;
                col.a = if dash { 1. } else { 0.45 };
                draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, 4., col);
            }
            let tip = pts[24];
            let dir = (tip - pts[22]).normalize_or_zero();
            let side = vec2(-dir.y, dir.x);
            draw_triangle(
                tip + dir * 6.,
                tip - dir * 10. + side * 8.,
                tip - dir * 10. - side * 8.,
                c,
            );
            draw_circle_lines(tip.x, tip.y, 13. + (t * 5.).sin() * 3., 2., c);
            let label = format!("{}", o.budget);
            let lw = self.width_of(&label, 14.) + 14.;
            let mid = pts[12];
            draw_rectangle(
                mid.x - lw / 2.,
                mid.y - 22.,
                lw,
                20.,
                Color::new(0.02, 0.065, 0.09, 0.82),
            );
            draw_rectangle(mid.x - lw / 2., mid.y - 22., lw, 2., c);
            self.center(&label, mid.x, mid.y - 7., 14., WHITE);
        }
        // Fort protection rings: yours in gold, rivals' in their colors when zoomed in.
        let ring = |c: Vec3, color: Color, width: f32| {
            let pts: Vec<Option<Vec2>> = (0..=48)
                .map(|k| {
                    let ang = k as f32 / 48. * std::f32::consts::TAU;
                    let p = c + vec3(ang.cos(), 0., ang.sin()) * FORT_RADIUS;
                    let i = tile(p);
                    project(vec3(p.x, a.ground[i].max(0.) + 0.8, p.z))
                })
                .collect();
            for (k, pair) in pts.windows(2).enumerate() {
                if let (Some(p), Some(q)) = (pair[0], pair[1]) {
                    let mut col = color;
                    col.a *= if k % 2 == 0 { 1. } else { 0.45 };
                    draw_line(p.x, p.y, q.x, q.y, width, col);
                }
            }
        };
        let close = a.view.1 < 1300.;
        for (id, r) in a.game.realms.iter().enumerate().skip(1) {
            if !watching && id != a.id && !close {
                continue;
            }
            for &f in &r.forts {
                let mut c = if id == a.id { GOLD } else { team(id) };
                c.a = if id == a.id { 0.7 } else { 0.5 };
                ring(coord(f), c, 2.);
            }
        }
        // Placement previews.
        if a.panel == 0 {
            if let (Some(mode), Some(i)) = (a.placing, a.hover) {
                let me = &a.game.realms[a.id];
                let pulse = 0.4 + 0.3 * (t * 5.).sin().abs();
                let tint = |ok: bool| {
                    let mut c = if ok { rgb(0x9be27a) } else { rgb(0xff7a66) };
                    c.a = pulse;
                    c
                };
                match mode {
                    Place::Fort if atlas().map[i] != 255 => {
                        let ok = a.game.tiles[i] as usize == a.id
                            && me.gold >= me.fort_price()
                            && me.forts.len() < MAX_FORTS
                            && !me
                                .forts
                                .iter()
                                .any(|&f| coord(f).distance(coord(i)) < FORT_SPACING);
                        ring(coord(i), tint(ok), 3.);
                    }
                    Place::Warship if atlas().map[i] == 255 => {
                        let ok = !me.ports.is_empty() && me.gold >= me.warship_price();
                        let c = coord(i);
                        let pts: Vec<_> = (0..=40)
                            .filter_map(|k| {
                                let ang = k as f32 / 40. * std::f32::consts::TAU;
                                project(c + vec3(ang.cos(), 0., ang.sin()) * GUN_RANGE + Vec3::Y)
                            })
                            .collect();
                        for pair in pts.windows(2) {
                            draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, 2.5, tint(ok));
                        }
                    }
                    Place::Port if atlas().map[i] != 255 => {
                        let ok = a.game.tiles[i] as usize == a.id && coastal(i);
                        if let Some(p) = project(coord(i) + Vec3::Y * (a.ground[i] + 1.)) {
                            draw_circle_lines(p.x, p.y, 16., 3., tint(ok));
                        }
                    }
                    Place::Road => {
                        let mut path = a.road.clone();
                        let valid = path.last().is_some_and(|&j| road_segment(j, i));
                        path.push(i);
                        route_line(&path, &project, &a.ground, tint(valid), t, 4.);
                        for &point in &a.road {
                            if let Some(p) = project(coord(point) + Vec3::Y * a.ground[point]) {
                                draw_circle(p.x, p.y, 3., GOLD)
                            }
                        }
                    }
                    Place::Route => {
                        if let Some((path, _)) = &a.plan.2 {
                            if a.plan.0 == a.game.tiles[i] as usize {
                                let mut c = GOLD;
                                c.a = 0.85;
                                route_line(path, &project, &a.ground, c, t, 3.);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        // Keep custom roads legible in the strategic view, outside the local terrain texture.
        if a.distance > 500. {
            for r in a
                .game
                .realms
                .iter()
                .flat_map(|r| &r.routes)
                .filter(|r| r.road)
            {
                for pair in r.path.windows(2) {
                    let at = |i| project(coord(i) + Vec3::Y * a.ground[i]);
                    if let (Some(p), Some(q)) = (at(pair[0]), at(pair[1])) {
                        draw_line(p.x, p.y, q.x, q.y, 3., rgb(0x69442a));
                        draw_line(p.x, p.y, q.x, q.y, 1.5, rgb(0xeac78c));
                    }
                }
            }
        }
        // Trade routes: yours while trading or planning, partners' routes into your ports too.
        if watching || a.panel == 8 || a.placing == Some(Place::Route) {
            for (id, r) in a.game.realms.iter().enumerate().skip(1) {
                for rt in &r.routes {
                    if !watching && id != a.id && rt.partner != a.id {
                        continue;
                    }
                    let mut c = if id == a.id { GOLD } else { team(id) };
                    c.a = 0.55;
                    route_line(&rt.path, &project, &a.ground, c, t, 2.);
                }
            }
        }
        // Warship health, shown when zoomed in.
        if a.view.1 < 1400. {
            for (id, r) in a.game.realms.iter().enumerate().skip(1) {
                for w in &r.warships {
                    let (x, z, _, _) = w.locate(a.lerp.min(1.) * WARSHIP_SPEED);
                    if let Some(p) = project(vec3(x, 30., z)) {
                        let k = (w.hp as f32 / WARSHIP_HP as f32).clamp(0., 1.);
                        draw_rectangle(
                            p.x - 19.,
                            p.y - 5.,
                            38.,
                            7.,
                            Color::new(0.02, 0.065, 0.09, 0.85),
                        );
                        draw_rectangle(
                            p.x - 18.,
                            p.y - 4.,
                            36. * k,
                            5.,
                            Color::new(1. - k * 0.6, 0.35 + k * 0.5, 0.3, 1.),
                        );
                        draw_rectangle_lines(
                            p.x - 19.,
                            p.y - 5.,
                            38.,
                            7.,
                            1.5,
                            if id == a.id { GOLD } else { team(id) },
                        );
                    }
                }
            }
        }
        // Fleets at sea: remaining course for yours and those bound for your shore, troop tags on all.
        for (id, r) in a.game.realms.iter().enumerate().skip(1) {
            for f in &r.fleets {
                let beach = *f.route.last().unwrap_or(&0);
                let mine = id == a.id;
                let hostile = !mine
                    && (a.game.tiles[beach] as usize == a.id
                        || a.game.tiles[f.target] as usize == a.id);
                let (x, z, _, _) = f.locate(a.lerp.min(1.) * SAIL);
                let here = vec3(x, 0., z);
                if watching || mine || hostile {
                    let c = if watching {
                        team(id)
                    } else if mine {
                        GOLD
                    } else {
                        rgb(0xff5a4a)
                    };
                    let mut course = vec![here];
                    let mut walked = 0.;
                    for pair in f.route.windows(2) {
                        let d = coord(pair[0]).distance(coord(pair[1]));
                        if walked + d > f.at {
                            course.push(coord(pair[1]));
                        }
                        walked += d;
                    }
                    let mut pts = vec![];
                    for pair in course.windows(2) {
                        let n = (pair[0].distance(pair[1]) / 5.).ceil().max(1.) as usize;
                        for k in 0..n {
                            pts.push(pair[0].lerp(pair[1], k as f32 / n as f32) + Vec3::Y * 1.5);
                        }
                    }
                    pts.push(*course.last().unwrap() + Vec3::Y * 1.5);
                    for (k, pair) in pts.windows(2).enumerate() {
                        if let (Some(p), Some(q)) = (project(pair[0]), project(pair[1])) {
                            let mut col = c;
                            col.a = if (k as f32 - t * 6.).rem_euclid(4.) < 2. {
                                0.95
                            } else {
                                0.35
                            };
                            draw_line(p.x, p.y, q.x, q.y, 3., col);
                        }
                    }
                    if let Some(end) = project(coord(beach) + Vec3::Y * (a.ground[beach] + 1.)) {
                        draw_circle_lines(end.x, end.y, 9. + (t * 4.).sin() * 2., 2., c);
                    }
                }
                if let Some(p) = project(here + Vec3::Y * 24.) {
                    let label = format!("{}", f.troops);
                    let lw = self.width_of(&label, 13.) + 22.;
                    let c = if mine {
                        GOLD
                    } else if hostile {
                        rgb(0xff5a4a)
                    } else {
                        team(id)
                    };
                    draw_rectangle(
                        p.x - lw / 2.,
                        p.y - 18.,
                        lw,
                        18.,
                        Color::new(0.02, 0.065, 0.09, 0.82),
                    );
                    draw_rectangle(p.x - lw / 2., p.y - 18., 3., 18., c);
                    draw_triangle(
                        vec2(p.x - 4., p.y),
                        vec2(p.x + 4., p.y),
                        vec2(p.x, p.y + 5.),
                        Color::new(0.02, 0.065, 0.09, 0.82),
                    );
                    self.center(&label, p.x + 2., p.y - 5., 13., WHITE);
                }
            }
        }
        // Realm names sit on the territory itself and grow with it.
        let mut order: Vec<usize> = (1..a.labels.len())
            .filter(|&i| a.labels[i].is_some())
            .collect();
        order.sort_by_key(|&i| (i != a.id, std::cmp::Reverse(a.game.realms[i].area)));
        let mut placed: Vec<Rect> = vec![];
        for id in order {
            let Some(l) = a.labels[id] else { continue };
            let r = &a.game.realms[id];
            let Some(mut p) = project(l.at + Vec3::Y * 3.) else {
                continue;
            };
            let right = mat.inverse().transform_vector3(Vec3::X).normalize_or_zero();
            let span =
                project(l.at + Vec3::Y * 3. + right * l.radius).map_or(0., |q| q.distance(p));
            let you = !watching && id == a.id;
            // Keep close-up labels above the battlements, not across the roofs.
            let capital = coord(atlas().capitals[id - 1]);
            let near_keep = a.view.1 < 520. && l.at.distance(capital) < 65.;
            let size = if near_keep {
                if a.view.1 < 115. && you {
                    continue;
                }
                let Some(top) =
                    project(capital + Vec3::Y * (a.ground[atlas().capitals[id - 1]] + 31.))
                else {
                    continue;
                };
                p = top - Vec2::Y * 29.;
                18.
            } else {
                (span * 0.32).clamp(if you { 13. } else { 10. }, 34.)
            };
            if span < 9. && !you {
                continue;
            }
            if p.y < 90. || p.y > h - 20. || p.x < -40. || p.x > w + 40. {
                continue;
            }
            let allied = !watching && a.game.realms[a.id].allied(id);
            if a.view.1 < 1150. && !pause_menu {
                self.banner(
                    id,
                    p,
                    r.army,
                    you,
                    allied,
                    a.human[id] && !a.game.realms[id].resigned,
                    &mut placed,
                );
                continue;
            }
            let name = NAMES[id];
            let ink = if you || allied { GOLD } else { WHITE };
            let tw = measure_text(name, Some(font), 40, size / 40.).width;
            let rect = Rect::new(p.x - tw / 2. - 4., p.y - size, tw + 8., size * 1.75 + 6.);
            if placed.iter().any(|q| q.overlaps(&rect)) {
                continue;
            }
            placed.push(rect);
            for (dx, dy) in [(1.5, 1.5), (-1., 1.), (1., -1.), (0., 2.)] {
                engraved(
                    font,
                    name,
                    p.x - tw / 2. + dx,
                    p.y + dy,
                    size,
                    Color::new(0.01, 0.03, 0.05, 0.75),
                );
            }
            engraved(font, name, p.x - tw / 2., p.y, size, ink);
            let army = if r.army >= 10000 {
                format!("{:.0}k", r.army as f32 / 1000.)
            } else {
                format!("{:.1}k", r.army as f32 / 1000.)
            };
            let small = (size * 0.62).max(11.);
            let aw = self.width_of(&army, small);
            self.text(
                &army,
                p.x - aw / 2. + 1.,
                p.y + small + 5.,
                small,
                Color::new(0.01, 0.03, 0.05, 0.8),
            );
            self.text(&army, p.x - aw / 2., p.y + small + 4., small, team(id));
            if (a.human[id] && !a.game.realms[id].resigned) && !you {
                draw_circle(p.x - tw / 2. - 9., p.y - size * 0.35, 3.5, team(id))
            }
        }
        if let Some(player) = &a.playback {
            self.used = true;
            self.click = is_mouse_button_released(MouseButton::Left);
            let x = w / 2. - 305.;
            box_at(x, 16., 610., 64.);
            let status = if player.status.is_empty() {
                "Replay"
            } else {
                player.status
            };
            self.text(
                &format!("{}  •  Day {}", status, 1 + a.game.steps / 20),
                x + 16.,
                54.,
                17.,
                GOLD,
            );
            if self.button(
                if a.paused { "Play" } else { "Pause" },
                x + 298.,
                30.,
                84.,
                false,
            ) {
                a.toggle()
            }
            if self.button(&format!("{}x", a.speed), x + 390., 30., 62., true) {
                a.faster()
            }
            if self.button("Exit replay", x + 460., 30., 134., false) {
                let full = a.full;
                *a = App::new();
                a.full = full;
            }
            return;
        }
        // Chronicle of recent events, newest on top.
        let now = get_time();
        a.feed.retain(|e| e.1 > now);
        for (k, (msg, until, c)) in a.feed.iter().rev().enumerate() {
            let fade = ((until - now) as f32).min(1.);
            let fw = self.width_of(msg, 15.) + 30.;
            let fy = 92. + k as f32 * 30.;
            draw_rectangle(
                w - 14. - fw,
                fy,
                fw,
                25.,
                Color::new(0.03, 0.08, 0.12, 0.86 * fade),
            );
            let mut bar = *c;
            bar.a = fade;
            draw_rectangle(w - 14. - fw, fy, 3., 25., bar);
            let mut ink = WHITE;
            ink.a = fade;
            self.text(msg, w - fw + 1., fy + 18., 15., ink);
        }
        // Hover card: who holds the land and what an advance commits.
        if let Some(i) = a.hover.filter(|_| {
            let fronts = a.game.realms[a.id].waves.len() as f32;
            let over_fronts = self.mouse.x < 262. && self.mouse.y > h - 150. - fronts * 30.;
            a.panel == 0
                && !self.used
                && !over_fronts
                && self.mouse.y > 86.
                && self.mouse.y < h - 112.
        }) {
            if let Some((title, lines, accent)) = self.special_card(a, i) {
                self.card(font, &title, &lines, accent);
            } else if atlas().map[i] != 255 {
                let owner = a.game.tiles[i] as usize;
                let me = &a.game.realms[a.id];
                let commit = me.free() * a.force as i64 / 100;
                let bucket = a.game.steps / 10;
                let island = a.game.island(i);
                if (a.reach.0, a.reach.1, a.reach.2) != (owner, island, bucket) {
                    a.reach = (
                        owner,
                        island,
                        bucket,
                        owner == a.id || a.game.by_land(a.id, i),
                    );
                }
                let me = &a.game.realms[a.id];
                let verb = if !a.reach.3 {
                    if me.fleets.len() >= MAX_FLEETS {
                        "All fleets at sea •"
                    } else {
                        "Sail with"
                    }
                } else if me.waves.iter().any(|w| w.enemy == owner) {
                    "Reinforce front with"
                } else if me.waves.len() >= MAX_FRONTS {
                    "All fronts busy •"
                } else {
                    "Attack with"
                };
                let walled = owner > 0 && a.game.realms[owner].fortified(i);
                // The cursor ray lands a tile or two off on carved riverbeds, so look nearby.
                let wet = (-2i32..=2).any(|dz| {
                    (-2i32..=2).any(|dx| {
                        let j = i as i32 + dx + dz * W as i32;
                        j >= 0 && (j as usize) < TILES && fordable(j as usize)
                    })
                });
                let ford = wet.then(|| {
                    (
                        "River crossing   •   1.6× troop cost, slower".to_string(),
                        rgb(0x7fd8ea),
                    )
                });
                let (title, lines): (String, Vec<(String, Color)>) = if watching {
                    (
                        if owner == 0 {
                            "Unclaimed wilds".into()
                        } else {
                            NAMES[owner].into()
                        },
                        if owner == 0 {
                            vec![("Spectating".into(), FAINT)]
                        } else {
                            let realm = &a.game.realms[owner];
                            vec![(
                                format!("{} troops  /  {} gold", realm.army, realm.gold),
                                team(owner),
                            )]
                        },
                    )
                } else if owner == a.id {
                    let mut v = vec![(format!("{} troops garrisoned", me.army), FAINT)];
                    if me.fortified(i) {
                        v.push(("Fortified   •   attackers pay 2.5× here".into(), GOLD))
                    }
                    if wet {
                        v.push((
                            "River   •   attackers must ford it at 1.6× cost".into(),
                            rgb(0x7fd8ea),
                        ))
                    }
                    ("Your territory".into(), v)
                } else if owner == 0 {
                    let mut v = vec![(format!("{} {} troops", verb, commit), GOLD)];
                    v.extend(ford);
                    ("Unclaimed wilds".into(), v)
                } else {
                    let o = &a.game.realms[owner];
                    let density = o.army as f32 / o.area.max(1) as f32;
                    let mut v = vec![
                        (
                            format!(
                                "{} troops   •   {:.1}% of land",
                                o.army,
                                o.area as f32 * 100. / a.game.total as f32
                            ),
                            FAINT,
                        ),
                        (
                            format!(
                                "Defense {:.1} per tile   •   {} barracks",
                                density, o.build[3]
                            ),
                            FAINT,
                        ),
                    ];
                    if walled {
                        v.push((
                            "Fortified   •   2.5× troop cost, half speed".into(),
                            rgb(0xffb35c),
                        ))
                    }
                    v.extend(ford);
                    if me.protected(owner) {
                        v.push(("Pact   •   dissolve in Diplomacy to attack".into(), GOLD))
                    } else {
                        let odds = commit as f32 / o.army.max(1) as f32;
                        let (word, c) = if odds > 1.2 {
                            ("favorable", rgb(0x9be27a))
                        } else if odds > 0.6 {
                            ("contested", GOLD)
                        } else {
                            ("costly", rgb(0xff7a66))
                        };
                        v.push((format!("{} {} troops   •   {}", verb, commit, word), c))
                    }
                    (NAMES[owner].into(), v)
                };
                self.card(
                    font,
                    &title,
                    &lines,
                    if owner == 0 { FAINT } else { team(owner) },
                );
            }
        }
        box_at(14., 14., w - 28., 66.);
        self.area(0., 0., w, 85.);
        let elapsed = a.game.steps / TICKS_PER_SEC;
        let time = format!(
            "{:02}:{:02}  /  {}",
            elapsed / 60,
            elapsed % 60,
            if elapsed < 3600 {
                "60:00"
            } else {
                "Most land wins at 120:00"
            }
        );
        let status = if a.game.eras {
            format!(
                "{time}    •    {}    /    {}",
                ERAS[a.game.era()].0,
                ERAS[a.game.era()].1
            )
        } else {
            time
        };
        let width = self.width_of(&status, 15.) + 26.;
        box_at(14., 87., width, 27.);
        self.text(&status, 27., 106., 15., GOLD);
        if a.multiplayer() && self.button("Chat  /  Enter", 14., 122., 150., false) {
            a.enter(CHAT);
        }
        self.seal(9, 46., 47., 51.);
        draw_text_ex(
            "OFFENSIVE",
            71.,
            44.,
            TextParams {
                font: Some(font),
                font_size: 46,
                font_scale: 0.5,
                color: GOLD,
                ..Default::default()
            },
        );
        engraved(font, "F R O N T", 72., 64., 16., WHITE);
        let r = &a.game.realms[a.id];
        let step = (w - 690.) / 4.;
        for (i, (name, n, c)) in [
            ("TREASURY", r.gold, GOLD),
            ("FOOD", r.food, rgb(0xb6df84)),
            ("POPULATION", r.pop, rgb(0x94d6fc)),
            ("TROOPS", r.army, rgb(0xfaa78a)),
        ]
        .iter()
        .enumerate()
        {
            let x = 253. + i as f32 * step;
            draw_line(x - 14., 28., x - 14., 66., 1., rgb(0x3c5665));
            self.seal(i, x + 16., 47., 39.);
            let x = x + 40.;
            self.text(name, x, 41., 12., *c);
            let value = if *n >= 100000 {
                format!("{:.1}k", *n as f32 / 1000.)
            } else {
                n.to_string()
            };
            self.text(&value, x, 64., 21., WHITE);
        }
        self.text("DAY", w - 429., 39., 14., FAINT);
        self.text(
            &(1 + a.game.steps / 20).to_string(),
            w - 429.,
            65.,
            24.,
            WHITE,
        );
        if self.button(
            if a.paused { "Play" } else { "Pause" },
            w - 353.,
            28.,
            81.,
            false,
        ) {
            a.toggle()
        }
        if self.button(&format!("{}x", a.speed), w - 265., 28., 56., true) {
            a.faster()
        }
        if self.button(
            if a.host.as_ref().is_some_and(|h| h.status() == 2) {
                "LAN"
            } else {
                "Online"
            },
            w - 202.,
            28.,
            77.,
            false,
        ) {
            a.enter(4)
        }
        if self.button("Menu", w - 118., 28., 88., false) {
            a.enter(3)
        }
        let y = h - 104.;
        let x = (w - 602.) / 2.;
        box_at(x, y, 602., 88.);
        self.area(x, y, 602., 88.);
        if watching {
            let replay = a.playback.is_some();
            self.text(
                if replay {
                    "Watching replay"
                } else {
                    "Spectating"
                },
                x + 22.,
                y + 36.,
                25.,
                GOLD,
            );
            self.text(
                if !replay && a.host.is_some() {
                    "Free camera  /  Leaving closes the room"
                } else {
                    "Free camera  /  Drag to pan and scroll to zoom"
                },
                x + 22.,
                y + 66.,
                16.,
                WHITE,
            );
            if !replay && self.button("Leave match", x + 422., y + 25., 160., false) {
                a.enter(RESIGN);
            }
        } else {
            for (i, s) in ["Conquer", "Build", "Economy", "Trade"].iter().enumerate() {
                let px = x + 13. + i as f32 * 94.;
                let tab = if i == 3 { 8 } else { i };
                let name = if tab == 8 && a.market.pending.iter().any(|o| o.to == a.id) {
                    "Trade !"
                } else {
                    s
                };
                if self.command(i, name, px, y, tab == a.panel) {
                    a.panel = if a.panel == tab { 0 } else { tab }
                }
            }
            let tx = x + 403.;
            self.text("ATTACK FORCE", tx, y + 27., 13., FAINT);
            self.text(&format!("{}%", a.force), tx + 130., y + 28., 19., GOLD);
            a.force = self.slider(tx, y + 45., 179., a.force, 5, 95);
            self.text(
                &format!(
                    "{} troops",
                    a.game.realms[a.id].free() * a.force as i64 / 100
                ),
                tx,
                y + 71.,
                18.,
                WHITE,
            );
        }
        // Active fronts: click a row to fly there, x to recall just that front.
        let waves: Vec<(usize, usize, i64)> = a.game.realms[a.id]
            .waves
            .iter()
            .map(|w| (w.target, w.enemy, w.budget))
            .collect();
        if !watching && !waves.is_empty() {
            let top = y - 14. - 30. * waves.len() as f32 - 22.;
            box_at(14., top, 242., 30. * waves.len() as f32 + 30.);
            self.area(14., top, 242., 30. * waves.len() as f32 + 30.);
            self.text(
                &format!("FRONTS  {}/{}", waves.len(), MAX_FRONTS),
                26.,
                top + 19.,
                13.,
                FAINT,
            );
            self.text(
                &format!("{}  all", access::current().hint(KeyCode::R)),
                176.,
                top + 19.,
                13.,
                FAINT,
            );
            for (k, &(target, enemy, budget)) in waves.iter().enumerate() {
                let ry = top + 26. + k as f32 * 30.;
                let row = self.area(20., ry, 196., 26.);
                draw_rectangle(
                    20.,
                    ry,
                    196.,
                    26.,
                    if row { rgb(0x355467) } else { rgb(0x1d3444) },
                );
                draw_rectangle(
                    20.,
                    ry,
                    3.,
                    26.,
                    if enemy == 0 { FAINT } else { team(enemy) },
                );
                let name = if enemy == 0 { "Wilds" } else { NAMES[enemy] };
                self.text(name, 30., ry + 18., 15., WHITE);
                let n = budget.to_string();
                self.text(&n, 206. - self.width_of(&n, 15.), ry + 18., 15., GOLD);
                let close = self.area(222., ry, 28., 26.);
                draw_rectangle(
                    222.,
                    ry,
                    28.,
                    26.,
                    if close { rgb(0x8a3a32) } else { rgb(0x1d3444) },
                );
                self.center("x", 236., ry + 18., 16., WHITE);
                if self.click && !pause_menu {
                    if close {
                        a.order("recall", target, 0)
                    } else if row {
                        a.focus = coord(target);
                        a.distance = a.distance.min(520.)
                    }
                }
            }
        }
        box_at(14., y, 242., 88.);
        let share = a.game.realms[a.id].area as f32 * 100. / a.game.total as f32;
        self.seal(4, 42., y + 30., 39.);
        engraved(font, NAMES[a.id], 68., y + 36., 22., GOLD);
        self.text(
            &format!("{:.1}%  /  55%  CONTROL", share),
            31.,
            y + 60.,
            16.,
            FAINT,
        );
        draw_rectangle(31., y + 69., 208., 5., rgb(0x3b505b));
        draw_rectangle(31., y + 69., 208. * (share / 55.).min(1.), 5., GOLD);
        let mx = w - 238.;
        let my = h - 159.;
        box_at(mx, my, 224., 143.);
        draw_texture_ex(
            &a.mini,
            mx + 5.,
            my + 5.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(214., 133.)),
                ..Default::default()
            },
        );
        let dot = coord(atlas().capitals[a.id - 1]);
        draw_circle_lines(
            mx + 5. + dot.x * 214. / W as f32,
            my + 5. + dot.z * 133. / H as f32,
            6.,
            2.,
            WHITE,
        );
        for (id, r) in a.game.realms.iter().enumerate().skip(1) {
            if r.area > 0 {
                let c = coord(atlas().capitals[id - 1]);
                let x = mx + 5. + c.x * 214. / W as f32;
                let y = my + 5. + c.z * 133. / H as f32;
                draw_circle(x, y, 3., BLACK);
                draw_circle(x, y, 2., team(id));
            }
            for f in &r.fleets {
                let (x, z, _, _) = f.locate(0.);
                let (px, pz) = (mx + 5. + x * 214. / W as f32, my + 5. + z * 133. / H as f32);
                draw_circle(px, pz, 3., Color::new(0.02, 0.06, 0.09, 0.9));
                draw_circle(px, pz, 2., if id == a.id { GOLD } else { team(id) });
            }
        }
        // Outline the part of the world the camera currently shows.
        let inv = mat.inverse();
        let corners: Vec<_> = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .iter()
            .filter_map(|&(x, y)| {
                let near = inv.project_point3(vec3(x, y, -1.));
                let far = inv.project_point3(vec3(x, y, 1.));
                let d = far - near;
                (d.y < -1e-3).then(|| {
                    let p = near + d * (-near.y / d.y).clamp(0., 1.);
                    vec2(
                        mx + 5. + p.x.clamp(0., W as f32) * 214. / W as f32,
                        my + 5. + p.z.clamp(0., H as f32) * 133. / H as f32,
                    )
                })
            })
            .collect();
        if corners.len() == 4 {
            for k in 0..4 {
                let (p, q) = (corners[k], corners[(k + 1) % 4]);
                draw_line(p.x, p.y, q.x, q.y, 1.5, Color::new(1., 1., 1., 0.85))
            }
        }
        // The color and name identify the sender even in a crowded campaign.
        for (id, beacon) in a.market.beacons.iter().enumerate().skip(1) {
            let Some((i, expiry)) = *beacon else { continue };
            if i >= TILES || expiry <= a.game.steps {
                continue;
            }
            let at = coord(i);
            let pulse = (get_time() as f32 * 1.1).fract();
            let dot = vec2(
                mx + 5. + at.x * 214. / W as f32,
                my + 5. + at.z * 133. / H as f32,
            );
            draw_circle_lines(dot.x, dot.y, 4. + pulse * 7., 2., team(id));
            draw_circle(dot.x, dot.y, 2., WHITE);
            if let Some(pt) = project(at + Vec3::Y * a.ground[i].max(0.)) {
                draw_circle_lines(pt.x, pt.y, 10. + pulse * 24., 3., team(id));
                draw_circle_lines(pt.x, pt.y, 9., 2., WHITE);
                self.center(NAMES[id], pt.x, pt.y - 32., 17., WHITE);
            }
        }
        if self.area(mx, my, 224., 143.)
            && (is_mouse_button_down(MouseButton::Left) || self.click)
            && !pause_menu
        {
            a.tutorial.record(crate::Action::Navigate);
            a.focus = vec3(
                (self.mouse.x - mx - 5.) / 214. * W as f32,
                0.,
                (self.mouse.y - my - 5.) / 133. * H as f32,
            );
            // Capitals are smaller than a minimap pixel at campaign scale.
            if let Some(c) = atlas()
                .capitals
                .iter()
                .map(|&i| coord(i))
                .min_by(|p, q| p.distance(a.focus).total_cmp(&q.distance(a.focus)))
            {
                if c.distance(a.focus) < 200. {
                    a.focus = c;
                }
            }
        }
        if a.panel == 8 {
            self.exchange(a, font)
        }
        if let Some((k, n, until)) = a.highlight {
            if get_time() < until && a.panel == 0 {
                let p = building_pos(a.id, k, n);
                let pos = screen(tile(p), a.ground[tile(p)] + 8.);
                let y = pos.y - 28.;
                draw_line(pos.x, y, pos.x, pos.y, 2., GOLD);
                draw_circle(pos.x, pos.y, 3., GOLD);
                box_at(pos.x - 53., y - 24., 106., 24.);
                self.center(
                    ["Farm", "Town", "Market", "Barracks"][k],
                    pos.x,
                    y - 6.,
                    16.,
                    GOLD,
                )
            }
        }
        if a.panel == 0 && !watching {
            let r = &a.game.realms[a.id];
            let msg = if get_time() < a.until {
                a.notice.clone()
            } else if a.paused && a.client.is_some() {
                "Paused by host".into()
            } else if a.paused {
                format!(
                    "Select land to advance    /    {} to play",
                    access::current().hint(KeyCode::Space)
                )
            } else if !r.waves.is_empty() {
                format!(
                    "{} {}   •   {} troops committed   /   {} recalls all",
                    r.waves.len(),
                    if r.waves.len() == 1 {
                        "front"
                    } else {
                        "fronts"
                    },
                    r.army - r.free(),
                    access::current().hint(KeyCode::R)
                )
            } else {
                "Select a frontier    /    Scroll to zoom    /    Drag to pan".into()
            };
            let width = self.width_of(&msg, 17.) + 34.;
            box_at(w / 2. - width / 2., y - 49., width, 37.);
            self.center(&msg, w / 2., y - 25., 17., WHITE);
        }
        if a.panel == 1 || a.panel == 2 {
            let left = w / 2. - 224.;
            let tall = if a.panel == 1 { 101. } else { 0. };
            let top = y - 347. - tall;
            box_at(left, top, 448., 333. + tall);
            self.area(left, top, 448., 333. + tall);
            if a.panel == 1 {
                engraved(font, "DEVELOPMENT", left + 22., top + 35., 21., GOLD);
                let rows = [
                    (
                        "Farm",
                        if a.game.era() >= 1 {
                            "+56 food per day"
                        } else {
                            "+45 food per day"
                        }
                        .to_string(),
                    ),
                    ("Town", "+5,000 housing".into()),
                    (
                        "Market",
                        if a.game.era() >= 2 {
                            "+39 income, +12% per trade delivery"
                        } else {
                            "+26 income, +12% per trade delivery"
                        }
                        .into(),
                    ),
                    ("Barracks", "+1% growth (max 10), +6.5% defense".into()),
                    (
                        &format!("Fort   {}", access::current().hint(KeyCode::F)),
                        "On your land • attackers pay 2.5×, half speed".into(),
                    ),
                    (
                        &format!("Port   {}", access::current().hint(KeyCode::P)),
                        format!(
                            "On your coast • +{} trade routes, builds warships",
                            ROUTES_PER_PORT
                        ),
                    ),
                    (
                        &format!("Warship   {}", access::current().hint(KeyCode::N)),
                        format!("On open water • guns reach {} tiles", GUN_RANGE),
                    ),
                ];
                for (i, (title, desc)) in rows.iter().enumerate() {
                    let me = &a.game.realms[a.id];
                    let (count, cost) = match i {
                        4 => (me.forts.len() as i64, me.fort_price()),
                        5 => (me.ports.len() as i64, me.port_price()),
                        6 => (me.warships.len() as i64, me.warship_price()),
                        _ => {
                            let count = me.build[i];
                            let cost = ([300., 600., 450., 500.][i]
                                * (1. + 0.35 * (count - if i == 3 { 0 } else { 1 }).max(0) as f64)
                                    .powf(1.6))
                            .round() as i64;
                            (count, cost)
                        }
                    };
                    let by = top + 52. + i as f32 * 50.;
                    if i == 4 {
                        draw_line(left + 22., by - 5., left + 426., by - 5., 1., rgb(0x425e6d));
                    }
                    self.text(
                        &format!("{}   x{}", title, count),
                        left + 22.,
                        by + 15.,
                        18.,
                        WHITE,
                    );
                    self.text(desc, left + 22., by + 33., 13., FAINT);
                    let mode = [
                        None,
                        None,
                        None,
                        None,
                        Some(Place::Fort),
                        Some(Place::Port),
                        Some(Place::Warship),
                    ][i];
                    let label = if mode.is_some() {
                        format!("Place  {}", cost)
                    } else {
                        format!("{} gold", cost)
                    };
                    if self.button(
                        &label,
                        left + 306.,
                        by + 2.,
                        120.,
                        mode.is_some() && a.placing == mode,
                    ) {
                        match mode {
                            Some(m) => a.place(m),
                            None => a.order("build", i, 0),
                        }
                    }
                }
            } else {
                engraved(font, "ECONOMY", left + 22., top + 35., 21., GOLD);
                for (i, (key, label, hi)) in
                    [("tax", "Tax rate", 50), ("levy", "Military share", 75)]
                        .iter()
                        .enumerate()
                {
                    let r = &a.game.realms[a.id];
                    let value = if i == 0 { r.tax } else { r.levy } as usize;
                    let sy = top + 69. + i as f32 * 57.;
                    self.text(
                        &format!("{}    {}%", label, value),
                        left + 22.,
                        sy,
                        19.,
                        WHITE,
                    );
                    let next = self.slider(left + 22., sy + 18., 404., value, 0, *hi);
                    if next != value {
                        a.order(key, next, 0)
                    }
                }
                let r = &a.game.realms[a.id];
                self.text(
                    &format!(
                        "{} civilians    /    {} housing",
                        r.pop - r.army,
                        6500 + r.productive_land() * 3 + r.build[1] * 5000
                    ),
                    left + 22.,
                    top + 186.,
                    18.,
                    FAINT,
                );
                let status = if r.food == 0 || r.gold == 0 {
                    "Desertion • restore food and gold".to_owned()
                } else if r.army >= r.target() {
                    "At cap • raise military share or grow population".to_owned()
                } else {
                    format!(
                        "Recruiting +{}/day   •   {:.1}% growth or reserves",
                        r.recruitment().min(r.target() - r.army),
                        7.5 + r.build[3].min(10) as f32
                    )
                };
                self.text(
                    &format!("Troops   {} / {} target", r.army, r.target()),
                    left + 22.,
                    top + 210.,
                    17.,
                    GOLD,
                );
                self.text(&status, left + 22., top + 232., 15., FAINT);
                if self.button(
                    &format!("Buy 500 food   -{}", a.market.bid(1)),
                    left + 22.,
                    top + 245.,
                    197.,
                    false,
                ) {
                    a.order("buy", 1, 0)
                }
                if self.button(
                    &format!("Sell 500 food   +{}", a.market.ask(1)),
                    left + 229.,
                    top + 245.,
                    197.,
                    false,
                ) {
                    a.order("sell", 1, 0)
                }
            }
            if get_time() < a.until {
                self.center(&a.notice, w / 2., top + 318. + tall, 16., GOLD)
            }
        }
        if a.panel < 3 && a.game.winner == 0 && a.game.realms[a.id].area > 0 {
            let x = w / 2. - 384.;
            let y = 123.;
            if let Some((label, text)) =
                a.tutorial
                    .prompt(a.panel, a.placing, a.paused, a.force, get_time())
            {
                box_at(x, y, 768., 54.);
                self.area(x, y, 768., 54.);
                self.text(&label, x + 16., y + 33., 17., GOLD);
                self.text(text, x + 116., y + 33., 16., WHITE);
                if self.button("Skip", x + 680., y + 8., 80., false) {
                    a.tutorial.finish();
                }
            } else if a.panel == 0 && a.placing.is_none() {
                if let Some(text) = a.tutorial.hint(&a.game.realms[a.id], a.hover, get_time()) {
                    box_at(x + 74., y, 620., 40.);
                    self.area(x + 74., y, 620., 40.);
                    self.center(text, w / 2., y + 26., 17., GOLD);
                }
            }
        }
        if pause_menu {
            *self = Self::scaled(self.body, self.title, self.regalia, true);
            self.menu(a, font)
        }
    }
    fn chat(&mut self, a: &mut App, x: f32, y: f32) {
        if !a.spectating() {
            for (i, text) in ["Need gold", "Ally?", "Thanks", "Retreat"]
                .iter()
                .enumerate()
            {
                if self.button(text, x + 112. * i as f32, y + 82., 106., false) {
                    a.send_chat(text);
                }
            }
            if self.button("<", x, y + 132., 48., false) {
                a.chat_target = (a.chat_target + N - 2) % N + 1;
            }
            if self.button(">", x + 394., y + 132., 48., false) {
                a.chat_target = a.chat_target % N + 1;
            }
            let attack = format!("Attack {}", NAMES[a.chat_target]);
            if self.button(&attack, x + 56., y + 132., 330., false) {
                a.send_chat(&attack);
            }
            self.text(
                "Type a message  /  48 characters  /  One every 2 seconds",
                x,
                y + 207.,
                15.,
                FAINT,
            );
            box_at(x, y + 222., 442., 40.);
            let mut visible = a.draft.as_str();
            while self.width_of(visible, 16.) > 410. {
                visible = &visible[1..];
            }
            self.text(&format!("{visible}_"), x + 10., y + 248., 16., WHITE);
            if self.button("Send  /  Enter", x, y + 274., 442., true) {
                let text = std::mem::take(&mut a.draft);
                a.send_chat(&text);
            }
        } else {
            self.text("Spectating  /  Read only", x, y + 110., 17., FAINT);
        }
        self.text("Mute a realm on this device", x, y + 348., 16., FAINT);
        if self.button("<", x, y + 360., 48., false) {
            a.chat_target = (a.chat_target + N - 2) % N + 1;
        }
        if self.button(">", x + 394., y + 360., 48., false) {
            a.chat_target = a.chat_target % N + 1;
        }
        let muted = a.muted[a.chat_target];
        let label = format!(
            "{} {}",
            if muted { "Unmute" } else { "Mute" },
            NAMES[a.chat_target]
        );
        if self.button(&label, x + 56., y + 360., 330., muted) {
            a.muted[a.chat_target] = !muted;
        }
        if self.button("Back to map", x, y + 420., 442., false) {
            a.enter(0);
        }
    }
    fn accessibility(&mut self, a: &mut App, x: f32, y: f32) {
        let mut prefs = access::current();
        let left = x + 32.;
        self.text("REALM PALETTE", left, y + 94., 15., FAINT);
        if self.button(access::PALETTES[prefs.palette], left, y + 107., 442., false) {
            prefs.palette = (prefs.palette + 1) % access::PALETTES.len();
        }
        for id in 1..=N {
            draw_rectangle(left + 32. * (id - 1) as f32, y + 163., 26., 24., team(id));
        }
        if self.button(
            if prefs.borders {
                "Strong borders: on"
            } else {
                "Strong borders: off"
            },
            left,
            y + 206.,
            442.,
            prefs.borders,
        ) {
            prefs.borders = !prefs.borders;
        }
        self.text("INTERFACE SCALE", left, y + 283., 15., FAINT);
        let label = if prefs.scale == 0 {
            "Auto".into()
        } else {
            format!("{}%", prefs.scale)
        };
        if self.button(&label, left, y + 296., 442., false) {
            let i = access::SCALES
                .iter()
                .position(|&n| n == prefs.scale)
                .unwrap();
            prefs.scale = access::SCALES[(i + 1) % access::SCALES.len()];
        }
        self.text(
            "Click to cycle. Scale is capped to fit the window.",
            left,
            y + 368.,
            17.,
            FAINT,
        );
        let previous = access::current();
        if prefs != previous {
            prefs.save();
            // A local color change must not cause a full multiplayer resync.
            if prefs.palette != previous.palette || prefs.borders != previous.borders {
                a.mini.update_from_bytes(240, 150, &crate::mini(&a.game));
            }
        }
        if self.button("Back", left, y + 421., 442., true) {
            a.enter(3)
        }
    }
    fn controls(&mut self, a: &mut App, x: f32, y: f32) {
        let mut prefs = access::current();
        if let (Some(i), Some(k)) = (a.capture, get_last_key_pressed()) {
            match prefs.bind(i, k) {
                Ok(()) => {
                    prefs.save();
                    a.capture = None;
                    a.binding_note.clear();
                }
                Err(note) => a.binding_note = note,
            }
        }
        let note = if !a.binding_note.is_empty() {
            &a.binding_note
        } else if a.capture.is_some() {
            "Press a new key or Escape to cancel"
        } else {
            "Select an action to change its key"
        };
        self.text(note, x + 32., y + 86., 16., FAINT);
        for (i, (_, label)) in access::ACTIONS.iter().enumerate() {
            let selected = Some(i) == a.capture;
            let key = if selected {
                "...".into()
            } else {
                access::name(prefs.keys[i])
            };
            if self.button(
                &format!("{label} : {key}"),
                x + 32. + 150. * (i / 8) as f32,
                y + 97. + 42. * (i % 8) as f32,
                142.,
                selected,
            ) {
                a.capture = Some(i);
                a.binding_note.clear();
            }
        }
        if self.button("Reset defaults", x + 332., y + 349., 142., false) {
            prefs.keys = access::Options::default().keys;
            prefs.save();
            a.capture = None;
            a.binding_note.clear();
        }
        if self.button("Back", x + 332., y + 391., 142., false) {
            a.capture = None;
            a.binding_note.clear();
            a.enter(3)
        }
    }
    fn menu(&mut self, a: &mut App, font: &Font) {
        let x = self.w / 2. - 253.;
        let y = self.h / 2. - 244.;
        self.used = true;
        draw_rectangle(0., 0., self.w, self.h, Color::new(0.01, 0.035, 0.065, 0.57));
        box_at(x, y, 506., 488.);
        draw_rectangle(x, y, 506., 3., GOLD);
        let title = match a.panel {
            4 if cfg!(target_arch = "wasm32") => "Online multiplayer",
            4 => "Multiplayer",
            5 => "Controls",
            KEYS => "Rebind keys",
            ACCESS => "Accessibility",
            CHAT => "Room chat",
            RESIGN if a.spectating() => "Leave match?",
            RESIGN => "Resign?",
            6 if a.game.winner == a.id && !a.spectating() => "Victory",
            6 => "Match complete",
            _ => "Offensive Front",
        };
        draw_text_ex(
            title,
            x + 32.,
            y + 58.,
            TextParams {
                font: Some(font),
                font_size: 62,
                font_scale: 0.5,
                color: GOLD,
                ..Default::default()
            },
        );
        if a.panel == CHAT {
            self.chat(a, x + 32., y);
        } else if a.panel == RESIGN {
            let leave = a.spectating();
            let note = if !leave {
                "AI takes over permanently. You can keep watching."
            } else if a.host.is_some() {
                "This closes the room for everyone."
            } else {
                "Return to the title screen."
            };
            self.text(note, x + 32., y + 130., 17., WHITE);
            if self.button(
                if leave {
                    "Leave match"
                } else {
                    "Resign and spectate"
                },
                x + 32.,
                y + 208.,
                442.,
                false,
            ) {
                if leave {
                    let full = a.full;
                    *a = App::new();
                    a.full = full;
                } else {
                    a.order("resign", 0, 0);
                    if a.client.is_none() {
                        a.paused = false;
                    }
                    a.enter(0);
                }
            }
            if self.button("Cancel", x + 32., y + 268., 442., true) {
                a.enter(0);
            }
        } else if a.panel == KEYS {
            self.controls(a, x, y);
        } else if a.panel == ACCESS {
            self.accessibility(a, x, y);
        } else if a.panel == 6 {
            self.summary(a, x, y);
        } else if a.panel == 3 {
            self.text(
                &format!("{}   /   CAMPAIGN", atlas().choice.label()),
                x + 32.,
                y + 93.,
                17.,
                FAINT,
            );
            for (i, s) in [
                "Return to map",
                "New solo match",
                if cfg!(target_arch = "wasm32") {
                    "Online multiplayer"
                } else {
                    "Online & LAN multiplayer"
                },
                "Controls",
                "",
                "Quit to desktop",
                if a.spectating() {
                    "Leave match"
                } else {
                    "Resign"
                },
            ]
            .iter()
            .enumerate()
            {
                let by = y + 106. + i as f32 * 46.;
                if i == 3 {
                    if a.host.is_none()
                        && a.client.is_none()
                        && self.button("Controls", x + 32., by, 142., false)
                    {
                        a.enter(5)
                    }
                    if self.button("Rebind keys", x + 182., by, 142., false) {
                        a.enter(KEYS)
                    }
                    if self.button("Accessibility", x + 332., by, 142., false) {
                        a.enter(ACCESS)
                    }
                    continue;
                }
                if i == 4 {
                    use std::sync::atomic::Ordering::Relaxed;
                    let music = crate::audio::MUSIC.load(Relaxed);
                    let fx = crate::audio::EFFECTS.load(Relaxed);
                    if self.button("Fullscreen", x + 32., by, 142., a.full) {
                        a.full = !a.full;
                        set_fullscreen(a.full)
                    }
                    if self.button(
                        if music { "Music  on" } else { "Music  off" },
                        x + 182.,
                        by,
                        142.,
                        music,
                    ) {
                        crate::audio::MUSIC.store(!music, Relaxed);
                        crate::audio::save()
                    }
                    if self.button(
                        if fx { "Sounds  on" } else { "Sounds  off" },
                        x + 332.,
                        by,
                        142.,
                        fx,
                    ) {
                        crate::audio::EFFECTS.store(!fx, Relaxed);
                        crate::audio::save()
                    }
                    continue;
                }
                if (cfg!(target_arch = "wasm32") && i == 5)
                    || (i == 6 && ((a.game.winner != 0 && !a.spectating()) || a.playback.is_some()))
                {
                    continue;
                }
                if self.button(s, x + 32., by, 442., i == 0) {
                    match i {
                        0 => a.panel = 0,
                        1 => {
                            let full = a.full;
                            *a = App::new();
                            a.full = full
                        }
                        2 => a.enter(4),
                        6 => a.enter(RESIGN),
                        _ => a.quit = true,
                    }
                }
            }
            if a.client.is_none() {
                if self.button("Save campaign", x + 32., y + 428., 217., false) {
                    a.save_campaign(false);
                }
                if a.host.is_none() && self.button("Load campaign", x + 257., y + 428., 217., false)
                {
                    a.load_requested = true;
                }
            }
            if get_time() < a.until {
                self.center(&a.notice, x + 253., y + 482., 16., GOLD);
            }
        } else if a.panel == 4 {
            if a.host.is_some() || a.client.is_some() {
                let title = if let Some(h) = &a.host {
                    match h.status() {
                        1 => format!("Room code: {}", h.address),
                        2 => format!("Hosting at {}  /  TCP 5175", h.address),
                        _ => "Opening room…".to_string(),
                    }
                } else {
                    format!("Guest on {}", a.addr)
                };
                self.text(&title, x + 32., y + 100., 20., WHITE);
                if a.host.as_ref().is_some_and(|h| h.status() == 1)
                    && self.button("Copy invite", x + 333., y + 72., 141., false)
                {
                    #[cfg(target_arch = "wasm32")]
                    unsafe {
                        crate::web::room_copy()
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    macroquad::miniquad::window::clipboard_set(&format!(
                        "https://game.bergsmaservers.win/#join={}",
                        a.host.as_ref().unwrap().address
                    ));
                }
                let map_label = atlas().choice.label();
                self.text(
                    if get_time() < a.until && a.notice == crate::net::MISMATCH {
                        &a.notice
                    } else {
                        &map_label
                    },
                    x + 32.,
                    y + 128.,
                    16.,
                    FAINT,
                );
                for (i, &human) in a.human.iter().enumerate().skip(1) {
                    let px = x + 42. + ((i - 1) / 7) as f32 * 215.;
                    let py = y + 163. + ((i - 1) % 7) as f32 * 29.;
                    draw_circle(px, py - 6., 5., team(i));
                    self.text(
                        &format!(
                            "{}  {}",
                            NAMES[i],
                            if human && !a.game.realms[i].resigned {
                                "PLAYER"
                            } else {
                                "AI"
                            }
                        ),
                        px + 14.,
                        py,
                        16.,
                        if human { WHITE } else { FAINT },
                    )
                }
                if self.button("Leave and return to solo", x + 32., y + 375., 442., false) {
                    *a = App::new()
                }
            } else {
                self.text(
                    if a.recovery.is_some() {
                        "Rejoin below, or recover only if the host is gone."
                    } else if cfg!(target_arch = "wasm32") {
                        "Private room • up to 14 players • host stays online"
                    } else {
                        "Cross-play • 14 seats • browser and desktop"
                    },
                    x + 32.,
                    y + 102.,
                    16.,
                    FAINT,
                );
                if self.button(
                    if a.recovery.is_some() {
                        "Recover as host"
                    } else {
                        "Host online room"
                    },
                    x + 32.,
                    y + 126.,
                    if cfg!(target_arch = "wasm32") {
                        442.
                    } else {
                        235.
                    },
                    true,
                ) {
                    if a.recovery.is_some() {
                        a.recover()
                    } else {
                        a.host(true)
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                if self.button("Host LAN", x + 278., y + 126., 196., false) {
                    a.host(false)
                }
                self.text(
                    if cfg!(target_arch = "wasm32") {
                        "JOIN BY 12-DIGIT ROOM CODE"
                    } else {
                        "ROOM CODE / LAN IP    •    CTRL+V TO PASTE INVITE"
                    },
                    x + 32.,
                    y + 221.,
                    15.,
                    GOLD,
                );
                draw_rectangle(x + 32., y + 234., 442., 46., rgb(0x203747));
                self.text(&format!("{}_", a.addr), x + 47., y + 265., 22., WHITE);
                if self.button("Join match", x + 32., y + 299., 442., false)
                    || is_key_pressed(KeyCode::Enter)
                {
                    a.join()
                }
                {
                    self.text(
                        "PeerJS / WebRTC • only play with trusted friends.",
                        x + 32.,
                        y + 407.,
                        15.,
                        FAINT,
                    );
                }
                if get_time() < a.until {
                    self.text(&a.notice, x + 32., y + 375., 17., GOLD)
                }
            }
            if self.button("Back to map", x + 32., y + 429., 442., false) {
                a.panel = if a.welcome { 7 } else { 0 }
            }
        } else {
            let hint = |k| access::current().hint(k);
            for (i, s) in [
                "Win: 55% or all capitals at 1h; most land at 2h".into(),
                format!(
                    "{} Conquer  /  {} Build  /  {} Economy  /  {} Trade",
                    hint(KeyCode::Key1),
                    hint(KeyCode::Key2),
                    hint(KeyCode::Key3),
                    hint(KeyCode::Key4)
                ),
                format!(
                    "{}   Pause or play     /     {}   Cycle speed",
                    hint(KeyCode::Space),
                    hint(KeyCode::Tab)
                ),
                "Click land to attack; distant shores send fleets".into(),
                "[ ] or Shift + wheel   Change attack force".into(),
                format!(
                    "Click front to visit  /  x recall one  /  {} recall all",
                    hint(KeyCode::R)
                ),
                format!(
                    "{} Fort  /  {} Port  /  {} Warship  /  {} Trade route",
                    hint(KeyCode::F),
                    hint(KeyCode::P),
                    hint(KeyCode::N),
                    hint(KeyCode::Y)
                ),
                "Click water to move the nearest warship".into(),
                format!(
                    "{} Draw road   /   Backspace undo   /   Esc cancel",
                    hint(KeyCode::B)
                ),
                format!(
                    "Ctrl + click   Rally beacon     /     {}   Survey grid",
                    hint(KeyCode::X)
                ),
                format!(
                    "{}{}{}{} or drag   Pan     /     Wheel   Zoom",
                    hint(KeyCode::W),
                    hint(KeyCode::A),
                    hint(KeyCode::S),
                    hint(KeyCode::D)
                ),
                format!(
                    "{} {}   Orbit   /   {} {}   Tilt   /   {}   Home",
                    hint(KeyCode::Q),
                    hint(KeyCode::E),
                    hint(KeyCode::T),
                    hint(KeyCode::G),
                    hint(KeyCode::H)
                ),
                "Click minimap to travel or snap to a capital".into(),
                "Esc Menu   /   F11 Fullscreen   /   M Music".into(),
                "F2 Quality   /   F3 FPS   /   F4 Ray tracing (PC)".into(),
                "F6 Photo mode   /   F7 Cycle lighting".into(),
                "Enter Chat (multiplayer)   /   Ctrl + V Paste address (PC)".into(),
                "Rebind keys and colours from the Escape menu".into(),
            ]
            .iter()
            .enumerate()
            {
                self.text(
                    s,
                    x + 32.,
                    y + 89. + i as f32 * 18.,
                    16. * (442. / self.width_of(s, 16.)).min(1.),
                    WHITE,
                )
            }
            if self.button("Back", x + 32., y + 429., 442., true) {
                a.panel = if a.welcome { 7 } else { 3 }
            }
        }
    }
}
impl Ui<'_> {
    fn welcome(&mut self, a: &mut App, font: &Font) {
        self.used = true;
        let x = self.w * 0.07;
        let y = self.h / 2. - 261.;
        for i in 0..90 {
            let k = i as f32 / 90.;
            draw_rectangle(
                k * self.w,
                0.,
                self.w / 90.,
                self.h,
                Color::new(0.02, 0.06, 0.095, 0.65 * (1. - k).powi(2)),
            )
        }
        box_at(x, y - 72., 469., 594.);
        draw_rectangle(x, y - 72., 469., 3., GOLD);
        let left = x + 34.;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((files, page)) = &mut a.library {
            engraved(font, "Watch replay", left, y + 56., 28., GOLD);
            if files.is_empty() {
                self.text("No saved replays yet", left, y + 122., 18., FAINT);
            }
            for (i, file) in files.iter().skip(*page).take(7).enumerate() {
                let name = file.file_name().unwrap().to_string_lossy();
                if self.button(
                    &name.chars().take(36).collect::<String>(),
                    left,
                    y + 82. + 46. * i as f32,
                    401.,
                    false,
                ) {
                    let data = crate::replay::read(file);
                    a.library = None;
                    a.watch(&data);
                    return;
                }
            }
            if *page > 0 && self.button("Previous", left, y + 430., 124., false) {
                *page -= 7;
            }
            if *page + 7 < files.len() && self.button("Next", left + 136., y + 430., 124., false) {
                *page += 7;
            }
            if self.button("Back", left + 272., y + 430., 129., false)
                || is_key_pressed(KeyCode::Escape)
            {
                a.library = None;
            }
            return;
        }
        self.seal(9, left + 10., y - 21., 44.);
        engraved(font, "Offensive Front", left + 42., y - 10., 32., GOLD);
        if self.button(
            &format!("Map: {}   →", a.choice().name()),
            left,
            y + 6.,
            401.,
            false,
        ) {
            a.preset = (a.preset + 1) % 4;
            a.editing_seed = false;
        }
        if a.preset == 0 {
            self.center(
                "Click the map name to cycle presets",
                left + 200.,
                y + 89.,
                16.,
                FAINT,
            );
        } else {
            let seed = if a.editing_seed {
                format!("Seed: {}_", a.seed)
            } else {
                format!("Seed: {}", a.seed.parse::<u32>().unwrap_or(0))
            };
            if self.button(&seed, left, y + 57., 265., a.editing_seed) {
                a.editing_seed = true;
                a.seed.clear();
            } else if self.click {
                a.editing_seed = false;
            }
            if self.button("Random", left + 273., y + 57., 128., false) {
                a.seed = ::rand::random::<u32>().to_string();
            }
        }
        if a.editing_seed && is_key_pressed(KeyCode::Backspace) {
            a.seed.pop();
        }
        while let Some(ch) = get_char_pressed() {
            if a.editing_seed && ch.is_ascii_digit() && a.seed.len() < 10 {
                a.seed.push(ch);
                if a.seed.parse::<u32>().is_err() {
                    a.seed.pop();
                }
            }
        }
        self.text(
            "14 nations   /   129,600,000 tiles   /   60 min minimum",
            left,
            y + 143.,
            17.,
            WHITE,
        );
        draw_line(left, y + 168., left + 401., y + 168., 1., rgb(0x425e6d));
        engraved(font, "Bot difficulty", left, y + 205., 21., WHITE);
        for (i, name) in ["Relaxed", "Standard", "Veteran"].iter().enumerate() {
            if self.button(
                name,
                left + 136. * i as f32,
                y + 221.,
                128.,
                a.game.difficulty == i,
            ) {
                a.game.difficulty = i;
                crate::settings::set("difficulty", i);
            }
        }
        self.text(
            [
                "Slow expansion and fewer attacks.",
                "Balanced expansion, trade and combat.",
                "Frequent raids on the weakest neighbor.",
            ][a.game.difficulty],
            left,
            y + 288.,
            16.,
            FAINT,
        );
        if self.button(
            if a.game.eras {
                "Experimental eras: ON"
            } else {
                "Experimental eras: OFF"
            },
            left,
            y + 298.,
            401.,
            a.game.eras,
        ) {
            a.game.eras = !a.game.eras;
            crate::settings::set_flag("eras", a.game.eras);
        }
        let first = !a.tutorial.finished();
        if self.button("Resume", left + 136., y + 342., 129., false) {
            a.load_requested = true;
            return;
        }
        let alternate = self.button(
            if !first { "Tutorial" } else { "Skip tutorial" },
            left + 272.,
            y + 342.,
            129.,
            false,
        );
        if self.button(
            if first {
                "Guided start"
            } else {
                "New campaign"
            },
            left,
            y + 342.,
            129.,
            true,
        ) || alternate
            || is_key_pressed(KeyCode::Enter)
        {
            a.tutorial
                .start(if alternate { !first } else { first }, a.force);
            a.welcome = false;
            a.start_campaign();
            a.panel = 0;
        }
        if self.button(
            if cfg!(target_arch = "wasm32") {
                "Online multiplayer"
            } else {
                "Online & LAN multiplayer"
            },
            left,
            y + 386.,
            401.,
            false,
        ) {
            a.enter(4)
        }
        if self.button("Controls", left, y + 428., 134., false) {
            a.enter(5)
        }
        if self.button("Watch replay", left + 140., y + 428., 155., false) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                a.library = Some((crate::replay::files(), 0));
            }
            #[cfg(target_arch = "wasm32")]
            unsafe {
                crate::replay::replay_open();
            }
        }
        if !cfg!(target_arch = "wasm32") && self.button("Quit", left + 301., y + 428., 100., false)
        {
            a.quit = true;
        }
        if get_time() < a.until {
            self.text(&a.notice, left, y + 498., 16., GOLD);
            return;
        }
        if get_time() < a.until {
            self.text(&a.notice, left, y + 498., 15., GOLD);
            return;
        }
        self.text(
            concat!(
                "Solo • Online cross-play     /     Version ",
                env!("CARGO_PKG_VERSION")
            ),
            left,
            y + 498.,
            15.,
            FAINT,
        );
    }
    fn exchange(&mut self, a: &mut App, font: &Font) {
        let left = self.w / 2. - 251.;
        let top = self.h - 626.;
        let x = left + 22.;
        box_at(left, top, 502., 507.);
        self.area(left, top, 502., 507.);
        engraved(font, "Trade & alliances", x, top + 34., 24., GOLD);
        for (k, name) in ["Routes", "Market", "Diplomacy"].iter().enumerate() {
            if self.button(name, x + k as f32 * 155., top + 50., 148., a.tab == k) {
                a.tab = k
            }
        }
        match a.tab {
            0 => self.routes(a, x, top + 114.),
            1 => self.market(a, x, top + 114.),
            _ => self.diplomacy(a, x, top + 50.),
        }
        if get_time() < a.until {
            self.center(&a.notice, x + 229., top + 492., 16., GOLD)
        }
    }
    fn routes(&mut self, a: &mut App, x: f32, y: f32) {
        let me = &a.game.realms[a.id];
        let markets = me.build[2];
        let per_day: i64 = me
            .routes
            .iter()
            .map(|r| r.cargo(markets) * 20 / SAILING_INTERVAL as i64)
            .sum();
        self.text(
            &format!(
                "Routes {}/{}   •   Ports {}/{}   •   about {} gold a day",
                me.routes.len(),
                me.route_capacity(),
                me.ports.len(),
                MAX_PORTS,
                per_day
            ),
            x,
            y,
            17.,
            WHITE,
        );
        let incoming: Vec<usize> = (1..=N)
            .filter(|&p| a.game.realms[p].routes.iter().any(|r| r.partner == a.id))
            .collect();
        self.text(
            &format!(
                "Trade income {}   •   {} realms route merchants to you",
                me.ledger,
                incoming.len()
            ),
            x,
            y + 24.,
            15.,
            FAINT,
        );
        if me.routes.is_empty() {
            for (k, line) in [
                "No routes yet.",
                &format!(
                    "{}: draw a road. {}: auto-connect capitals",
                    access::current().hint(KeyCode::B),
                    access::current().hint(KeyCode::Y)
                ),
                "or ports. Drag a road from your own territory to",
                "a partner, or click to place individual bends.",
                "Longer routes pay more per delivery, and partners",
                "earn half of every cargo. War closes a route, and",
                "enemy warships plunder merchants at sea.",
            ]
            .iter()
            .enumerate()
            {
                self.text(
                    line,
                    x,
                    y + 64. + k as f32 * 24.,
                    16.,
                    if k == 0 { WHITE } else { FAINT },
                );
            }
        }
        let mut close = None;
        for (k, r) in me.routes.iter().take(7).enumerate() {
            let ry = y + 44. + k as f32 * 35.;
            draw_rectangle(x, ry, 458., 31., Color::new(0.07, 0.15, 0.2, 0.9));
            draw_rectangle(x, ry, 4., 31., team(r.partner));
            self.text(NAMES[r.partner], x + 14., ry + 21., 16., WHITE);
            self.text(
                &format!(
                    "{} {} tiles   •   {} under way   •   {} earned",
                    if r.sea {
                        "Sea"
                    } else if r.road {
                        "Road"
                    } else {
                        "Wagon"
                    },
                    r.length as i64,
                    r.ships.len(),
                    r.earned
                ),
                x + 104.,
                ry + 20.,
                14.,
                FAINT,
            );
            if self.area(x + 424., ry, 34., 31.) && self.click {
                close = Some(r.partner)
            }
            self.center("×", x + 441., ry + 21., 18., rgb(0xff8a7a));
        }
        if me.routes.len() > 7 {
            self.text(
                &format!("and {} more", me.routes.len() - 7),
                x,
                y + 44. + 7. * 35. + 14.,
                14.,
                FAINT,
            );
        }
        if let Some(p) = close {
            a.order("close", p, 0)
        }
        if self.button(
            &format!("Auto route   {}", access::current().hint(KeyCode::Y)),
            x,
            y + 330.,
            146.,
            a.placing == Some(Place::Route),
        ) {
            a.place(Place::Route)
        }
        if self.button(
            &format!("Draw road   {}", access::current().hint(KeyCode::B)),
            x + 156.,
            y + 330.,
            146.,
            false,
        ) {
            a.place(Place::Road)
        }
        if self.button(
            &format!("Build port   {}", access::current().hint(KeyCode::P)),
            x + 312.,
            y + 330.,
            146.,
            false,
        ) {
            a.place(Place::Port)
        }
    }
    fn market(&mut self, a: &mut App, x: f32, y: f32) {
        let price = a.market.market();
        let week = a
            .market
            .history
            .iter()
            .rev()
            .nth(7)
            .copied()
            .unwrap_or(price);
        self.text(
            &format!("World food price   {} gold per 500", price),
            x,
            y,
            18.,
            WHITE,
        );
        let change = price - week;
        self.text(
            &format!("{}{} this week", if change >= 0 { "+" } else { "" }, change),
            x + 340.,
            y,
            15.,
            if change > 0 {
                rgb(0xff9a7a)
            } else {
                rgb(0x9be27a)
            },
        );
        let (cx, cy, cw, ch) = (x, y + 16., 458., 112.);
        draw_rectangle(cx, cy, cw, ch, rgb(0x0f2130));
        let hist = &a.market.history;
        if hist.len() >= 2 {
            let hi = *hist.iter().max().unwrap() as f32 * 1.08;
            let lo = *hist.iter().min().unwrap() as f32 * 0.92;
            let py = |v: i64| cy + ch - 8. - (v as f32 - lo) / (hi - lo).max(1.) * (ch - 16.);
            let px = |k: usize| cx + 8. + k as f32 / (hist.len() - 1) as f32 * (cw - 16.);
            for k in 1..hist.len() {
                draw_line(px(k - 1), py(hist[k - 1]), px(k), py(hist[k]), 2.5, GOLD);
            }
            draw_circle(px(hist.len() - 1), py(price), 4., GOLD);
            self.text(&format!("{}", hi as i64), cx + 6., cy + 14., 12., FAINT);
            self.text(&format!("{}", lo as i64), cx + 6., cy + ch - 4., 12., FAINT);
        } else {
            draw_line(
                cx + 8.,
                cy + ch / 2.,
                cx + cw - 8.,
                cy + ch / 2.,
                1.5,
                FAINT,
            );
            self.center(
                "Price history builds day by day",
                cx + cw / 2.,
                cy + ch / 2. - 10.,
                13.,
                FAINT,
            );
        }
        self.text(
            "Prices follow the world's food per person. Each lot moves it 2%.",
            x,
            y + 150.,
            14.,
            FAINT,
        );
        let me = &a.game.realms[a.id];
        self.text(
            &format!("Your stores   {} food   •   {} gold", me.food, me.gold),
            x,
            y + 178.,
            16.,
            WHITE,
        );
        for (k, (lots, label)) in [(1, "500"), (5, "2,500")].iter().enumerate() {
            let bx = x + k as f32 * 234.;
            if self.button(
                &format!("Buy {}   -{}", label, a.market.bid(*lots)),
                bx,
                y + 196.,
                224.,
                false,
            ) {
                a.order("buy", *lots as usize, 0)
            }
            if self.button(
                &format!("Sell {}   +{}", label, a.market.ask(*lots)),
                bx,
                y + 244.,
                224.,
                false,
            ) {
                a.order("sell", *lots as usize, 0)
            }
        }
        self.text(
            "Bilateral deals with a single realm live under Diplomacy.",
            x,
            y + 312.,
            14.,
            FAINT,
        );
    }
    fn diplomacy(&mut self, a: &mut App, x: f32, top: f32) {
        let available: Vec<_> = (1..=N)
            .filter(|&i| i != a.id && a.game.realms[i].area > 0)
            .collect();
        if available.is_empty() {
            self.text("No trading partners remain.", x, top + 90., 18., WHITE);
            return;
        }
        let mut at = available
            .iter()
            .position(|&id| id == a.partner)
            .unwrap_or(0);
        if self.button("<", x, top + 57., 45., false) {
            at = (at + available.len() - 1) % available.len()
        }
        if self.button(">", x + 413., top + 57., 45., false) {
            at = (at + 1) % available.len()
        }
        let id = available[at];
        a.partner = id;
        let other = &a.game.realms[id];
        self.center(
            &format!(
                "{}   /   {}",
                NAMES[id],
                if a.human[id] && !a.game.realms[id].resigned {
                    "Player"
                } else {
                    "Bot"
                }
            ),
            x + 229.,
            top + 83.,
            21.,
            team(id),
        );
        self.center(
            &format!(
                "{} food   /   {} gold   /   {} troops   •   Opinion {:+}",
                other.food,
                other.gold,
                other.army,
                other.relations[a.id].opinion(a.game.steps)
            ),
            x + 229.,
            top + 108.,
            17.,
            WHITE,
        );
        let buy = crate::trade::quote(other, true);
        let sell = crate::trade::quote(other, false);
        let allied = other.allied(a.id);
        let relation = other.relations[a.id];
        let days = |until: u64| until.saturating_sub(a.game.steps).div_ceil(DAY);
        let status = if allied {
            "Allied • mutual attacks blocked".to_string()
        } else if relation.nap_until != 0 {
            format!("Non-aggression • {} days left", days(relation.nap_until))
        } else if relation.grace_until > a.game.steps {
            format!(
                "Attacking now is betrayal • {} days left",
                days(relation.grace_until)
            )
        } else {
            "No pact".to_string()
        };
        let note = if relation.betrayed_until > a.game.steps {
            format!("Distrust: {}d", days(relation.betrayed_until))
        } else if relation.demand_after > a.game.steps {
            format!("Tribute: {}d", days(relation.demand_after))
        } else {
            String::new()
        };
        self.center(
            &format!("{status}  {note}"),
            x + 229.,
            top + 132.,
            16.,
            GOLD,
        );
        let outgoing = a.market.pending.iter().find(|o| o.from == a.id).copied();
        if let Some(o) = outgoing {
            self.text(
                &format!("Waiting for {}", NAMES[o.to]),
                x,
                top + 173.,
                18.,
                GOLD,
            );
            if self.button("Withdraw", x + 300., top + 145., 158., false) {
                a.order("cancel", o.serial, 0)
            }
        } else {
            if self.button(
                &format!("Buy 500 for {buy} gold"),
                x,
                top + 145.,
                224.,
                true,
            ) {
                a.order("import", id, buy as usize)
            }
            if self.button(
                &format!("Sell 500 for {sell} gold"),
                x + 234.,
                top + 145.,
                224.,
                false,
            ) {
                a.order("export", id, sell as usize)
            }
        }
        let nap = relation.nap_until != 0;
        if self.button(
            if allied {
                "Break alliance"
            } else {
                "Propose alliance"
            },
            x,
            top + 190.,
            224.,
            false,
        ) {
            a.order(if allied { "dissolve" } else { "ally" }, id, 0);
        }
        if !allied {
            if self.button(
                if nap {
                    "Renew"
                } else {
                    "Non-aggression • 180d"
                },
                x + 234.,
                top + 190.,
                if nap { 107. } else { 224. },
                false,
            ) {
                a.order("nap", id, 0);
            }
            if nap && self.button("Break", x + 351., top + 190., 107., false) {
                a.order("dissolve", id, 0);
            }
        }
        if self.button("Gift 200 gold", x, top + 235., 224., false) {
            a.order("gift", id, 0);
        }
        if self.button("Demand 200 gold", x + 234., top + 235., 224., false) {
            a.order("tribute", id, 0);
        }
        draw_line(x, top + 285., x + 458., top + 285., 1., rgb(0x425e6d));
        let top = top + 40.;
        let mut incoming = a.market.pending.iter().filter(|o| o.to == a.id);
        if let Some(o) = incoming.next().copied() {
            self.text(
                &match o.kind {
                    crate::trade::Kind::Alliance => {
                        format!("{} proposes an alliance", NAMES[o.from])
                    }
                    crate::trade::Kind::Nap => {
                        format!("{} proposes 180 days of non-aggression", NAMES[o.from])
                    }
                    crate::trade::Kind::Gift => format!("{} offers you 200 gold", NAMES[o.from]),
                    crate::trade::Kind::Tribute => {
                        format!("{} demands 200 gold from you", NAMES[o.from])
                    }
                    crate::trade::Kind::Food => format!(
                        "{} wants to {} 500 food for {} gold",
                        NAMES[o.from],
                        if o.importing { "buy" } else { "sell" },
                        o.price
                    ),
                },
                x,
                top + 279.,
                17.,
                WHITE,
            );
            self.text(
                &format!(
                    "{} incoming   /   {} days remaining",
                    1 + incoming.count(),
                    o.expires.saturating_sub(a.game.steps).div_ceil(20)
                ),
                x,
                top + 308.,
                16.,
                FAINT,
            );
            if self.button("Accept", x, top + 328., 224., true) {
                a.order("accept", o.serial, 0)
            }
            if self.button("Decline", x + 234., top + 328., 224., false) {
                a.order("decline", o.serial, 0)
            }
        } else {
            self.center("No incoming offers", x + 229., top + 299., 18., FAINT);
            self.center(
                "Two allies max. Breaking a pact damages trust.",
                x + 229.,
                top + 334.,
                16.,
                FAINT,
            )
        }
    }
}
impl Ui<'_> {
    fn card(&mut self, font: &Font, title: &str, lines: &[(String, Color)], accent: Color) {
        let (w, h) = (self.w, self.h);
        let cw = lines.iter().map(|l| self.width_of(&l.0, 14.)).fold(
            measure_text(title, Some(font), 40, 18. / 40.).width,
            f32::max,
        ) + 28.;
        let ch = 38. + lines.len() as f32 * 20.;
        // Keep the city itself visible when the camera is centered over it.
        let center =
            (self.mouse.x - w * 0.5).abs() < w * 0.18 && (self.mouse.y - h * 0.5).abs() < h * 0.2;
        let cx = if center {
            w - cw - 16.
        } else {
            (self.mouse.x + 18.).min(w - cw - 8.)
        };
        let cy = if center {
            h - 173. - ch
        } else {
            (self.mouse.y + 20.).min(h - ch - 120.)
        };
        box_at(cx, cy, cw, ch);
        draw_rectangle(cx + 6., cy + 10., 2., ch - 20., accent);
        engraved(font, title, cx + 14., cy + 25., 18., WHITE);
        for (k, (line, c)) in lines.iter().enumerate() {
            self.text(line, cx + 14., cy + 46. + k as f32 * 20., 14., *c);
        }
    }
    /// Hover card for placement modes and open water; None falls back to the territory card.
    fn special_card(&mut self, a: &mut App, i: usize) -> Option<HoverCard> {
        let (bad, ok) = (rgb(0xff7a66), rgb(0x9be27a));
        let owner = a.game.tiles[i] as usize;
        if a.game.realms[a.id].area == 0 {
            return None;
        }
        if a.placing == Some(Place::Route) && owner > 0 && owner != a.id {
            let bucket = a.game.steps / 40;
            if a.plan.0 != owner || a.plan.1 != bucket {
                a.plan = (owner, bucket, a.game.plan_route(a.id, i));
            }
        }
        let me = &a.game.realms[a.id];
        let verdict = |problem: Option<&str>, action: &str| match problem {
            Some(p) => (p.to_string(), bad),
            None => (format!("{action}   •   Esc cancels"), ok),
        };
        let spaced =
            |list: &[usize], gap: f32| list.iter().any(|&f| coord(f).distance(coord(i)) < gap);
        match a.placing {
            Some(Place::Fort) => {
                let price = me.fort_price();
                let problem = if atlas().map[i] == 255 || owner != a.id {
                    Some("Forts stand on your own land")
                } else if spaced(&me.forts, FORT_SPACING) {
                    Some("Too close to another of your forts")
                } else if me.forts.len() >= MAX_FORTS {
                    Some("Fort limit reached")
                } else if me.gold < price {
                    Some("Not enough gold")
                } else {
                    None
                };
                Some((
                    "Raise a fort".into(),
                    vec![
                        (
                            format!(
                                "{} gold   •   protects {} tiles around it",
                                price, FORT_RADIUS
                            ),
                            FAINT,
                        ),
                        verdict(problem, "Click to raise it"),
                    ],
                    GOLD,
                ))
            }
            Some(Place::Port) => {
                let price = me.port_price();
                let problem = if atlas().map[i] == 255 {
                    Some("Click your coastline, not the sea")
                } else if owner != a.id {
                    Some("Ports stand on your own coast")
                } else if !coastal(i) {
                    Some("Ports must touch the sea")
                } else if spaced(&me.ports, 30.) {
                    Some("Too close to another of your ports")
                } else if me.ports.len() >= MAX_PORTS {
                    Some("Port limit reached")
                } else if me.gold < price {
                    Some("Not enough gold")
                } else {
                    None
                };
                Some((
                    "Build a port".into(),
                    vec![
                        (
                            format!(
                                "{} gold   •   +{} trade routes, builds warships",
                                price, ROUTES_PER_PORT
                            ),
                            FAINT,
                        ),
                        verdict(problem, "Click to build"),
                    ],
                    GOLD,
                ))
            }
            Some(Place::Warship) => {
                let price = me.warship_price();
                let problem = if atlas().map[i] != 255 {
                    Some("Warships hold station on open water")
                } else if me.ports.is_empty() {
                    Some("Build a port first")
                } else if me.warships.len() >= MAX_WARSHIPS {
                    Some("Warship limit reached")
                } else if me.gold < price {
                    Some("Not enough gold")
                } else {
                    None
                };
                Some((
                    "Station a warship".into(),
                    vec![
                        (
                            format!("{} gold   •   guns reach {} tiles", price, GUN_RANGE),
                            FAINT,
                        ),
                        (
                            "Sinks hostile warships and transports, raids enemy merchants".into(),
                            FAINT,
                        ),
                        verdict(problem, "Click to launch"),
                    ],
                    GOLD,
                ))
            }
            Some(Place::Road) => {
                let mut path = a.road.clone();
                path.push(i);
                let cost = road_cost(&path);
                let (msg, ink) = if a.road.is_empty() {
                    ("Click or drag from your own land", FAINT)
                } else if !road_segment(*a.road.last().unwrap(), i) {
                    ("Cannot cross sea", bad)
                } else if cost > me.gold {
                    ("Not enough gold", bad)
                } else if owner == 0 || owner == a.id {
                    ("Add a bend or finish in another realm", FAINT)
                } else if a.game.at_war(a.id, owner) {
                    ("At war with partner", bad)
                } else if me.routes.iter().any(|r| r.partner == owner) {
                    ("Close the old route first", bad)
                } else if me.routes.len() >= me.route_capacity() {
                    ("Build a port for more routes", bad)
                } else {
                    ("Release to open wagon route", ok)
                };
                Some((
                    format!("Trade road  •  {cost} gold"),
                    vec![
                        (msg.into(), ink),
                        ("Backspace: undo   /   Esc: cancel".into(), FAINT),
                    ],
                    GOLD,
                ))
            }
            Some(Place::Route) => {
                if owner == 0 || owner == a.id || atlas().map[i] == 255 {
                    return Some((
                        "Open a trade route".into(),
                        vec![
                            ("Point at another realm's land".into(), FAINT),
                            (
                                format!(
                                    "{} of {} routes in use",
                                    me.routes.len(),
                                    me.route_capacity()
                                ),
                                FAINT,
                            ),
                        ],
                        GOLD,
                    ));
                }
                let mut v = vec![];
                if let (true, Some((path, sea))) = (a.plan.0 == owner, &a.plan.2) {
                    let len = length(path);
                    let day = route_value(len, *sea, me.build[2]) * 20 / SAILING_INTERVAL as i64;
                    v.push((
                        format!(
                            "{} route   •   {} tiles",
                            if *sea { "Sea" } else { "Wagon" },
                            len as i64
                        ),
                        FAINT,
                    ));
                    v.push((
                        format!("About {} gold a day for you, {} for them", day, day / 2),
                        GOLD,
                    ));
                }
                let problem = if a.game.at_war(a.id, owner) {
                    Some("No trade while at war")
                } else if me.routes.iter().any(|r| r.partner == owner) {
                    Some("You already trade with them")
                } else if me.routes.len() >= me.route_capacity() {
                    Some("Route limit reached  •  each port adds two")
                } else if a.plan.2.is_none() {
                    Some("No route  •  both need ports, or share an island")
                } else {
                    None
                };
                v.push(verdict(problem, "Click to open"));
                Some((format!("Trade with {}", NAMES[owner]), v, team(owner)))
            }
            None if atlas().map[i] == 255 && !me.warships.is_empty() => Some((
                "Open sea".into(),
                vec![(
                    format!(
                        "{} warships   •   click to send the nearest here",
                        me.warships.len()
                    ),
                    GOLD,
                )],
                rgb(0x5fb7d6),
            )),
            None => None,
        }
    }
    /// End-of-match report: territory share over time and the player's record.
    fn summary(&mut self, a: &mut App, x: f32, y: f32) {
        let win = a.game.winner;
        self.text(
            &if win == a.id && !a.spectating() {
                format!("Your banner flies over {}", atlas().choice.name())
            } else {
                format!("{} conquered {}", NAMES[win], atlas().choice.name())
            },
            x + 32.,
            y + 93.,
            17.,
            FAINT,
        );
        let (cx, cy, cw, ch) = (x + 32., y + 112., 442., 178.);
        draw_rectangle(cx, cy, cw, ch, rgb(0x0f2130));
        let peak = a
            .history
            .iter()
            .flat_map(|h| h.iter().copied())
            .fold(0.6f32, f32::max);
        let py = |v: f32| cy + ch - 8. - v / peak * (ch - 16.);
        for k in 0..=4 {
            let v = peak * k as f32 / 4.;
            draw_line(cx, py(v), cx + cw, py(v), 1., Color::new(1., 1., 1., 0.06));
        }
        let goal = py(0.55);
        let mut gx = cx;
        while gx < cx + cw {
            draw_line(
                gx,
                goal,
                (gx + 6.).min(cx + cw),
                goal,
                1.,
                Color::new(1., 0.82, 0.49, 0.6),
            );
            gx += 11.
        }
        self.text("55% to win", cx + cw - 78., goal - 5., 12., GOLD);
        let n = a.history.len();
        if n >= 2 {
            let px = |i: usize| cx + 6. + i as f32 / (n - 1) as f32 * (cw - 12.);
            // Identify lines without relying on the ability to distinguish all 14 hues.
            let sample = (((self.mouse.x - cx - 6.) / (cw - 12.)).clamp(0., 1.) * (n - 1) as f32)
                .round() as usize;
            let hovered = Rect::new(cx, cy, cw, ch).contains(self.mouse);
            let mut nearest = None;
            let mut distance = f32::MAX;
            let mut order: Vec<usize> = (1..=N).collect();
            order.sort_by_key(|&r| (r == a.id || r == win, r));
            for r in order {
                let best = a.history.iter().map(|h| h[r]).fold(0., f32::max);
                if best < 0.025 && r != a.id {
                    continue;
                }
                let gap = (self.mouse.y - py(a.history[sample][r])).abs();
                if hovered && gap <= distance {
                    nearest = Some(r);
                    distance = gap;
                }
                let thick = if r == a.id || r == win { 3. } else { 2. };
                let mut c = team(r);
                if r != a.id && r != win && access::current().palette == 0 {
                    c.a = 0.55
                }
                for i in 1..n {
                    draw_line(
                        px(i - 1),
                        py(a.history[i - 1][r]),
                        px(i),
                        py(a.history[i][r]),
                        thick,
                        c,
                    )
                }
            }
            if let Some(r) = nearest {
                let value = a.history[sample][r];
                let sx = px(sample);
                draw_line(sx, cy, sx, cy + ch, 1., FAINT);
                draw_circle(sx, py(value), 6., WHITE);
                draw_circle(sx, py(value), 4., team(r));
                let label = format!("{}  {:.1}%", NAMES[r], 100. * value);
                let width = self.width_of(&label, 15.) + 18.;
                let left = if sx < cx + cw / 2. {
                    sx + 10.
                } else {
                    sx - width - 10.
                };
                draw_rectangle(left, cy + 8., width, 26., rgb(0x162637));
                self.text(&label, left + 9., cy + 26., 15., WHITE);
            }
        }
        let me = &a.game.realms[a.id];
        let day = 1 + a.game.steps / 20;
        self.text(
            &format!(
                "Day {}   •   peak army {}   •   {} realms conquered",
                day, a.peak_army, a.taken
            ),
            x + 32.,
            y + 318.,
            16.,
            WHITE,
        );
        self.text(
            &format!(
                "Final share {:.1}%   •   {} buildings   •   {} trade gold   •   {} ships sunk",
                me.area as f32 * 100. / a.game.total as f32,
                me.build.iter().sum::<i64>() + (me.forts.len() + me.ports.len()) as i64,
                me.ledger,
                me.prizes.0
            ),
            x + 32.,
            y + 342.,
            16.,
            FAINT,
        );
        if self.button("Return to map", x + 32., y + 368., 217., false) {
            a.panel = 0
        }
        if self.button("New solo match", x + 257., y + 368., 217., true) {
            let full = a.full;
            *a = App::new();
            a.full = full
        }
        if a.market.recording.is_some()
            && self.button("Save replay", x + 32., y + 420., 217., false)
        {
            a.save_replay();
        }
        if get_time() < a.until {
            self.text(&a.notice, x + 32., y + 478., 15., GOLD);
        }
        if !cfg!(target_arch = "wasm32")
            && self.button("Quit to desktop", x + 257., y + 420., 217., false)
        {
            a.quit = true
        }
    }
}
/// A dashed line along a waypoint route, draped over the terrain.
fn route_line(
    path: &[usize],
    project: &impl Fn(Vec3) -> Option<Vec2>,
    ground: &Heights,
    c: Color,
    t: f32,
    width: f32,
) {
    let lift = |v: Vec3| vec3(v.x, ground[tile(v)].max(0.) + 1.2, v.z);
    let mut pts = vec![];
    for pair in path.windows(2) {
        let (p, q) = (coord(pair[0]), coord(pair[1]));
        let n = (p.distance(q) / 6.).ceil().max(1.) as usize;
        for k in 0..n {
            pts.push(lift(p.lerp(q, k as f32 / n as f32)))
        }
    }
    if let Some(&l) = path.last() {
        pts.push(lift(coord(l)))
    }
    for (k, pair) in pts.windows(2).enumerate() {
        if (k as f32 - t * 4.).rem_euclid(3.) < 1.8 {
            if let (Some(p), Some(q)) = (project(pair[0]), project(pair[1])) {
                draw_line(p.x, p.y, q.x, q.y, width, c)
            }
        }
    }
}
