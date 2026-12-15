use super::*;
use deflorta_common::worker::runtime;

mod discord;
mod frame_events;
mod notifications;

#[test]
#[ignore = "Requires a native GPU adapter"]
fn cleanup_deadlines_stop_for_empty_and_retained_scenes_and_resume_for_preloads() {
    const CHILD: &str = "DEFLORTA_CLEANUP_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let directory =
            std::env::temp_dir().join(format!("deflorta-cleanup-test-{}", std::process::id()));
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "engine::tests::cleanup_deadlines_stop_for_empty_and_retained_scenes_and_resume_for_preloads", "--ignored"])
            .env(CHILD, "1")
            .env("XDG_DATA_HOME", &directory)
            .status().unwrap();
        let _ = std::fs::remove_dir_all(directory);
        assert!(status.success());
        return;
    }
    let files = crate::GameFiles::open(&crate::workspace_dir().join("game")).unwrap();
    let host = ScriptHost::new(files.clone()).unwrap();
    let ui = Ui::new(crate::ui::text::TextSystem::new(&files));
    let mut engine = Engine::new(host, Assets::new(files), ui, None);
    let mut renderer = runtime().block_on(Renderer::offscreen(32, 32)).unwrap();
    let now = Instant::now();
    assert_eq!(engine.next_resource_cleanup(), None);
    engine.collect_unused_resources(&mut renderer, now);
    assert_eq!(engine.next_resource_cleanup(), None);
    engine.assets.request("missing.png");
    engine.ui.commit(
        NodeDesc {
            t: Some(crate::ui::desc::NodeKind::Image),
            src: Some("missing.png".into()),
            ..Default::default()
        },
        true,
        &HashMap::new(),
        &engine.assets,
        now,
    );
    engine.collect_unused_resources(&mut renderer, now);
    assert_eq!(engine.next_resource_cleanup(), None);
    engine.ui.commit(
        NodeDesc::default(),
        true,
        &HashMap::new(),
        &engine.assets,
        now,
    );
    engine.collect_unused_resources(&mut renderer, now);
    assert_eq!(
        engine.next_resource_cleanup(),
        Some(now + crate::assets::ASSET_IDLE_LIMIT)
    );
    engine.collect_unused_resources(&mut renderer, now + crate::assets::ASSET_IDLE_LIMIT);
    assert_eq!(engine.next_resource_cleanup(), None);

    // Upload a real texture, then remove its CPU cache so only the renderer's
    // deadline can wake the idle scene.
    let source = "images/masks/clouds.png";
    engine.assets.request(source);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !engine.assets.is_settled(source) {
        assert!(Instant::now() < deadline, "image decoding timed out");
        engine.assets.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    let now = Instant::now();
    engine.ui.commit(
        NodeDesc {
            t: Some(crate::ui::desc::NodeKind::Image),
            src: Some(source.into()),
            ..Default::default()
        },
        true,
        &HashMap::new(),
        &engine.assets,
        now,
    );
    let items = engine.ui.draw(&mut engine.assets, now);
    renderer
        .render(
            items,
            &mut engine.ui,
            &mut engine.assets,
            Color::WHITE,
            #[cfg(feature = "dev-console")]
            None,
        )
        .unwrap();
    let now = Instant::now();
    engine.collect_unused_resources(&mut renderer, now);
    assert_eq!(engine.next_resource_cleanup(), None);
    engine.assets.forget(source);
    engine.ui.commit(
        NodeDesc::default(),
        true,
        &HashMap::new(),
        &engine.assets,
        now,
    );
    engine.collect_unused_resources(&mut renderer, now);
    assert_eq!(
        engine.next_resource_cleanup(),
        Some(now + crate::assets::ASSET_IDLE_LIMIT)
    );
    engine.collect_unused_resources(&mut renderer, now + crate::assets::ASSET_IDLE_LIMIT);
    assert_eq!(engine.next_resource_cleanup(), None);
}

fn key(engine: &mut Engine, name: &str) {
    engine.key(name, true, false, &KeyModifiers::default());
}

fn state(engine: &mut Engine) -> serde_json::Value {
    key(engine, "state");
    serde_json::from_str(&engine.config().title).unwrap()
}

fn frame(engine: &mut Engine) {
    let now = Instant::now();
    engine.frame(now);
    engine.after_frame(now);
}

fn fire_all(engine: &mut Engine) {
    for (due, _) in &mut engine.timers {
        *due = Instant::now();
    }
    engine.fire_timers();
}

#[test]
fn instant_dialogue_and_shutdown_persistence_regressions() {
    let name = "engine::tests::instant_dialogue_and_shutdown_persistence_regressions";
    if std::env::var_os("DEFLORTA_ENGINE_TEST_CHILD").is_none() {
        let temp = std::env::temp_dir().join(format!("deflorta-engine-{}", std::process::id()));
        for mode in ["request", "close"] {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name])
                .env("DEFLORTA_ENGINE_TEST_CHILD", mode)
                .env("XDG_DATA_HOME", temp.join(mode))
                .status()
                .unwrap();
            assert!(status.success());
        }
        let _ = std::fs::remove_dir_all(temp);
        return;
    }
    let files =
        crate::GameFiles::open(&crate::workspace_dir().join("tests/runtime-regressions")).unwrap();
    let mut host = ScriptHost::new(files.clone()).unwrap();
    ScriptHost::set_data_dir(crate::data_dir().join("deflorta/runtime-regressions"));
    host.run_main().unwrap();
    let ui = Ui::new(crate::ui::text::TextSystem::new(&files));
    let mut engine = Engine::new(host, Assets::new(files), ui, None);
    engine.boot();
    engine.take_requests();

    check_loading_deadlines(&mut engine);
    check_instant_dialogue(&mut engine);
    check_shutdown_persistence(&mut engine);
}

fn check_loading_deadlines(engine: &mut Engine) {
    assert!(engine.next_loading_deadline().is_none());
    let since = Instant::now();
    engine.pending = Some(PendingTree {
        tree: NodeDesc {
            t: Some(crate::ui::desc::NodeKind::Image),
            src: Some("not-requested.png".into()),
            ..NodeDesc::default()
        },
        generation: 0,
        instant: true,
        exits: HashMap::new(),
        since,
    });
    assert_eq!(
        engine.next_loading_deadline(),
        Some(since + IMAGE_WAIT_LIMIT)
    );
    engine.try_commit();
    assert!(engine.pending.is_some());
    engine.pending.as_mut().unwrap().since = since.checked_sub(IMAGE_WAIT_LIMIT).unwrap();
    engine.poll();
    assert!(
        engine.pending.is_none(),
        "a stalled decoder must not hold the tree indefinitely"
    );
    engine.capture = Some(CaptureTiming::Settling(since));
    assert_eq!(engine.next_loading_deadline(), Some(since + SETTLE_LIMIT));
    engine.poll();
    assert!(engine.capture == Some(CaptureTiming::Now));
    engine.set_thumbnail(None);
    assert!(engine.next_loading_deadline().is_none());
    engine.take_requests();
}

fn check_instant_dialogue(engine: &mut Engine) {
    key(engine, "noWait");
    frame(engine);
    engine.fire_timers();
    assert_eq!(state(engine)["finished"], true);
    frame(engine);
    engine.fire_timers();
    assert_eq!(state(engine)["repeated"], true);

    key(engine, "translatedNoWait");
    frame(engine);
    assert_eq!(engine.timers, [] as [(Instant, u64); 0]);
    key(engine, "uk");
    engine.fire_timers();
    assert_eq!(state(engine)["finished"], true);
    key(engine, "translatedNoWait");
    frame(engine);
    assert_eq!(engine.timers.len(), 1);
    key(engine, "source");
    engine.fire_timers();
    assert_eq!(state(engine)["finished"], false);
    assert_eq!(engine.timers, [] as [(Instant, u64); 0]);

    key(engine, "repeated");
    key(engine, "auto");
    frame(engine);
    assert_eq!(engine.timers.len(), 1);
    key(engine, "save");
    fire_all(engine);
    assert_eq!(state(engine)["first"], true);
    frame(engine);
    assert_eq!(
        engine.timers.len(),
        1,
        "identical consecutive dialogue must complete again"
    );
    fire_all(engine);
    assert_eq!(state(engine)["second"], true);
    key(engine, "load");
    frame(engine);
    assert_eq!(
        engine.timers.len(),
        1,
        "an instant restored checkpoint must emit revealed"
    );
    fire_all(engine);
    assert_eq!(state(engine)["first"], true);
}

fn check_shutdown_persistence(engine: &mut Engine) {
    key(engine, "stop-auto");
    key(engine, "start");
    if std::env::var("DEFLORTA_ENGINE_TEST_CHILD").unwrap() == "close" {
        key(engine, "prepare-quit");
        engine.quit();
    } else {
        key(engine, "quit-test");
    }
    let requests = engine.take_requests();
    assert!(requests.quit && requests.capture);
    ScriptHost::flush_storage().unwrap();
    let data = &engine.data_dir;
    let read = |name| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(data.join(name)).unwrap()).unwrap()
    };
    assert_eq!(read("persistent.json")["changed"], "saved on quit");
    assert_eq!(read("quit-count.json"), 1);
    let save = read("save-auto-1.json");
    assert_eq!(save["root"]["label"], "start");
    assert_eq!(save["target"], 0);
    assert!(!read("seen.json").as_object().unwrap().is_empty());
    engine.set_thumbnail(Some(image::RgbaImage::new(1280, 720)));
    ScriptHost::flush_storage().unwrap();
    assert!(engine.data_dir.join("thumb-auto-1.png").is_file());
    engine.quit();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(engine.data_dir.join("quit-count.json")).unwrap(),
        )
        .unwrap(),
        1
    );
}

#[test]
fn storage_cache_and_background_failures_reach_the_runtime() {
    let name = "engine::tests::storage_cache_and_background_failures_reach_the_runtime";
    if std::env::var_os("DEFLORTA_STORAGE_TEST_CHILD").is_none() {
        let temp =
            std::env::temp_dir().join(format!("deflorta-storage-runtime-{}", std::process::id()));
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("DEFLORTA_STORAGE_TEST_CHILD", "1")
            .env("XDG_DATA_HOME", &temp)
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(temp);
        assert!(status.success());
        return;
    }
    let directory = crate::data_dir().join("deflorta/storage-worker");
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("value.json");
    std::fs::write(&path, r#"{"version":"old"}"#).unwrap();
    let files =
        crate::GameFiles::open(&crate::workspace_dir().join("tests/storage-worker")).unwrap();
    let mut host = ScriptHost::new(files.clone()).unwrap();
    host.run_main().unwrap();
    let ui = Ui::new(crate::ui::text::TextSystem::new(&files));
    let mut engine = Engine::new(host, Assets::new(files), ui, None);
    engine.boot();
    let snapshot = |engine: &Engine| {
        serde_json::from_str::<serde_json::Value>(&engine.config().title).unwrap()
    };
    assert_eq!(snapshot(&engine)["value"]["version"], "old");
    assert!(snapshot(&engine).get("error").is_none());
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    key(&mut engine, "write");
    assert_eq!(snapshot(&engine)["value"]["version"], "new");
    ScriptHost::flush_storage().unwrap();
    engine.poll();
    let result = snapshot(&engine);
    assert_eq!(result["value"]["version"], "old");
    assert!(result["error"].as_str().unwrap().contains("value.json"));
    assert!(!directory.join("transient.json").exists());
    std::fs::remove_dir(&path).unwrap();
    key(&mut engine, "write");
    engine.flush_storage();
    assert_eq!(snapshot(&engine)["value"]["version"], "new");
    let persisted: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(persisted["version"], "new");
}

fn write_scene_reset_fixture(dir: &std::path::Path) {
    std::fs::create_dir_all(dir.join("images")).unwrap();
    std::fs::copy(
        crate::workspace_dir().join("game/images/masks/clouds.png"),
        dir.join("images/room.png"),
    )
    .unwrap();
    std::fs::write(
        dir.join("main.js"),
        r#"
        import { configure, endGame, label, newGame, on, say, scene, setTimer, showScreen } from "deflorta";
        configure({ id: "scene-reset-test", title: "Scene Reset", textSpeed: 0, autosave: false });
        label("start", async () => {
          scene("room");
          await say("In the room.");
        });
        on("key", (event) => {
          if (!event.down) return;
          if (event.key === "n") { newGame(); return true; }
          if (event.key === "p") {
            showScreen("game_menu", { page: "main" });
            setTimer(0, () => endGame());
            return true;
          }
        });
        "#,
    )
    .unwrap();
}

#[test]
fn background_reset_scene_and_end_game_layout_from_ending_and_pause_menu() {
    let name =
        "engine::tests::background_reset_scene_and_end_game_layout_from_ending_and_pause_menu";
    if std::env::var_os("DEFLORTA_SCENE_RESET_TEST_CHILD").is_none() {
        let temp =
            std::env::temp_dir().join(format!("deflorta-scene-reset-{}", std::process::id()));
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("DEFLORTA_SCENE_RESET_TEST_CHILD", "1")
            .env("XDG_DATA_HOME", &temp)
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(temp);
        assert!(status.success());
        return;
    }
    let game = tempfile::tempdir().unwrap();
    write_scene_reset_fixture(game.path());
    let files = crate::GameFiles::open(game.path()).unwrap();
    let mut host = ScriptHost::new(files.clone()).unwrap();
    host.run_main().unwrap();
    let ui = Ui::new(crate::ui::text::TextSystem::new(&files));
    let mut engine = Engine::new(host, Assets::new(files), ui, None);
    engine.resize(1280, 720);
    engine.boot();
    frame(&mut engine);

    // Route 1: background -> ending -> endGame() -> resetScene() -> layout.
    key(&mut engine, "n");
    let deadline = Instant::now() + Duration::from_secs(5);
    while engine.is_loading() && Instant::now() < deadline {
        engine.poll();
        std::thread::sleep(Duration::from_millis(2));
    }
    frame(&mut engine);
    assert!(
        engine
            .runtime_state()
            .unwrap()
            .screens
            .iter()
            .any(|s| s == "say")
    );
    key(&mut engine, " ");
    frame(&mut engine);
    assert!(
        engine
            .runtime_state()
            .unwrap()
            .screens
            .iter()
            .any(|s| s == "main_menu")
    );

    // Route 2: background -> pause menu -> endGame() -> resetScene() -> layout.
    key(&mut engine, "n");
    while engine.is_loading() && Instant::now() < deadline {
        engine.poll();
        std::thread::sleep(Duration::from_millis(2));
    }
    frame(&mut engine);
    key(&mut engine, "p");
    frame(&mut engine);
    assert!(
        engine
            .runtime_state()
            .unwrap()
            .screens
            .iter()
            .any(|s| s == "game_menu")
    );
    fire_all(&mut engine);
    frame(&mut engine);
    assert!(
        engine
            .runtime_state()
            .unwrap()
            .screens
            .iter()
            .any(|s| s == "main_menu")
    );
}

#[test]
fn bottom_anchored_layered_sprites_keep_their_natural_size() {
    let name = "engine::tests::bottom_anchored_layered_sprites_keep_their_natural_size";
    if std::env::var_os("DEFLORTA_LAYERED_TEST_CHILD").is_none() {
        let temp = std::env::temp_dir().join(format!("deflorta-layered-{}", std::process::id()));
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("DEFLORTA_LAYERED_TEST_CHILD", "1")
            .env("XDG_DATA_HOME", &temp)
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(temp);
        assert!(status.success());
        return;
    }
    let game = tempfile::tempdir().unwrap();
    let sprite = game.path().join("images/eileen");
    std::fs::create_dir_all(&sprite).unwrap();
    for layer in ["base", "happy"] {
        std::fs::copy(
            crate::workspace_dir().join(format!("game/images/eileen/{layer}.png")),
            sprite.join(format!("{layer}.png")),
        )
        .unwrap();
    }
    std::fs::write(
        game.path().join("main.js"),
        r#"
        import { configure, label, layeredImage, newGame, on, say, show } from "deflorta";
        configure({ id: "layered-test", title: "Layered", textSpeed: 0, autosave: false });
        layeredImage("eileen", [
          { src: "images/eileen/base.png" },
          { group: "face", options: { happy: "images/eileen/happy.png" }, default: "happy" },
        ]);
        label("start", async () => {
          show("eileen");
          await say("Hello.");
        });
        on("key", (event) => {
          if (event.down && event.key === "n") { newGame(); return true; }
        });
        "#,
    )
    .unwrap();
    let files = crate::GameFiles::open(game.path()).unwrap();
    let mut host = ScriptHost::new(files.clone()).unwrap();
    host.run_main().unwrap();
    let ui = Ui::new(crate::ui::text::TextSystem::new(&files));
    let mut engine = Engine::new(host, Assets::new(files), ui, None);
    engine.resize(1280, 720);
    engine.boot();
    frame(&mut engine);
    key(&mut engine, "n");
    let deadline = Instant::now() + Duration::from_secs(5);
    while engine.is_loading() && Instant::now() < deadline {
        engine.poll();
        std::thread::sleep(Duration::from_millis(2));
    }
    frame(&mut engine);

    let (iw, ih) = engine.assets.image_size("images/eileen/base.png").unwrap();
    let items = engine.ui.draw(&mut engine.assets, Instant::now());
    let layers: Vec<_> = items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Quad(q) => q
                .image
                .as_ref()
                .filter(|image| image.src.starts_with("images/eileen/"))
                .map(|_| q.rect),
            DrawItem::Text(_) => None,
        })
        .collect();
    assert_eq!(layers.len(), 2, "both layers must be drawn");
    for rect in layers {
        // Centered and standing on the bottom edge at the image's natural size.
        assert_eq!((rect.w, rect.h), (iw.as_(), ih.as_()));
        assert_eq!((rect.x + rect.w / 2.0, rect.y + rect.h), (640.0, 720.0));
    }
}

fn write_inspect_fixture(dir: &std::path::Path) {
    std::fs::write(
        dir.join("main.js"),
        r#"
        import {
          character, configure, defaults, label, menu, newGame, nvlNarrator,
          on, say, setLanguage, store, translations,
        } from "deflorta";
        configure({ id: "inspect-test", title: "Inspect", textSpeed: 0, autosave: false });
        defaults({ ending: null, flags: { visited: false } });
        translations("fr", {
          "Eileen": "Éline",
          "Open the {b}door{/b}": "Ouvrir la {b}porte{/b}",
        });
        const eileen = character("Eileen");
        label("start", async () => {
          await eileen("Hello {b}world{/b}!");
          const branch = await menu([
            { label: "Open the {b}door{/b}", action: "door" },
            { label: "Stay here", action: "stay" },
          ]);
          store.ending = branch;
          store.flags.visited = true;
          await say("Narration line.");
          await nvlNarrator("NVL line.");
          const next = await menu([
            { label: "Finish", action: "done" },
          ], { nvl: true });
          store.afterNvl = next;
          await say("All done.");
        });
        on("key", (event) => {
          if (!event.down) return;
          if (event.key === "n") { newGame(); return true; }
          if (event.key === "f") { setLanguage("fr"); return true; }
        });
        "#,
    )
    .unwrap();
}

#[test]
fn runtime_state_and_semantic_choice_selection() {
    let name = "engine::tests::runtime_state_and_semantic_choice_selection";
    if std::env::var_os("DEFLORTA_INSPECT_TEST_CHILD").is_none() {
        let temp = std::env::temp_dir().join(format!("deflorta-inspect-{}", std::process::id()));
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("DEFLORTA_INSPECT_TEST_CHILD", "1")
            .env("XDG_DATA_HOME", &temp)
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(temp);
        assert!(status.success());
        return;
    }
    let game = tempfile::tempdir().unwrap();
    write_inspect_fixture(game.path());
    let files = crate::GameFiles::open(game.path()).unwrap();
    let mut host = ScriptHost::new(files.clone()).unwrap();
    host.run_main().unwrap();
    let ui = Ui::new(crate::ui::text::TextSystem::new(&files));
    let mut engine = Engine::new(host, Assets::new(files), ui, None);
    engine.boot();
    frame(&mut engine);

    let initial = engine.runtime_state().unwrap();
    assert!(initial.screens.iter().any(|s| s == "main_menu"));
    assert!(initial.dialogue.is_none());
    assert!(initial.choices.is_empty());

    key(&mut engine, "f");
    key(&mut engine, "n");
    frame(&mut engine);
    let state = engine.runtime_state().unwrap();
    let dialogue = state.dialogue.as_ref().unwrap();
    assert_eq!(dialogue.speaker.as_deref(), Some("Éline"));
    assert_eq!(dialogue.source_speaker.as_deref(), Some("Eileen"));
    assert_eq!(dialogue.text, "Hello world!");

    key(&mut engine, " ");
    frame(&mut engine);
    let state = engine.runtime_state().unwrap();
    assert!(state.screens.iter().any(|s| s == "choice"));
    assert_eq!(state.choices.len(), 2);
    assert!(state.choices[0].matches("Ouvrir la porte"));
    assert!(state.choices[0].matches("Open the door"));

    // A modal pause menu blocks choice visibility and selection.
    key(&mut engine, "Escape");
    frame(&mut engine);
    assert!(engine.runtime_state().unwrap().choices.is_empty());
    assert!(!engine.choose("Open the door").unwrap());
    key(&mut engine, "Escape");
    frame(&mut engine);

    assert!(engine.choose("Open the door").unwrap());
    frame(&mut engine);
    let state = engine.runtime_state().unwrap();
    assert_eq!(state.store["ending"], "door");
    assert_eq!(state.store["flags"]["visited"], true);
    let dialogue = state.dialogue.as_ref().unwrap();
    assert!(dialogue.speaker.is_none());
    assert_eq!(dialogue.text, "Narration line.");

    // Advance into NVL dialogue and NVL menu choice selection.
    key(&mut engine, " ");
    frame(&mut engine);
    assert_eq!(
        engine.runtime_state().unwrap().dialogue.unwrap().text,
        "NVL line."
    );
    key(&mut engine, " ");
    frame(&mut engine);
    assert!(engine.choose("Finish").unwrap());
    frame(&mut engine);
    let state = engine.runtime_state().unwrap();
    assert_eq!(state.store["afterNvl"], "done");
    assert_eq!(state.dialogue.unwrap().text, "All done.");
}
