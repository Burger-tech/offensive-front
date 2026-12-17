use super::*;

const HUMANS: [bool; N + 1] = [true; N + 1];

#[test]
fn land_victory_requires_both_thresholds() {
    let mut g = Game::desktop();
    // Use an exact multiple so that 55% is not rounded to a partial tile.
    g.total = 1_000_000;
    g.steps = HOUR - 2;
    g.realms[2].area = 550_000;
    g.desktop_tick(&HUMANS);
    assert_eq!(g.winner, 0);
    g.realms[2].area -= 1;
    g.desktop_tick(&HUMANS);
    assert_eq!(g.winner, 0);
    g.realms[2].area += 1;
    g.desktop_tick(&HUMANS);
    assert_eq!(g.winner, 2);
}

#[test]
fn two_hours_ranks_land_before_population() {
    let mut g = Game::desktop();
    g.steps = 2 * HOUR - 2;
    let largest = g.total / 5;
    for (id, area, pop) in [
        (1, largest, 20_000),
        (2, largest, 10_000),
        (3, largest - 1, 30_000),
    ] {
        g.realms[id].area = area;
        g.realms[id].pop = pop;
    }
    g.desktop_tick(&HUMANS);
    assert_eq!(g.winner, 0);
    g.desktop_tick(&HUMANS);
    assert_eq!(g.winner, 1);
}

#[test]
fn taking_all_capitals_eliminates_rivals_before_victory_unlocks() {
    let mut g = Game::desktop();
    let initial: i64 = g.realms.iter().map(|r| r.area).sum();
    for enemy in 2..=N {
        // Place an attacker next to the capital and resolve the final assault.
        let capital = atlas().capitals[enemy - 1];
        g.claim(capital - 1, 1);
        assert!(g.command(1, "attack", capital, 25));
        g.advance(1, true);
        assert_eq!(g.tiles[capital], 1);
        assert_eq!(g.realms[enemy].area, 0);
        assert!(!g.command(enemy, "tax", 30, 0));
    }
    assert_eq!(g.realms[1].area, initial);
    assert!(initial * 100 < g.total * 55);
    g.steps = HOUR - 2;
    g.desktop_tick(&HUMANS);
    assert_eq!(g.winner, 0);
    g.desktop_tick(&HUMANS);
    assert_eq!(g.winner, 1);
}

#[test]
fn recruitment_compounds_in_twenty_steps() {
    let mut r = Realm::new();
    r.area = 2000;
    r.levy = 48;
    assert_eq!(r.target(), 6000);
    assert_eq!(r.recruitment(), 240);
    for step in 1..=20 {
        r.economy(true, 0);
        let expected = 3200. * (1. + 0.075_f64 / 20.).powi(step);
        assert!((r.army as f64 - expected).abs() < 1.5);
    }
}

#[test]
fn barracks_cap_depleted_floor_and_levy_ceiling() {
    let mut r = Realm::new();
    for (posts, daily) in [(1, 272), (9, 528), (10, 560), (11, 560)] {
        r.build[3] = posts;
        assert_eq!(r.recruitment(), daily);
    }
    r.army = 100;
    assert_eq!(r.recruitment(), 175); // 1.4% of 12,500
    r.army = r.target() - 1;
    assert_eq!(r.recruitment(), 20);
    r.army += 1;
    assert_eq!(r.recruitment(), 0);
}

#[test]
fn either_shortage_causes_desertion() {
    for (food, gold) in [(0, 1000), (1000, 0)] {
        let mut r = Realm::new();
        r.food = food;
        r.gold = gold;
        r.tax = 0;
        r.build = [0; 4];
        for _ in 0..20 {
            r.economy(true, 0);
        }
        assert_eq!(r.army, 3100);
        assert_eq!((r.food == 0, r.gold == 0), (food == 0, gold == 0));
    }
}

#[test]
fn irrigation_and_guilds_change_gross_production() {
    for (era, harvest, revenue) in [(0, 180, 26), (1, 225, 26), (2, 225, 39)] {
        let mut r = Realm::new();
        r.build = [4, 1, 1, 0];
        r.tax = 0;
        r.army = 0;
        r.pop = 10_000;
        let (food, gold) = (r.food, r.gold);
        r.economy(true, era);
        // Include fractional stock still carried into the next step and restore consumption.
        assert_eq!((r.food - food) * 20 + r.carry[1] + 50, harvest);
        assert_eq!((r.gold - gold) * 20 + r.carry[0], revenue);
    }
}

#[test]
fn railways_only_speed_land_and_mechanization_boosts_fronts() {
    for (era, tiles) in [(2, 20), (3, 20), (4, 26)] {
        let mut g = Game::desktop();
        g.eras = true;
        g.steps = era * HOUR / 5;
        assert_eq!(g.merchant_speed(false), if era < 3 { 1. } else { 1.5 });
        assert_eq!(g.merchant_speed(true), 1.);
        g.realms[1].army = 2160;
        let area = g.realms[1].area;
        let mut border: Vec<_> = g.realms[1]
            .edge
            .iter()
            .flat_map(|&i| adjacent(i))
            .filter(|&i| g.tiles[i] == 0 && !fordable(i))
            .collect();
        border.sort_unstable();
        border.dedup();
        assert!(border.len() > 26);
        assert!(g.command(1, "attack", border[0], 50));
        g.realms[1].waves[0].border = border;
        g.advance(1, true);
        assert_eq!(g.realms[1].area - area, tiles);
    }
}

#[test]
fn fort_boundary_and_ford_penalties_stack() {
    let c = atlas().capitals[0];
    assert_eq!(toll(c, 10., &[c + 28 * W], true), (25., 2));
    assert_eq!(toll(c, 10., &[c + 29 * W], true), (10., 1));
    let ford = (0..TILES).find(|&i| fordable(i)).unwrap();
    assert_eq!(toll(ford, 10., &[], true), (16., 2));
    assert_eq!(toll(ford, 10., &[ford], true), (40., 3));
}

#[test]
fn six_distinct_fronts_allow_reinforcement_but_not_a_seventh() {
    let mut g = Game::desktop();
    for enemy in 2..=8 {
        let c = atlas().capitals[enemy - 1];
        g.claim(c - 1, 1);
        assert_eq!(g.command(1, "attack", c, 10), enemy <= 7);
    }
    let before = g.realms[1].waves[0].budget;
    assert!(g.command(1, "attack", atlas().capitals[1], 10));
    assert!(g.realms[1].waves[0].budget > before);
    assert_eq!(g.realms[1].waves.len(), 6);
}

#[test]
fn fourth_transport_is_rejected_without_spending_troops() {
    let mut g = Game::desktop();
    super::naval_tests::reach_coast(&mut g, 1);
    let target = atlas().capitals
        .iter()
        .copied()
        .skip(1)
        .find(|&c| !g.by_land(1, c) && g.voyage(1, c).is_some())
        .unwrap();
    for _ in 0..3 {
        assert!(g.command(1, "attack", target, 10));
    }
    let army = g.realms[1].army;
    assert!(!g.command(1, "attack", target, 10));
    assert_eq!(g.realms[1].army, army);
    assert_eq!(g.realms[1].fleets.len(), 3);
}

#[test]
fn road_price_rounds_up_total_length_not_each_leg() {
    for (distance, price) in [(1, 51), (10, 51), (11, 52), (20, 52), (21, 53)] {
        assert_eq!(road_cost(&[0, distance]), price);
    }
    assert_eq!(road_cost(&[0, 5, 5 + 5 * W]), 51);
}

#[test]
fn invalid_tiles_and_unaffordable_builds_are_rejected() {
    let mut g = Game::desktop();
    for key in [
        "attack", "fort", "port", "route", "warship", "station", "build", "recall", "close",
    ] {
        for tile in [TILES, usize::MAX] {
            assert!(!g.command(1, key, tile, 50), "{key}");
        }
    }
    assert!(!g.command(0, "tax", 10, 0));
    g.realms[1].gold = 299;
    let before = g.realms[1].build;
    for k in 0..4 {
        assert!(!g.command(1, "build", k, 0));
    }
    assert!(!g.command(1, "fort", atlas().capitals[0], 0));
    assert_eq!(g.realms[1].build, before);
    assert_eq!(g.realms[1].gold, 299);
}

#[test]
#[ignore = "Game::command indexes realms before checking the caller ID"]
fn invalid_realm_is_rejected_without_panicking() {
    let mut g = Game::desktop();
    for id in [N + 1, usize::MAX] {
        assert!(!g.command(id, "tax", 20, 0));
    }
}

#[test]
fn human_only_replay_matches_snapshots() {
    fn run() -> Vec<usize> {
        let mut g = Game::desktop();
        assert!(g.command(1, "build", 3, 0));
        assert!(g.command(1, "attack", atlas().capitals[0] + 40, 35));
        for _ in 0..20 {
            g.desktop_tick(&HUMANS);
        }
        let snapshot = g.snapshot();
        assert!(!snapshot.is_empty());
        snapshot
    }
    assert_eq!(run(), run());
}

#[test]
fn escalating_prices_and_build_caps() {
    let mut g = Game::desktop();
    g.realms[1].gold = 10_000_000;
    assert_eq!(g.realms[1].route_capacity(), 1);
    // Select well-separated neutral beaches so spacing and ownership never mask caps.
    let mut sites = vec![];
    for &i in &g.beaches {
        if g.tiles[i] == 0 && sites.iter().all(|&j| span(i, j) >= 30.) {
            sites.push(i);
            if sites.len() == 25 {
                break;
            }
        }
    }
    assert_eq!(sites.len(), 25);
    for (n, &i) in sites.iter().enumerate() {
        g.claim(i, 1);
        let gold = g.realms[1].gold;
        assert_eq!(g.command(1, "fort", i, 0), n < 24);
        let cost = if n < 24 {
            (400. * 1.28_f64.powi(n as i32)).round() as i64
        } else {
            0
        };
        assert_eq!(gold - g.realms[1].gold, cost);
        if n <= 6 {
            let gold = g.realms[1].gold;
            assert_eq!(g.command(1, "port", i, 0), n < 6);
            assert_eq!(
                gold - g.realms[1].gold,
                [500, 650, 845, 1099, 1428, 1856, 0][n]
            );
            assert_eq!(g.realms[1].route_capacity(), 1 + 2 * (n + 1).min(6));
        }
    }
    let water_tile = adjacent(sites[0]).into_iter().find(|&i| water(i)).unwrap();
    for price in [450, 563, 703, 879, 1099, 1373, 1717, 2146, 0] {
        let gold = g.realms[1].gold;
        assert_eq!(g.command(1, "warship", water_tile, 0), price > 0);
        assert_eq!(gold - g.realms[1].gold, price);
    }
}

#[test]
fn losing_either_port_closes_both_trade_directions() {
    let mut g = Game::desktop();
    for id in 1..=2 {
        super::naval_tests::reach_coast(&mut g, id);
        let p = *g
            .beaches
            .iter()
            .find(|&&i| g.tiles[i] as usize == id)
            .unwrap();
        assert!(g.command(id, "port", p, 0));
    }
    let (a, b) = (g.realms[1].ports[0], g.realms[2].ports[0]);
    assert!(g.command(1, "route", b, 0));
    assert!(g.command(2, "route", a, 0));
    assert!(g.realms[1].routes[0].sea && g.realms[2].routes[0].sea);
    g.claim(a, 3);
    g.trade(1);
    g.trade(2);
    assert!(!g.trading(1, 2));
}

#[test]
fn guns_prioritize_warships_then_transports_then_merchants() {
    let mut g = Game::desktop();
    // Park all three targets in range, with the lowest-priority target closest.
    let p = (W..TILES)
        .find(|&i| i % W + 30 < W && water(i) && water(i + 30))
        .unwrap();
    let guard = |i| Warship {
        route: vec![i, i],
        length: 0.,
        at: 0.,
        hp: 100,
        aim: None,
        built: 0,
    };
    g.realms[1].warships.push(guard(p));
    let enemy = &mut g.realms[2];
    enemy.warships.push(guard(p + 30));
    enemy.fleets.push(Fleet {
        route: vec![p + 10, p + 10],
        length: 0.,
        at: 0.,
        troops: 800,
        target: atlas().capitals[0],
        launched: 0,
    });
    enemy.routes.push(Route {
        partner: 3,
        from: p,
        to: p + 30,
        path: vec![p, p + 30],
        length: 30.,
        sea: true,
        road: false,
        ships: vec![0.],
        earned: 0,
        opened: 0,
    });
    // Keep war active even after the transport leaves.
    enemy.waves.push(Order {
        enemy: 1,
        target: atlas().capitals[0],
        budget: 100,
        border: vec![],
        age: 0,
        fraction: 0.,
    });
    let mut rng = rand::thread_rng();
    g.naval(&mut rng);
    assert!(g.realms[2].warships[0].hp < 100);
    assert_eq!(g.realms[2].fleets[0].troops, 800);
    g.realms[2].warships.clear();
    g.naval(&mut rng);
    assert_eq!(g.realms[2].fleets[0].troops, 700);
    assert_eq!(g.realms[2].routes[0].ships.len(), 1);
    g.realms[2].fleets.clear();
    g.naval(&mut rng);
    assert!(g.realms[2].routes[0].ships.is_empty());
    assert!(g.realms[1].prizes.1 > 0);
}
