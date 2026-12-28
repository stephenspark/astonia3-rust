use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;

use astonia_proto::{CL_CONTAINER_FAST, CL_LOOK_CHAR, CL_MOVE, MF_MOVEBLOCK, WorldRates};

use super::*;
use crate::db::{CharacterRecord, SqliteStore, Store};
use crate::map::WorldMap;
use crate::quests::QuestCatalog;
use crate::session::{ClientSession, OpenContainer};
use crate::templates::{CharTemplate, TemplateCatalog};
use crate::world::World;
use crate::zones::ZoneManager;

fn make_test_session(ch: CharacterRecord) -> (ClientSession, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let peer = TcpStream::connect(addr).expect("connect loopback");
    let (server_side, _) = listener.accept().expect("accept loopback");
    let mut sess = ClientSession::new(server_side, IpAddr::V4(Ipv4Addr::LOCALHOST), 512, 1024)
        .expect("new session");
    sess.logged_in = true;
    sess.char_rec = Some(ch);
    (sess, peer)
}

#[test]
fn merchant_behind_unpathable_counter_opens_and_trades_within_range() {
    let mut map = WorldMap::empty(32, 32);
    // Seal the trader completely inside a 3x3 counter enclosure at (12, 10) so no path to dist <= 1 exists.
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let x = (12 + dx) as usize;
            let y = (10 + dy) as usize;
            map.tiles[x + y * 32].flags |= MF_MOVEBLOCK;
        }
    }
    let mut tpl = TemplateCatalog::default();
    tpl.items.insert(
        "healing_potion1".into(),
        crate::templates::ItemTemplate {
            key: "healing_potion1".into(),
            name: "Healing Potion".into(),
            sprite: 10292,
            value: 100,
            flags: astonia_proto::IF_TAKE | astonia_proto::IF_USE,
            ..crate::templates::ItemTemplate::default()
        },
    );
    let mut world = World::from_map_and_templates(map, tpl);
    let trader_tpl = CharTemplate {
        key: "counter_trader".into(),
        name: "Counter Trader".into(),
        driver: 72,
        ..CharTemplate::default()
    };
    let tcn = world.spawn_npc_from_template(&trader_tpl, 12, 10);
    assert!(world.npc_by_cn(tcn).is_some_and(|n| n.is_merchant && !n.wares.is_empty()));

    let mut zones = ZoneManager::empty_for_test();
    zones.insert_test_zone(1, world);

    let store = SqliteStore::open_in_memory().expect("in-memory sqlite");
    let mut raw_pw = [0u8; 6];
    getrandom::fill(&mut raw_pw).expect("OS CSPRNG unavailable");
    let test_pw: String = raw_pw.iter().map(|b| format!("{b:02x}")).collect();
    store.create_character("Buyer", &test_pw, "buyer@test.local", 1, false).expect("create char");
    let (_, mut ch) = store.authenticate("Buyer", &test_pw).expect("auth").expect("some char");
    ch.area_id = 1;
    ch.x = 12;
    ch.y = 13; // Distance 3 across the solid counter.
    ch.gold = 100_000;
    let (mut sess, _peer) = make_test_session(ch);

    let mut rates = WorldRates::default();
    let mut quests = QuestCatalog::default();
    let quest_dir = PathBuf::new();
    let mut broadcasts = Vec::new();
    let mut social = Vec::new();

    // Right-click (CL_LOOK_CHAR) opens the shop immediately without needing adjacency.
    sess.inbuf.push(CL_LOOK_CHAR);
    sess.inbuf.extend_from_slice(&tcn.to_le_bytes());
    consume_client_commands(
        &mut sess,
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        10,
        &[],
        &mut broadcasts,
        &mut social,
    );
    step_player_intent(&mut sess, &mut zones, &store, &quests, &rates, 10, &mut social);
    assert_eq!(sess.container, OpenContainer::Merchant(tcn));

    // Staying at distance 3 keeps the shop open and allows fast-buying slot 0.
    sess.inbuf.push(CL_CONTAINER_FAST);
    sess.inbuf.push(0);
    consume_client_commands(
        &mut sess,
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        11,
        &[],
        &mut broadcasts,
        &mut social,
    );
    step_player_intent(&mut sess, &mut zones, &store, &quests, &rates, 11, &mut social);
    assert_eq!(sess.container, OpenContainer::Merchant(tcn));
    assert!(
        sess.char_rec.as_ref().unwrap().gold < 100_000,
        "player should be able to buy across an unpathable counter"
    );

    // Close and verify plain left-click (CL_MOVE onto merchant's tile) also opens the shop at distance 5.
    sess.close_container();
    sess.char_rec.as_mut().unwrap().y = 15; // Distance 5 (still <= MERCHANT_INTERACT_RANGE)
    sess.inbuf.push(CL_MOVE);
    sess.inbuf.extend_from_slice(&12u16.to_le_bytes());
    sess.inbuf.extend_from_slice(&10u16.to_le_bytes());
    consume_client_commands(
        &mut sess,
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        12,
        &[],
        &mut broadcasts,
        &mut social,
    );
    step_player_intent(&mut sess, &mut zones, &store, &quests, &rates, 12, &mut social);
    assert_eq!(sess.container, OpenContainer::Merchant(tcn));

    // Moving beyond MERCHANT_INTERACT_RANGE (> 6) closes the shop automatically.
    sess.char_rec.as_mut().unwrap().y = 17; // Distance 7
    step_player_intent(&mut sess, &mut zones, &store, &quests, &rates, 13, &mut social);
    assert_eq!(sess.container, OpenContainer::None);
}
