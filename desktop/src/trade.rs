use crate::game::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Offer {
    pub from: usize,
    pub to: usize,
    pub importing: bool,
    pub alliance: bool,
    pub price: i64,
    pub expires: u64,
    pub serial: usize,
}
impl Offer {
    pub fn parties(self) -> (usize, usize) {
        if self.importing {
            (self.from, self.to)
        } else {
            (self.to, self.from)
        }
    }
}
#[derive(Serialize, Deserialize, Default)]
pub struct Exchange {
    // Snapshots may skip frames. Sequence numbers let each client consume lines once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chat: Vec<ChatLine>,
    #[serde(skip)]
    next_chat: [f64; N + 1],
    /// One public rally point per seat. Expiration follows the shared campaign clock.
    #[serde(default)]
    pub beacons: [Option<(usize, u64)>; N + 1],
    pub pending: Vec<Offer>,
    pub receipt: [(usize, String); N + 1],
    serial: usize,
    /// World market price in gold for a 500-food lot.
    #[serde(default)]
    pub price: i64,
    /// One price sample per game day, newest last.
    #[serde(default)]
    pub history: Vec<i64>,
    #[serde(default)]
    day: u64,
}
pub const CHAT_LIMIT: usize = 48;
pub const CHAT_HISTORY: usize = 16;
#[derive(Serialize, Deserialize, Clone)]
pub struct ChatLine {
    pub seq: u64,
    pub sender: usize,
    pub text: String,
}
impl ChatLine {
    pub fn valid(&self) -> bool {
        (1..=N).contains(&self.sender)
            && !self.text.is_empty()
            && self.text.len() <= CHAT_LIMIT
            && self.text.chars().all(chat_char)
    }
}
pub fn chat_char(c: char) -> bool {
    c == ' ' || c.is_ascii_graphic()
}
pub const LOT: i64 = 500;
/// Each lot traded moves the world price by this fraction.
const IMPACT: f64 = 0.02;
// Quotes reflect the trading partner's reserves. A spread prevents instant resale at a profit.
pub fn quote(partner: &Realm, importing: bool) -> i64 {
    let base = 200 + (1000 - partner.food).clamp(-1500, 1000) / 25;
    if importing {
        base + 30
    } else {
        base - 30
    }
}
impl Exchange {
    pub fn market(&self) -> i64 {
        if self.price == 0 {
            200
        } else {
            self.price
        }
    }
    /// Gold to buy `lots` from the world market, including the spread and price impact.
    pub fn bid(&self, lots: i64) -> i64 {
        (0..lots)
            .map(|k| self.market() as f64 * 1.08 * (1. + IMPACT).powi(k as i32))
            .sum::<f64>()
            .round() as i64
    }
    /// Gold received for selling `lots` to the world market.
    pub fn ask(&self, lots: i64) -> i64 {
        (0..lots)
            .map(|k| self.market() as f64 * 0.92 * (1. - IMPACT).powi(k as i32))
            .sum::<f64>()
            .round() as i64
    }
    /// Once a day the price drifts toward what the world's food per person implies.
    pub fn daily(&mut self, g: &Game) {
        let day = g.steps / 20;
        if day == self.day && !self.history.is_empty() {
            return;
        }
        self.day = day;
        let alive = g.realms.iter().skip(1).filter(|r| r.area > 0);
        let (food, pop) = alive.fold((0i64, 0i64), |(f, p), r| (f + r.food, p + r.pop));
        let per = food as f64 / pop.max(1) as f64;
        let fair = (200. * (0.08 / per.max(0.004)).powf(0.45)).clamp(70., 650.);
        let now = self.market() as f64;
        self.price = (now + (fair - now) * 0.12).round().max(40.) as i64;
        self.history.push(self.price);
        if self.history.len() > 40 {
            self.history.remove(0);
        }
    }
    fn notify(&mut self, id: usize, msg: &str) {
        self.receipt[id].0 += 1;
        self.receipt[id].1 = msg.to_owned()
    }
    fn sign(&mut self, g: &mut Game, a: usize, b: usize) -> bool {
        if g.realms[a].allied(b)
            || g.realms[a].allies.count_ones() >= 2
            || g.realms[b].allies.count_ones() >= 2
        {
            self.notify(a, "Alliance unavailable • two allies maximum");
            self.notify(b, "Alliance unavailable • two allies maximum");
            return false;
        }
        g.pact(a, b, true);
        self.pending
            .retain(|o| !o.alliance || !(o.from == a && o.to == b || o.to == a && o.from == b));
        self.notify(a, "Alliance signed • mutual attacks blocked");
        self.notify(b, "Alliance signed • mutual attacks blocked");
        true
    }
    fn settle(&mut self, g: &mut Game, o: Offer) -> bool {
        if o.alliance {
            return self.sign(g, o.from, o.to);
        }
        let (buyer, seller) = o.parties();
        if g.realms[buyer].area == 0
            || g.realms[seller].area == 0
            || g.realms[buyer].gold < o.price
            || g.realms[seller].food < 500
        {
            self.notify(o.from, "Trade failed • insufficient reserves");
            self.notify(o.to, "Trade failed • insufficient reserves");
            return false;
        }
        g.realms[buyer].gold -= o.price;
        g.realms[buyer].food += 500;
        g.realms[seller].gold += o.price;
        g.realms[seller].food -= 500;
        self.notify(buyer, &format!("Imported 500 food for {} gold", o.price));
        self.notify(seller, &format!("Exported 500 food for {} gold", o.price));
        true
    }
    pub fn prune(&mut self, g: &Game, human: &[bool]) {
        let mut expired = vec![];
        self.pending.retain(|o| {
            let valid = o.expires > g.steps
                && human[o.from]
                && human[o.to]
                && !g.realms[o.from].spectating()
                && !g.realms[o.to].spectating();
            if !valid {
                expired.push(o.from)
            }
            valid
        });
        for id in expired {
            self.notify(id, "Offer expired")
        }
    }
    pub fn command(
        &mut self,
        g: &mut Game,
        human: &[bool],
        id: usize,
        key: &str,
        a: usize,
        b: usize,
    ) -> bool {
        if g.winner != 0 || g.realms[id].spectating() {
            return false;
        }
        if let Some(raw) = key.strip_prefix("chat:") {
            // Real seconds: pausing or changing game speed cannot bypass the throttle.
            let now = macroquad::miniquad::date::now();
            if now < self.next_chat[id] {
                self.notify(id, "Chat cooldown • wait two seconds");
                return false;
            }
            let clean: String = raw
                .chars()
                .filter(|&c| chat_char(c))
                .take(CHAT_LIMIT)
                .collect();
            let text = clean.trim();
            if text.is_empty() {
                return false;
            }
            self.next_chat[id] = now + 2.;
            let seq = self.chat.last().map_or(1, |m| m.seq + 1);
            if self.chat.len() == CHAT_HISTORY {
                self.chat.remove(0);
            }
            self.chat.push(ChatLine {
                seq,
                sender: id,
                text: text.into(),
            });
            return true;
        }
        self.prune(g, human);
        if let Some(points) = key.strip_prefix("road:") {
            return serde_json::from_str::<Vec<usize>>(points).is_ok_and(|p| g.build_road(id, p));
        }
        match key {
            "beacon" if a < MAP.len() => {
                self.beacons[id] = Some((a, g.steps + 12 * TICKS_PER_SEC));
                true
            }
            "buy" | "sell" => {
                let lots = a.clamp(1, 10) as i64;
                let r = &mut g.realms[id];
                if key == "buy" {
                    let cost = self.bid(lots);
                    if r.gold < cost {
                        self.notify(id, "Not enough gold");
                        return false;
                    }
                    r.gold -= cost;
                    r.food += LOT * lots;
                    self.price =
                        (self.market() as f64 * (1. + IMPACT).powi(lots as i32)).round() as i64;
                    self.notify(id, &format!("Bought {} food for {} gold", LOT * lots, cost));
                } else {
                    if r.food < LOT * lots {
                        self.notify(id, "Not enough food to sell");
                        return false;
                    }
                    let gain = self.ask(lots);
                    r.food -= LOT * lots;
                    r.gold += gain;
                    self.price =
                        (self.market() as f64 * (1. - IMPACT).powi(lots as i32)).round() as i64;
                    self.notify(id, &format!("Sold {} food for {} gold", LOT * lots, gain));
                }
                true
            }
            "dissolve" if g.realms[id].allied(a) => {
                g.pact(id, a, false);
                self.notify(id, "Alliance ended");
                self.notify(a, "Your ally ended the pact");
                true
            }
            "ally" if (1..=N).contains(&a) && id != a && g.realms[a].area > 0 => {
                if self.pending.iter().any(|o| o.from == id) {
                    self.notify(id, "Withdraw your pending offer first");
                    return false;
                }
                if g.realms[id].allied(a)
                    || g.realms[id].allies.count_ones() >= 2
                    || g.realms[a].allies.count_ones() >= 2
                {
                    self.notify(id, "Two allies maximum per nation");
                    return false;
                }
                if !human[a] || g.realms[a].resigned {
                    if g.realms[id].army * 3 < g.realms[a].army {
                        self.notify(id, "Bot declined • build a stronger army");
                        return false;
                    }
                    return self.sign(g, id, a);
                }
                self.serial += 1;
                self.pending.push(Offer {
                    from: id,
                    to: a,
                    price: 0,
                    alliance: true,
                    importing: false,
                    expires: g.steps + 2400,
                    serial: self.serial,
                });
                self.notify(id, "Alliance proposed");
                self.notify(a, "New alliance proposal • press 4");
                true
            }
            "accept" | "decline" | "cancel" => {
                let Some(index) = self.pending.iter().position(|o| {
                    o.serial == a
                        && if key == "cancel" {
                            o.from == id
                        } else {
                            o.to == id
                        }
                }) else {
                    return false;
                };
                let o = self.pending.remove(index);
                if key == "accept" {
                    return self.settle(g, o);
                }
                self.notify(
                    o.from,
                    if key == "cancel" {
                        "Offer withdrawn"
                    } else {
                        "Offer declined"
                    },
                );
                true
            }
            "import" | "export" => {
                if a == id
                    || !(1..=N).contains(&a)
                    || g.realms[a].area == 0
                    || self.pending.iter().any(|o| o.from == id)
                {
                    return false;
                }
                let importing = key == "import";
                let price = quote(&g.realms[a], importing);
                if b != price as usize {
                    self.notify(id, "Quote changed • try again");
                    return false;
                }
                self.serial += 1;
                let o = Offer {
                    from: id,
                    to: a,
                    price,
                    importing,
                    alliance: false,
                    serial: self.serial,
                    expires: g.steps + 2400,
                };
                let (buyer, seller) = o.parties();
                if g.realms[buyer].gold < price || g.realms[seller].food < 500 {
                    self.notify(id, "Not enough gold or food to trade");
                    return false;
                }
                if human[a] && !g.realms[a].resigned {
                    self.pending.push(o);
                    self.notify(id, "Offer sent");
                    self.notify(a, "New trade offer • press 4");
                    true
                } else if (importing && g.realms[a].food < 700)
                    || (!importing && g.realms[a].gold < price + 200)
                {
                    self.notify(id, "Partner is protecting its reserves");
                    false
                } else {
                    self.settle(g, o)
                }
            }
            _ => g.command(id, key, a, b),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trade_conserves_resources_and_needs_consent() {
        let mut g = Game::new();
        let mut e = Exchange::default();
        let mut h = [false; N + 1];
        h[1] = true;
        h[2] = true;
        let cost = quote(&g.realms[2], true) as usize;
        assert!(e.command(&mut g, &h, 1, "import", 2, cost));
        assert_eq!(g.realms[1].food, 840);
        let n = e.pending[0].serial;
        assert!(!e.command(&mut g, &h, 3, "accept", n, 0));
        assert!(e.command(&mut g, &h, 2, "accept", n, 0));
        assert!(!e.command(&mut g, &h, 2, "accept", n, 0));
        assert_eq!((g.realms[1].food, g.realms[2].food), (1340, 340));
        assert_eq!(g.realms[1].gold + g.realms[2].gold, 2500);
        assert!(e.command(&mut g, &h, 1, "import", 3, cost));
        assert_eq!(g.realms[3].food, 340);
        assert!(!e.command(&mut g, &h, 1, "import", 3, cost));
    }
}

#[cfg(test)]
mod pact_tests {
    use super::*;
    #[test]
    fn consent_and_ceasefire() {
        let mut g = Game::desktop();
        let mut market = Exchange::default();
        let mut h = [false; N + 1];
        h[1] = true;
        h[2] = true;
        assert!(market.command(&mut g, &h, 1, "ally", 2, 0));
        assert!(!g.realms[1].allied(2));
        assert!(market.command(&mut g, &h, 2, "decline", 1, 0));
        assert!(!g.realms[1].allied(2));
        assert!(market.command(&mut g, &h, 1, "ally", 2, 0));
        let point = g
            .tiles
            .iter()
            .enumerate()
            .find(|(i, t)| **t == 0 && g.tiles[i - 1] == 1)
            .map(|(i, _)| i)
            .unwrap();
        g.tiles[point] = 2;
        assert!(g.command(1, "attack", point, 50));
        assert!(market.command(&mut g, &h, 2, "accept", 2, 0));
        assert!(g.realms[1].waves.is_empty());
        assert!(g.realms[2].allied(1));
        assert!(!g.command(1, "attack", point, 50));
        assert!(market.command(&mut g, &h, 1, "dissolve", 2, 0));
        assert!(g.command(1, "attack", point, 50));
        assert!(market.command(&mut g, &h, 1, "ally", 3, 0));
        assert!(g.realms[3].allied(1));
    }
}

#[cfg(test)]
mod front_tests {
    use super::*;
    #[test]
    fn simultaneous_fronts() {
        let mut g = Game::desktop();
        // Two neutral tiles on realm 1's border, then hand one to realm 2 to create a second enemy.
        let border: Vec<usize> = (W..g.tiles.len() - W)
            .filter(|&i| g.tiles[i] == 0 && g.tiles[i - 1] == 1)
            .collect();
        let (wild, rival) = (border[0], border[border.len() - 1]);
        g.tiles[rival] = 2;
        let army = g.realms[1].army;
        assert!(g.command(1, "attack", wild, 50));
        assert!(g.command(1, "attack", rival, 50));
        assert_eq!(g.realms[1].waves.len(), 2);
        let committed: i64 = g.realms[1].waves.iter().map(|w| w.budget).sum();
        assert_eq!(committed, army / 2 + (army - army / 2) / 2);
        // A second order on the same enemy reinforces that front instead of opening a new one.
        assert!(g.command(1, "attack", wild, 50));
        assert_eq!(g.realms[1].waves.len(), 2);
        assert!(g.realms[1].free() >= 0 && g.realms[1].army - g.realms[1].free() <= army);
        let before = g.realms[1].area;
        for _ in 0..40 {
            g.desktop_tick(&[
                false, true, true, true, true, true, true, true, true, true, true, true, true,
                true, true,
            ]);
        }
        assert!(g.realms[1].area > before);
        let t = g.realms[1].waves[0].target;
        assert!(g.command(1, "recall", t, 0));
        assert!(g.realms[1].waves.iter().all(|w| w.target != t));
        assert!(g.command(1, "recall", 0, 0));
        assert!(g.realms[1].waves.is_empty());
    }
}

#[cfg(test)]
mod market_tests {
    use super::*;
    #[test]
    fn world_market_has_a_spread_and_reacts() {
        let mut g = Game::desktop();
        let mut e = Exchange::default();
        let h = [true; N + 1];
        e.daily(&g);
        let start = e.market();
        assert!(e.bid(1) > e.ask(1), "spread");
        assert!(e.bid(5) > e.bid(1) * 5, "big orders pay impact");
        let gold = g.realms[1].gold;
        assert!(e.command(&mut g, &h, 1, "buy", 1, 0));
        assert_eq!(
            g.realms[1].gold,
            gold - (start as f64 * 1.08).round() as i64
        );
        assert!(e.market() > start);
        // Buying and selling straight back loses money.
        let before = g.realms[1].gold;
        assert!(e.command(&mut g, &h, 1, "sell", 1, 0));
        assert!(g.realms[1].gold < before + (start as f64 * 1.08) as i64);
        // A food glut drives the price down over the following days.
        for r in &mut g.realms {
            r.food = 200_000
        }
        let p = e.market();
        for d in 1..=20 {
            g.steps = d * 20;
            e.daily(&g);
        }
        assert!(e.market() < p);
        assert_eq!(e.history.len(), 21);
    }
}
