use super::*;
use deflorta_common::desc::NodeDesc;

#[test]
fn discord_commands_validate_inputs_and_configuration_changes_are_atomic() {
    const CHILD: &str = "DEFLORTA_DISCORD_BRIDGE_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "script::tests::discord_commands_validate_inputs_and_configuration_changes_are_atomic"])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("main.js"),
        r#"
        import { configure, config, discord, native } from "deflorta";
        configure({ title: "Before", discord: { applicationId: "1234567890123456789" } });
        let rejected = 0;
        const reject = fn => { try { fn(); } catch { rejected++; } };
        reject(() => configure({ title: "Invalid", discord: { applicationId: 123 } }));
        reject(() => configure({ discord: { applicationId: "0" } }));
        reject(() => discord.setActivity({ details: "x" }));
        reject(() => discord.setActivity({ state: "é".repeat(65) }));
        reject(() => discord.setActivity({ smallImage: "" }));
        reject(() => discord.setActivity({ startTimestamp: 1.5 }));
        reject(() => discord.setActivity([]));
        reject(() => configure({ discord: NaN }));
        discord.setActivity({ details: "Reading", state: "Chapter one",
            largeImage: "cover", largeText: "Cover art", startTimestamp: 123 });
        discord.clearActivity();
        discord.setActivity({});
        native.audio.voice(JSON.stringify({ rejected, title: config.title,
            applicationId: config.discord.applicationId, frozen: Object.isFrozen(discord) }));
        configure({ discord: null });
    "#,
    )
    .unwrap();
    let files = GameFiles::open(directory.path()).unwrap();
    let mut host = ScriptHost::new(files).unwrap();
    host.run_main().unwrap();
    let commands = ScriptHost::take_commands();
    let activities: Vec<_> = commands
        .iter()
        .filter_map(|command| match command {
            Command::DiscordActivity(activity) => Some(activity),
            _ => None,
        })
        .collect();
    assert_eq!(activities.len(), 3);
    let activity = activities[0].as_ref().unwrap();
    assert_eq!(activity.details.as_deref(), Some("Reading"));
    assert_eq!(activity.start_timestamp, Some(123));
    assert!(activities[1].is_none());
    assert_eq!(
        activities[2],
        &Some(deflorta_common::discord::DiscordActivity::default())
    );
    let state = commands
        .iter()
        .find_map(|command| match command {
            Command::Voice { file: Some(text) } => {
                Some(serde_json::from_str::<serde_json::Value>(text).unwrap())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(state["rejected"], 8);
    assert_eq!(state["title"], "Before");
    assert_eq!(state["applicationId"], "1234567890123456789");
    assert_eq!(state["frozen"], true);
    let configs: Vec<_> = commands
        .iter()
        .filter_map(|command| match command {
            Command::Configure(config) => Some(config),
            _ => None,
        })
        .collect();
    assert_eq!(configs.len(), 3);
    assert!(configs.last().unwrap().discord.is_none());
}

fn compiled_fixture(name: &str) -> (tempfile::TempDir, GameFiles) {
    let root = crate::workspace_dir().join("tests").join(name);
    let scripts = tempfile::tempdir().unwrap();
    let source = std::fs::read_to_string(root.join("main.js")).unwrap();
    let compiled = deflorta_script_build::compile_jsx("main.js", &source).unwrap();
    std::fs::write(scripts.path().join("main.js"), compiled.as_bytes()).unwrap();
    let files = GameFiles::with_scripts(&root, scripts.path()).unwrap();
    (scripts, files)
}

fn runtime_key(host: &mut ScriptHost, key: &str) -> Vec<Command> {
    host.dispatch(&Event::Key {
        key,
        down: true,
        repeat: false,
        ctrl: false,
        shift: false,
        alt: false,
        revealing: false,
    })
    .unwrap();
    ScriptHost::take_commands()
}

fn runtime_state(host: &mut ScriptHost) -> serde_json::Value {
    runtime_key(host, "state")
        .into_iter()
        .find_map(|command| match command {
            Command::Voice { file: Some(text) } => Some(serde_json::from_str(&text).unwrap()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn gamepad_bindings_preserve_native_navigation_and_release_held_skip_in_modals() {
    const CHILD: &str = "DEFLORTA_GAMEPAD_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "script::tests::gamepad_bindings_preserve_native_navigation_and_release_held_skip_in_modals"])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("main.js"), r#"
        import { configure, label, say, newGame, on, keymap, isSkipping, screen,
                 showScreen, hideScreen, View } from "deflorta";
        import { native } from "deflorta/core";
        configure({ id: "gamepad-test", textSpeed: 0, autosave: false });
        label("start", async () => { await say("first"); await say("second"); await say("third"); });
        screen("probe", () => View(), { modal: true, keys: {
            Escape: () => hideScreen("probe"),
            GamepadWest: () => native.audio.voice("screen-specific"),
        } });
        on("key", event => {
            if (!event.down) return;
            if (event.key === "start") newGame("start");
            if (event.key === "modal") showScreen("probe");
            if (event.key === "rebind") keymap.GamepadSouth = "focusRight";
            if (event.key === "state") native.audio.voice(JSON.stringify({ skipping: isSkipping() }));
        });
    "#).unwrap();
    let files = GameFiles::open(directory.path()).unwrap();
    let mut host = ScriptHost::new(files).unwrap();
    ScriptHost::set_data_dir(directory.path().join("data"));
    host.run_main().unwrap();
    host.dispatch(&Event::Boot).unwrap();
    drop(ScriptHost::take_commands());

    check_gamepad_navigation(&mut host);
    check_gamepad_skip_release(&mut host);
}

fn check_gamepad_navigation(host: &mut ScriptHost) {
    for (gamepad, expected) in [
        ("GamepadSouth", "Enter"),
        ("GamepadEast", "Escape"),
        ("GamepadStart", "Escape"),
        ("GamepadDPadUp", "ArrowUp"),
        ("GamepadLeftStickDown", "ArrowDown"),
    ] {
        let commands = runtime_key(host, gamepad);
        assert!(commands.iter().any(|command| matches!(command,
            Command::UiKey { key, down: true, repeat: false } if key == expected)));
    }
    drop(runtime_key(host, "rebind"));
    assert!(
        runtime_key(host, "GamepadSouth")
            .iter()
            .any(|command| matches!(command,
        Command::UiKey { key, down: true, .. } if key == "ArrowRight"))
    );
}

fn check_gamepad_skip_release(host: &mut ScriptHost) {
    drop(runtime_key(host, "start"));
    drop(runtime_key(host, "GamepadRightTrigger2"));
    assert_eq!(runtime_state(host)["skipping"], true);
    drop(runtime_key(host, "modal"));
    assert!(
        runtime_key(host, "GamepadWest")
            .iter()
            .any(|command| matches!(command,
        Command::Voice { file: Some(file) } if file == "screen-specific"))
    );
    host.dispatch(&Event::Key {
        key: "GamepadRightTrigger2",
        down: false,
        repeat: false,
        ctrl: false,
        shift: false,
        alt: false,
        revealing: false,
    })
    .unwrap();
    drop(ScriptHost::take_commands());
    // Close the modal through the queued Escape path, then inspect skip state.
    assert!(
        runtime_key(host, "GamepadEast")
            .iter()
            .any(|command| matches!(command,
        Command::UiKey { key, .. } if key == "Escape"))
    );
    drop(runtime_key(host, "Escape"));
    assert_eq!(runtime_state(host)["skipping"], false);
    host.dispatch(&Event::Key {
        key: "GamepadDPadDown",
        down: true,
        repeat: true,
        ctrl: false,
        shift: false,
        alt: false,
        revealing: false,
    })
    .unwrap();
    assert!(
        ScriptHost::take_commands()
            .iter()
            .any(|command| matches!(command,
        Command::UiKey { key, down: true, repeat: true } if key == "ArrowDown"))
    );
}

fn scheduled_timer(commands: &[Command]) -> u64 {
    commands
        .iter()
        .find_map(|command| match command {
            Command::SetTimer { id, .. } => Some(*id),
            _ => None,
        })
        .expect("automatic progression must schedule a timer")
}

fn committed_tree(commands: &[Command]) -> &NodeDesc {
    commands
        .iter()
        .rev()
        .find_map(|command| match command {
            Command::Commit(commit) => Some(&commit.tree),
            _ => None,
        })
        .expect("expected a UI commit")
}

fn tree_text(tree: &NodeDesc) -> String {
    let mut text = tree.text.clone().unwrap_or_default();
    if let Some(spans) = &tree.spans {
        for span in spans {
            text.push_str(&span.text);
        }
    }
    for child in &tree.children {
        text.push_str(&tree_text(child));
    }
    text
}

fn keyed_node<'a>(tree: &'a NodeDesc, key: &str) -> Option<&'a NodeDesc> {
    if tree.key.as_deref() == Some(key) {
        return Some(tree);
    }
    tree.children
        .iter()
        .find_map(|child| keyed_node(child, key))
}

#[test]
fn story_lifecycle_timers_and_active_translations_regressions() {
    let name = "script::tests::story_lifecycle_timers_and_active_translations_regressions";
    if std::env::var_os("DEFLORTA_STORY_TEST_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("DEFLORTA_STORY_TEST_CHILD", "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let files = GameFiles::open(&crate::workspace_dir().join("tests/runtime-regressions")).unwrap();
    let mut host = ScriptHost::new(files).unwrap();
    let directory = std::env::temp_dir().join(format!("deflorta-story-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    ScriptHost::set_data_dir(directory.clone());
    host.run_main().unwrap();
    drop(ScriptHost::take_commands());
    host.dispatch(&Event::Boot).unwrap();
    drop(ScriptHost::take_commands());

    check_checkpoint_cancellation(&mut host);
    check_modal_progression(&mut host);
    check_active_translations(&mut host);
    check_speaker_interactions(&mut host);
    drop(host);
    std::fs::remove_dir_all(directory).unwrap();
}

fn check_checkpoint_cancellation(host: &mut ScriptHost) {
    for lifecycle in ["load", "start", "end", "rollback-test", "error-test"] {
        runtime_key(host, "stop-auto");
        runtime_key(host, "start");
        if lifecycle == "rollback-test" {
            runtime_key(host, "advance-test");
        }
        runtime_key(host, "save");
        runtime_key(host, "auto");
        host.dispatch(&Event::Revealed).unwrap();
        let timer = scheduled_timer(&ScriptHost::take_commands());
        runtime_key(host, "stop-auto");
        let commands = runtime_key(host, lifecycle);
        // Disabling Auto has already cleared the timer. Abandoning the
        // checkpoint must still stop its voice and discard the intent.
        assert!(
            commands
                .iter()
                .any(|c| matches!(c, Command::Voice { file: None })),
            "{lifecycle}"
        );
        let before = runtime_state(host);
        host.dispatch(&Event::Timer { id: timer }).unwrap();
        drop(ScriptHost::take_commands());
        assert_eq!(runtime_state(host), before, "stale timer after {lifecycle}");
    }
    runtime_key(host, "start");
    runtime_key(host, "auto");
    host.dispatch(&Event::Revealed).unwrap();
    let timer = scheduled_timer(&ScriptHost::take_commands());
    let commands = runtime_key(host, "start");
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, Command::ClearTimer { id } if *id == timer))
    );
    host.dispatch(&Event::Timer { id: timer }).unwrap();
    drop(ScriptHost::take_commands());
    assert_eq!(runtime_state(host)["line"], "first");
}

fn check_modal_progression(host: &mut ScriptHost) {
    for modal in ["game_menu", "history", "confirm"] {
        runtime_key(host, "start");
        runtime_key(host, "auto");
        host.dispatch(&Event::Revealed).unwrap();
        let timer = scheduled_timer(&ScriptHost::take_commands());
        let commands = runtime_key(host, modal);
        assert!(
            commands
                .iter()
                .any(|c| matches!(c, Command::ClearTimer { id } if *id == timer))
        );
        host.dispatch(&Event::Timer { id: timer }).unwrap();
        drop(ScriptHost::take_commands());
        let state = runtime_state(host);
        assert_eq!(state["line"], "first");
        assert_eq!(state["blocked"], true);
        let commands = runtime_key(host, &format!("close-{modal}"));
        let resumed = scheduled_timer(&commands);
        host.dispatch(&Event::Timer { id: resumed }).unwrap();
        drop(ScriptHost::take_commands());
        assert_eq!(runtime_state(host)["line"], "second");
    }
    runtime_key(host, "stop-auto");
    runtime_key(host, "start");
    let commands = runtime_key(host, "skip");
    let skip = scheduled_timer(&commands);
    let commands = runtime_key(host, "history");
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, Command::ClearTimer { id } if *id == skip))
    );
    host.dispatch(&Event::Timer { id: skip }).unwrap();
    drop(ScriptHost::take_commands());
    assert_eq!(runtime_state(host)["line"], "second");
    let commands = runtime_key(host, "close-history");
    let resumed = scheduled_timer(&commands);
    host.dispatch(&Event::Timer { id: resumed }).unwrap();
    drop(ScriptHost::take_commands());
    assert_eq!(runtime_state(host)["line"], "third");
    runtime_key(host, "stop-skip");
}

fn check_active_translations(host: &mut ScriptHost) {
    runtime_key(host, "translated");
    let commands = runtime_key(host, "uk");
    assert!(tree_text(committed_tree(&commands)).contains("Привіт"));
    runtime_key(host, "save");
    assert_eq!(runtime_state(host)["preview"], "Привіт");
    let commands = runtime_key(host, "source");
    assert!(tree_text(committed_tree(&commands)).contains("Hello"));
    runtime_key(host, "save");
    assert_eq!(runtime_state(host)["preview"], "Hello");

    runtime_key(host, "choices");
    let commands = runtime_key(host, "uk");
    let tree = committed_tree(&commands);
    let text = tree_text(tree);
    assert!(text.contains("Питання") && text.contains("Ліворуч"));
    assert!(!text.contains("Hidden"));
    assert!(keyed_node(tree, "choice-2").is_none());
    let choice = keyed_node(tree, "choice-0").unwrap().on_click.unwrap();
    host.dispatch(&Event::Click {
        handler: Some(choice),
        button: "left",
        revealing: false,
    })
    .unwrap();
    drop(ScriptHost::take_commands());
    assert_eq!(runtime_state(host)["choice"], "left");
    runtime_key(host, "save");
    runtime_key(host, "end");
    runtime_key(host, "load");
    assert_eq!(runtime_state(host)["choice"], "left");

    let commands = runtime_key(host, "choicesNoPrompt");
    let tree = committed_tree(&commands);
    assert!(tree_text(tree).contains("Ліворуч"));
    assert_eq!(runtime_state(host)["line"], serde_json::Value::Null);
    let choice = keyed_node(tree, "choice-0").unwrap().on_click.unwrap();
    host.dispatch(&Event::Click {
        handler: Some(choice),
        button: "left",
        revealing: false,
    })
    .unwrap();
    drop(ScriptHost::take_commands());
    assert_eq!(runtime_state(host)["choice"], false);

    runtime_key(host, "nvlChoices");
    runtime_key(host, "advance-test");
    runtime_key(host, "save");
    runtime_key(host, "end");
    let commands = runtime_key(host, "load");
    let tree = committed_tree(&commands);
    let text = tree_text(tree);
    assert!(text.contains("Page") && text.contains("Ліворуч"));
    assert_eq!(text.matches("Питання").count(), 1);
    assert!(keyed_node(tree, "choice-0").is_none());
    let choice = keyed_node(tree, "nvl-choice-1").unwrap().on_click.unwrap();
    host.dispatch(&Event::Click {
        handler: Some(choice),
        button: "left",
        revealing: false,
    })
    .unwrap();
    drop(ScriptHost::take_commands());
    let state = runtime_state(host);
    assert_eq!(state["choice"], "right");
    assert_eq!(state["line"], "first");

    let commands = runtime_key(host, "input");
    let input = keyed_node(committed_tree(&commands), "answer")
        .unwrap()
        .on_input
        .unwrap();
    host.dispatch(&Event::Handler {
        handler: input,
        value: Some(HandlerValue::Text("Bob".into())),
    })
    .unwrap();
    drop(ScriptHost::take_commands());
    let commands = runtime_key(host, "source");
    assert!(tree_text(committed_tree(&commands)).contains("Question"));
    assert_eq!(runtime_state(host)["input"], "Bob");
}

fn check_speaker_interactions(host: &mut ScriptHost) {
    runtime_key(host, "source");
    let commands = runtime_key(host, "speaker");
    let tree = committed_tree(&commands);
    assert!(tree_text(tree).contains("Guide"));
    assert_eq!(runtime_state(host)["who"], "Guide");
    let choice = keyed_node(tree, "choice-0").unwrap().on_click.unwrap();
    host.dispatch(&Event::Click {
        handler: Some(choice),
        button: "left",
        revealing: false,
    })
    .unwrap();
    let commands = ScriptHost::take_commands();
    let tree = committed_tree(&commands);
    assert!(tree_text(tree).contains("Guide"));
    let state = runtime_state(host);
    assert_eq!(state["choice"], "left");
    assert_eq!(state["inputWho"], "Guide");

    let submit = keyed_node(tree, "answer").unwrap().on_submit.unwrap();
    host.dispatch(&Event::Handler {
        handler: submit,
        value: Some(HandlerValue::Text("Bob".into())),
    })
    .unwrap();
    drop(ScriptHost::take_commands());
    let state = runtime_state(host);
    assert_eq!(state["inGame"], false);
    assert_eq!(state["afterEnd"], false);
}

fn voices() -> Vec<String> {
    ScriptHost::take_commands()
        .into_iter()
        .map(|command| match command {
            Command::Voice { file: Some(file) } => file,
            _ => panic!("expected a voice command"),
        })
        .collect()
}

#[test]
fn self_voicing_toggle_works_in_modal_screens_and_persists() {
    if std::env::var_os("DEFLORTA_ACCESSIBILITY_TEST_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "script::tests::self_voicing_toggle_works_in_modal_screens_and_persists",
            ])
            .env("DEFLORTA_ACCESSIBILITY_TEST_CHILD", "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let (_scripts, files) = compiled_fixture("accessibility");
    let mut host = ScriptHost::new(files).unwrap();
    host.run_main().unwrap();
    let directory =
        std::env::temp_dir().join(format!("deflorta-accessibility-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    ScriptHost::set_data_dir(directory.clone());
    drop(ScriptHost::take_commands());
    host.dispatch(&Event::Boot).unwrap();
    let commands = ScriptHost::take_commands();
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, Command::SelfVoicing { on: false }))
    );
    let commit = commands
        .iter()
        .find_map(|c| match c {
            Command::Commit(commit) => Some(commit),
            _ => None,
        })
        .unwrap();
    let controls = commit
        .tree
        .children
        .iter()
        .find(|node| node.key.as_deref() == Some("screen:accessibility-test"))
        .unwrap();
    assert!(controls.accessibility.modal);
    assert_eq!(
        controls.children[0].children[0]
            .accessibility
            .alt
            .as_deref(),
        Some("Save game")
    );
    assert_eq!(
        controls.children[0].children[1]
            .accessibility
            .label
            .as_deref(),
        Some("Your name")
    );

    let key = |repeat| Event::Key {
        key: "F6",
        down: true,
        repeat,
        ctrl: false,
        shift: false,
        alt: false,
        revealing: false,
    };
    host.dispatch(&key(false)).unwrap();
    assert!(
        ScriptHost::take_commands()
            .iter()
            .any(|c| matches!(c, Command::SelfVoicing { on: true }))
    );
    ScriptHost::flush_storage().unwrap();
    let prefs: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(directory.join("prefs.json")).unwrap())
            .unwrap();
    assert_eq!(prefs["selfVoicing"], true);
    host.dispatch(&key(true)).unwrap();
    assert!(ScriptHost::take_commands().is_empty());
    host.dispatch(&key(false)).unwrap();
    assert!(
        ScriptHost::take_commands()
            .iter()
            .any(|c| matches!(c, Command::SelfVoicing { on: false }))
    );
    ScriptHost::flush_storage().unwrap();
    let prefs: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(directory.join("prefs.json")).unwrap())
            .unwrap();
    assert_eq!(prefs["selfVoicing"], false);
    drop(host);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn native_tooltip_hover_skips_commits_and_custom_tooltips_still_render() {
    // SpiderMonkey can initialize only once per process; isolate this second
    // scripting scenario from the existing bridge test.
    if std::env::var_os("DEFLORTA_TOOLTIP_TEST_CHILD").is_some() {
        check_native_tooltip_hover();
        return;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "script::tests::native_tooltip_hover_skips_commits_and_custom_tooltips_still_render",
        ])
        .env("DEFLORTA_TOOLTIP_TEST_CHILD", "1")
        .status()
        .unwrap();
    assert!(status.success());
}

fn check_native_tooltip_hover() {
    let (_scripts, files) = compiled_fixture("ui-hover");
    let mut host = ScriptHost::new(files).unwrap();
    host.run_main().unwrap();
    drop(ScriptHost::take_commands());
    host.flush().unwrap();
    let initial = ScriptHost::take_commands();
    let commit = initial
        .iter()
        .find_map(|command| match command {
            Command::Commit(commit) => Some(commit),
            _ => None,
        })
        .unwrap();
    let handler = commit
        .tree
        .children
        .iter()
        .find(|node| node.key.as_deref() == Some("hover-probe"))
        .unwrap()
        .on_click
        .unwrap();
    let tooltip = commit
        .tree
        .children
        .iter()
        .find(|node| node.key.as_deref() == Some("tooltip"))
        .unwrap();
    assert!(tooltip.children[0].tooltip_text);

    for text in [
        Some("Saved dialogue"),
        Some("Another slot"),
        Some("Another slot"),
        None,
    ] {
        host.dispatch(&Event::Tooltip {
            text: text.map(str::to_owned),
        })
        .unwrap();
        assert!(ScriptHost::take_commands().is_empty());
    }
    unsafe { jsapi::JS_GC(host.cx(), jsapi::GCReason::API) };
    host.dispatch(&Event::Click {
        handler: Some(handler),
        button: "left",
        revealing: false,
    })
    .unwrap();
    assert_eq!(voices(), ["click"]);

    let key = |key| Event::Key {
        key,
        down: true,
        repeat: false,
        ctrl: false,
        shift: false,
        alt: false,
        revealing: false,
    };
    host.dispatch(&key("custom-tooltip")).unwrap();
    drop(ScriptHost::take_commands());
    host.dispatch(&Event::Tooltip {
        text: Some("Custom preview".into()),
    })
    .unwrap();
    let commands = ScriptHost::take_commands();
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, Command::Commit(commit)
        if commit.tree.children.iter().any(|node| node.text.as_deref() == Some("Custom preview"))))
    );
    host.dispatch(&Event::Tooltip {
        text: Some("Custom preview".into()),
    })
    .unwrap();
    assert!(ScriptHost::take_commands().is_empty());

    host.dispatch(&key("hide-ui")).unwrap();
    drop(ScriptHost::take_commands());
    host.dispatch(&Event::Tooltip {
        text: Some("Changed while hidden".into()),
    })
    .unwrap();
    assert!(ScriptHost::take_commands().is_empty());
    host.dispatch(&key("show-ui")).unwrap();
    assert!(ScriptHost::take_commands().iter().any(|command| matches!(command, Command::Commit(commit)
        if commit.tree.children.iter().any(|node| node.text.as_deref() == Some("Changed while hidden")))));
}

#[test]
fn direct_bridge_preserves_values_and_committed_callbacks() {
    let files = GameFiles::open(&crate::workspace_dir().join("tests/bridge")).unwrap();
    let mut host = ScriptHost::new(files).unwrap();
    host.run_main().unwrap();
    let commands = ScriptHost::take_commands();
    let config = commands
        .iter()
        .find_map(|command| match command {
            Command::Configure(config) if config.id == "bridge-test" => Some(config),
            _ => None,
        })
        .unwrap();
    assert_eq!(config.title, "Привіт 🌸");
    assert_eq!(
        config.version,
        Some(serde_json::json!({ "items": [1, null, null] }))
    );
    let commits: Vec<_> = commands
        .into_iter()
        .filter_map(|command| match command {
            Command::Commit(commit) => Some(commit),
            _ => None,
        })
        .collect();
    assert_eq!(commits.len(), 2);
    let first = &commits[0];
    check_grouped_properties(&first.tree);
    assert!(first.instant);
    assert!(first.tree.text.is_none());
    assert!(first.tree.tooltip.is_none());
    assert!(first.tree.style.opacity.is_none());
    assert_eq!(first.tree.children[0].text.as_deref(), Some("Привіт 🌸"));
    assert!(first.tree.children[0].cps.is_none());
    assert_eq!(
        first.tree.value,
        Some(serde_json::json!({
            "0": "numeric key", "ключ": "значення", "items": [1, null, null],
        }))
    );
    assert!(first.exits["sprite"].is_some());
    assert!(first.exits["deleted"].is_none());
    let old_handler = first.tree.on_click.unwrap();
    let new_handler = commits[1].tree.on_click.unwrap();

    // A pending replacement must not change the callback on the displayed tree.
    // A full GC exercises the roots that retain otherwise unreachable closures.
    unsafe { jsapi::JS_GC(host.cx(), jsapi::GCReason::API) };
    host.dispatch(&Event::Click {
        handler: Some(old_handler),
        button: "left",
        revealing: false,
    })
    .unwrap();
    assert_eq!(voices(), ["first", "microtask", "flush"]);
    ScriptHost::release_handlers(commits[1].generation);
    unsafe { jsapi::JS_GC(host.cx(), jsapi::GCReason::API) };
    host.dispatch(&Event::Click {
        handler: Some(old_handler),
        button: "left",
        revealing: false,
    })
    .unwrap();
    assert_eq!(voices(), ["released", "flush"]);
    host.dispatch(&Event::Click {
        handler: Some(new_handler),
        button: "left",
        revealing: false,
    })
    .unwrap();
    assert_eq!(voices(), ["second", "microtask", "flush"]);

    for value in [
        HandlerValue::Number(0.1),
        HandlerValue::Number(-0.0),
        HandlerValue::Text("Привіт 🌸".into()),
    ] {
        host.dispatch(&Event::Handler {
            handler: new_handler,
            value: Some(value),
        })
        .unwrap();
        assert_eq!(voices(), ["second", "flush"]);
    }
    host.dispatch(&Event::Key {
        key: "🌸",
        down: true,
        repeat: false,
        ctrl: true,
        shift: false,
        alt: false,
        revealing: false,
    })
    .unwrap();
    assert_eq!(voices(), ["flush"]);
    host.dispatch(&Event::Timer { id: 4_294_967_297 }).unwrap();
    assert_eq!(voices(), ["flush"]);
}

fn check_grouped_properties(tree: &NodeDesc) {
    assert_eq!(tree.style.padding.unwrap().trbl(), [8.0, 12.0, 8.0, 12.0]);
    assert_eq!(tree.style.margin.unwrap().trbl(), [0.0, 0.0, -4.0, 0.0]);
    let anchor = tree.anchor.unwrap();
    assert_eq!((anchor.x, anchor.y), (0.5, 1.0));
    let deflorta_common::desc::TransformStep::Set { set } =
        &tree.transform.as_ref().unwrap().steps[0]
    else {
        panic!("expected a crop transform");
    };
    let crop = set.crop.unwrap();
    assert_eq!(
        (crop.x, crop.y, crop.width, crop.height),
        (0.1, 0.2, 0.6, 0.7)
    );
    assert!(!tree.is_focusable());
    assert!(tree.focus.autofocus && tree.accessibility.live && tree.accessibility.modal);
    assert_eq!(tree.accessibility.label.as_deref(), Some("Accessible tree"));
    let span = &tree.spans.as_ref().unwrap()[0];
    assert!(span.emphasis.b && span.emphasis.i && span.u && span.s);
    assert!(span.reveal.click && span.reveal.fast);
    assert_eq!(span.reveal.wait, Some(0.25));
}

fn find_node<'a>(tree: &'a NodeDesc, key: &str) -> &'a NodeDesc {
    fn search<'a>(tree: &'a NodeDesc, key: &str) -> Option<&'a NodeDesc> {
        if tree.key.as_deref() == Some(key) {
            return Some(tree);
        }
        tree.children.iter().find_map(|child| search(child, key))
    }
    search(tree, key).unwrap_or_else(|| panic!("no node with key {key}"))
}

fn references(tree: &NodeDesc) -> bool {
    tree.unchanged || tree.children.iter().any(references)
}

#[test]
fn unchanged_subtrees_are_sent_by_reference_and_memoized_elements_bail_out() {
    // SpiderMonkey can initialize only once per process.
    if std::env::var_os("DEFLORTA_REUSE_TEST_CHILD").is_some() {
        check_unchanged_subtrees();
        return;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "script::tests::unchanged_subtrees_are_sent_by_reference_and_memoized_elements_bail_out",
        ])
        .env("DEFLORTA_REUSE_TEST_CHILD", "1")
        .status()
        .unwrap();
    assert!(status.success());
}

fn check_unchanged_subtrees() {
    let (_scripts, files) = compiled_fixture("ui-reuse");
    let mut host = ScriptHost::new(files).unwrap();
    host.run_main().unwrap();
    drop(ScriptHost::take_commands());
    host.flush().unwrap();
    assert!(!references(committed_tree(&ScriptHost::take_commands())));
    let renders = |host: &mut ScriptHost| {
        runtime_key(host, "renders")
            .into_iter()
            .find_map(|command| match command {
                Command::Voice { file } => file,
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(renders(&mut host), "1");

    let commands = runtime_key(&mut host, "label");
    let tree = committed_tree(&commands);
    assert!(find_node(tree, "static").unchanged);
    assert_eq!(find_node(tree, "label").text.as_deref(), Some("second"));
    // Callbacks are registered per commit, so their nodes are always sent.
    let button = find_node(tree, "button");
    assert!(!button.unchanged && button.on_click.is_some());
    assert!(find_node(tree, "caption").unchanged);
    assert!(find_node(tree, "shared").unchanged);
    // The memoized element keeps its output, although it reads the label.
    assert!(find_node(tree, "memo").unchanged);
    assert_eq!(renders(&mut host), "1");

    // Its own state still renders it, and then it sees the current label.
    let commands = runtime_key(&mut host, "bump");
    let tree = committed_tree(&commands);
    assert!(!find_node(tree, "memo").unchanged);
    assert_eq!(find_node(tree, "count").text.as_deref(), Some("count 1"));
    assert_eq!(find_node(tree, "global").text.as_deref(), Some("second"));
    assert_eq!(renders(&mut host), "2");

    let commands = runtime_key(&mut host, "mutate");
    let shared = find_node(committed_tree(&commands), "shared");
    assert!(!shared.unchanged);
    assert!(shared.style.color.is_some());

    // A direct commit replaces the base, so the next tree is sent in full.
    let commands = runtime_key(&mut host, "direct");
    let commits = commands
        .iter()
        .filter(|command| matches!(command, Command::Commit(_)))
        .count();
    assert_eq!(commits, 2);
    assert!(!references(committed_tree(&commands)));
}

#[test]
fn profile_api_returns_zone_values_propagates_errors_and_validates_inputs() {
    const CHILD: &str = "DEFLORTA_PROFILE_BRIDGE_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "script::tests::profile_api_returns_zone_values_propagates_errors_and_validates_inputs",
            ])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("main.js"),
        r#"
        import { native, profile } from "deflorta";
        const value = profile.zone("work", () => 40 + 2);
        profile.message("hello tracy");
        profile.plot("items", 12);
        let rejected = 0;
        let caught = null;
        try { profile.zone("boom", () => { throw new Error("inside zone"); }); }
        catch (err) { caught = err.message; }
        for (const bad of [
          () => profile.zone("not-fn", 123),
          () => profile.plot("nan", NaN),
          () => profile.plot("inf", Infinity),
        ]) {
          try { bad(); } catch { rejected++; }
        }
        native.audio.voice(JSON.stringify({
          enabled: profile.enabled,
          frozen: Object.isFrozen(profile),
          value,
          caught,
          rejected,
        }));
        "#,
    )
    .unwrap();
    let files = GameFiles::open(directory.path()).unwrap();
    let mut host = ScriptHost::new(files).unwrap();
    host.run_main().unwrap();
    let state = ScriptHost::take_commands()
        .into_iter()
        .find_map(|command| match command {
            Command::Voice { file: Some(text) } => {
                Some(serde_json::from_str::<serde_json::Value>(&text).unwrap())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(state["enabled"], deflorta_common::profile::enabled());
    assert_eq!(state["frozen"], true);
    assert_eq!(state["value"], 42);
    assert_eq!(state["caught"], "inside zone");
    assert_eq!(state["rejected"], 3);
}
