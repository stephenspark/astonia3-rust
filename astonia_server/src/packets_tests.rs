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

#[test]
fn qa_commands_flag_gates_time_tp_and_zone_for_qa_accounts_only() {
    use crate::commands::handle_command;
    use crate::session::{effective_world_time_u32, set_world_time_override};

    let store = SqliteStore::open_in_memory().expect("in-memory sqlite");
    let mut raw_pw = [0u8; 6];
    getrandom::fill(&mut raw_pw).expect("OS CSPRNG unavailable");
    let qa_pw: String = raw_pw.iter().map(|b| format!("{b:02x}")).collect();
    getrandom::fill(&mut raw_pw).expect("OS CSPRNG unavailable");
    let mage_pw: String = raw_pw.iter().map(|b| format!("{b:02x}")).collect();
    getrandom::fill(&mut raw_pw).expect("OS CSPRNG unavailable");
    let player_pw: String = raw_pw.iter().map(|b| format!("{b:02x}")).collect();

    store.seed_qa_accounts(&qa_pw, &mage_pw).expect("seed qa");
    store
        .create_character("RegularHero", &player_pw, "hero@test.local", 1, false)
        .expect("create regular");

    let (_, mut qa_ch) = store.authenticate("QATest", &qa_pw).unwrap().unwrap();
    qa_ch.area_id = 1;
    qa_ch.x = 12;
    qa_ch.y = 12;
    let (_, mut reg_ch) = store.authenticate("RegularHero", &player_pw).unwrap().unwrap();
    reg_ch.area_id = 1;
    reg_ch.x = 12;
    reg_ch.y = 12;

    let mut zones = ZoneManager::empty_for_test();
    zones.insert_test_zone(
        1,
        World::from_map_and_templates(WorldMap::empty(32, 32), TemplateCatalog::default()),
    );
    let mut rates = WorldRates::default();
    let mut quests = QuestCatalog::default();
    let quest_dir = PathBuf::new();
    let mut social = Vec::new();

    // Default (qa_commands = false): QATest cannot use /time or /tp
    let (mut qa_sess, _p1) = make_test_session(qa_ch);
    assert!(!qa_sess.can_use_qa_commands());
    set_world_time_override(None);
    handle_command(
        &mut qa_sess,
        "/time night",
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        &[],
        &mut social,
    );
    assert!(social.is_empty(), "QATest must be rejected when --qa-commands is OFF");

    // Regular players remain rejected even when qa_commands = true
    let (mut reg_sess, _p2) = make_test_session(reg_ch);
    reg_sess.qa_commands = true;
    assert!(!reg_sess.can_use_qa_commands());
    handle_command(
        &mut reg_sess,
        "/time night",
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        &[],
        &mut social,
    );
    assert!(
        social.is_empty(),
        "regular players must remain rejected even when --qa-commands is ON"
    );

    // With qa_commands = true, QATest can use /time and /tp (but NOT /givegold)
    qa_sess.qa_commands = true;
    assert!(qa_sess.can_use_qa_commands());
    handle_command(
        &mut qa_sess,
        "/time night",
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        &[],
        &mut social,
    );
    assert_eq!(World::outdoor_night_dim(effective_world_time_u32()), 3);
    assert_eq!(social.len(), 1);

    handle_command(
        &mut qa_sess,
        "/time day",
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        &[],
        &mut social,
    );
    assert_eq!(World::outdoor_night_dim(effective_world_time_u32()), 0);

    handle_command(
        &mut qa_sess,
        "/tp 20 22",
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        &[],
        &mut social,
    );
    assert_eq!(qa_sess.char_rec.as_ref().unwrap().x, 20);
    assert_eq!(qa_sess.char_rec.as_ref().unwrap().y, 22);

    let gold_before = qa_sess.char_rec.as_ref().unwrap().gold;
    handle_command(
        &mut qa_sess,
        "/givegold 99999",
        &store,
        &mut zones,
        &mut rates,
        &mut quests,
        &quest_dir,
        &[],
        &mut social,
    );
    assert_eq!(
        qa_sess.char_rec.as_ref().unwrap().gold,
        gold_before,
        "/givegold must stay admin-only"
    );

    // Clean up global override for any parallel tests
    set_world_time_override(None);
}
