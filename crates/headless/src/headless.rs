use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use deflorta_common::worker::runtime;
use log::{error, info, trace};
use num_traits::ToPrimitive;
use serde::Deserialize;

use crate::engine::{Engine, KeyModifiers, RuntimeState};
use crate::render::Renderer;

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrList {
    One(String),
    Many(Vec<String>),
}

impl StringOrList {
    fn as_slice(&self) -> &[String] {
        match self {
            Self::One(value) => std::slice::from_ref(value),
            Self::Many(values) => values,
        }
    }
}

#[derive(Default)]
enum SpeakerAssertion {
    #[default]
    Any,
    None,
    Named(String),
}

fn deserialize_speaker<'de, D>(deserializer: D) -> std::result::Result<SpeakerAssertion, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?
        .map_or(SpeakerAssertion::None, SpeakerAssertion::Named))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Assertion {
    /// Screen name(s) that must be shown.
    screen: Option<StringOrList>,
    /// Screen name(s) that must not be shown.
    not_screen: Option<StringOrList>,
    /// Active dialogue plain text must equal this string.
    dialogue: Option<String>,
    /// Active dialogue plain text must contain this substring.
    dialogue_contains: Option<String>,
    /// Active dialogue speaker name, or `null` for narration.
    #[serde(default, deserialize_with = "deserialize_speaker")]
    speaker: SpeakerAssertion,
    /// Choice label(s) that must be visible and selectable.
    choice: Option<StringOrList>,
    /// Store keys (or dot-separated nested paths) and their expected JSON values.
    store: Option<serde_json::Map<String, serde_json::Value>>,
}

impl Assertion {
    const fn is_empty(&self) -> bool {
        self.screen.is_none()
            && self.not_screen.is_none()
            && self.dialogue.is_none()
            && self.dialogue_contains.is_none()
            && matches!(self.speaker, SpeakerAssertion::Any)
            && self.choice.is_none()
            && self.store.is_none()
    }

    fn check(&self, state: &RuntimeState) -> std::result::Result<(), String> {
        self.check_screens(state)?;
        self.check_dialogue(state)?;
        self.check_choices(state)?;
        self.check_store(state)
    }

    fn check_screens(&self, state: &RuntimeState) -> std::result::Result<(), String> {
        if let Some(expected) = &self.screen {
            for name in expected.as_slice() {
                if !state.screens.iter().any(|shown| shown == name) {
                    return Err(with_error_context(
                        format!(
                            "expected screen {name:?} to be shown (shown: {:?})",
                            state.screens
                        ),
                        state,
                    ));
                }
            }
        }
        if let Some(forbidden) = &self.not_screen {
            for name in forbidden.as_slice() {
                if state.screens.iter().any(|shown| shown == name) {
                    return Err(with_error_context(
                        format!(
                            "expected screen {name:?} not to be shown (shown: {:?})",
                            state.screens
                        ),
                        state,
                    ));
                }
            }
        }
        Ok(())
    }

    fn check_dialogue(&self, state: &RuntimeState) -> std::result::Result<(), String> {
        if let Some(expected) = &self.dialogue {
            let Some(dialogue) = &state.dialogue else {
                return Err(with_error_context(
                    format!(
                        "expected dialogue {expected:?}, but no dialogue is shown (shown: {:?})",
                        state.screens
                    ),
                    state,
                ));
            };
            if dialogue.text != *expected && dialogue.source_text != *expected {
                return Err(with_error_context(
                    format!("expected dialogue {expected:?}, got {:?}", dialogue.text),
                    state,
                ));
            }
        }
        if let Some(expected) = &self.dialogue_contains {
            let Some(dialogue) = &state.dialogue else {
                return Err(with_error_context(
                    format!(
                        "expected dialogue containing {expected:?}, but no dialogue is shown (shown: {:?})",
                        state.screens
                    ),
                    state,
                ));
            };
            if !dialogue.text.contains(expected.as_str())
                && !dialogue.source_text.contains(expected.as_str())
            {
                return Err(with_error_context(
                    format!(
                        "expected dialogue containing {expected:?}, got {:?}",
                        dialogue.text
                    ),
                    state,
                ));
            }
        }
        match &self.speaker {
            SpeakerAssertion::Any => Ok(()),
            SpeakerAssertion::Named(name) => {
                let Some(dialogue) = &state.dialogue else {
                    return Err(with_error_context(
                        format!(
                            "expected speaker {name:?}, but no dialogue is shown (shown: {:?})",
                            state.screens
                        ),
                        state,
                    ));
                };
                if dialogue.speaker.as_deref() != Some(name.as_str())
                    && dialogue.source_speaker.as_deref() != Some(name.as_str())
                {
                    return Err(with_error_context(
                        format!("expected speaker {name:?}, got {:?}", dialogue.speaker),
                        state,
                    ));
                }
                Ok(())
            }
            SpeakerAssertion::None => {
                let Some(dialogue) = &state.dialogue else {
                    return Err(with_error_context(
                        format!(
                            "expected no speaker, but no dialogue is shown (shown: {:?})",
                            state.screens
                        ),
                        state,
                    ));
                };
                if let Some(actual) = &dialogue.speaker {
                    return Err(with_error_context(
                        format!("expected no speaker, got {actual:?}"),
                        state,
                    ));
                }
                Ok(())
            }
        }
    }

    fn check_choices(&self, state: &RuntimeState) -> std::result::Result<(), String> {
        if let Some(expected_choices) = &self.choice {
            for label in expected_choices.as_slice() {
                if !state.choices.iter().any(|choice| choice.matches(label)) {
                    let visible: Vec<&str> = state
                        .choices
                        .iter()
                        .map(|choice| choice.text.as_str())
                        .collect();
                    return Err(with_error_context(
                        format!(
                            "expected choice {label:?} to be visible (visible choices: {visible:?}, shown: {:?})",
                            state.screens
                        ),
                        state,
                    ));
                }
            }
        }
        Ok(())
    }

    fn check_store(&self, state: &RuntimeState) -> std::result::Result<(), String> {
        if let Some(expected_store) = &self.store {
            for (path, expected) in expected_store {
                match lookup_store(&state.store, path) {
                    None => {
                        return Err(with_error_context(
                            format!("expected store.{path} == {expected}, but key is missing"),
                            state,
                        ));
                    }
                    Some(actual) if actual != expected => {
                        return Err(with_error_context(
                            format!("expected store.{path} == {expected}, got {actual}"),
                            state,
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
        Ok(())
    }
}

fn with_error_context(mut message: String, state: &RuntimeState) -> String {
    if let Some(error) = &state.error {
        message.push_str("\nscript error screen is open: ");
        message.push_str(error);
    }
    message
}

fn lookup_store<'a>(store: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let object = store.as_object()?;
    if let Some(direct) = object.get(path) {
        return Some(direct);
    }
    let mut current = store;
    for segment in path.split('.') {
        current = current.as_object()?.get(segment)?;
    }
    Some(current)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    /// Milliseconds to keep running (timers and animations advance in real time).
    wait: Option<u64>,
    /// Moves the pointer without clicking.
    r#move: Option<[f32; 2]>,
    click: Option<[f32; 2]>,
    button: Option<String>,
    /// Releases the mouse button (ends slider drags).
    release: Option<bool>,
    /// Presses and releases a key, or only one edge when `down` is given.
    key: Option<String>,
    down: Option<bool>,
    /// Types text into the focused text field.
    r#type: Option<String>,
    wheel: Option<f32>,
    /// Semantically selects the visible choice matching this label.
    choose: Option<String>,
    /// State conditions that must hold (fails the test run when unmet).
    assert: Option<Assertion>,
    /// Bounded wait in milliseconds for `choose` and `assert`.
    timeout: Option<u64>,
    shot: Option<PathBuf>,
}

fn validate_steps(steps: &[Step]) -> Result<()> {
    for (index, step) in steps.iter().enumerate() {
        if step.timeout.is_some() && step.choose.is_none() && step.assert.is_none() {
            bail!(
                "step {}: `timeout` requires `choose` or `assert`",
                index + 1
            );
        }
        if let Some(assertion) = &step.assert
            && assertion.is_empty()
        {
            bail!(
                "step {}: `assert` must specify at least one condition",
                index + 1
            );
        }
    }
    Ok(())
}

const FRAME: Duration = Duration::from_millis(16);

///
/// # Errors
///
/// Returns an error for unreadable or invalid test scripts, invalid game dimensions, GPU initialization failures, failed assertions or choice selections, or screenshot write failures.
pub fn run(mut engine: Engine, script: &Path) -> Result<()> {
    let text = std::fs::read_to_string(script)
        .with_context(|| format!("cannot read {}", script.display()))?;
    let steps: Vec<Step> = serde_json::from_str(&text)
        .with_context(|| format!("invalid test script {}", script.display()))?;
    validate_steps(&steps).with_context(|| format!("invalid test script {}", script.display()))?;
    info!(
        "Running test script {} ({} steps)",
        script.display(),
        steps.len()
    );
    let started = Instant::now();
    let width = engine
        .config()
        .width
        .to_u32()
        .filter(|&w| w > 0)
        .context("game width must fit in a positive u32 pixel count")?;
    let height = engine
        .config()
        .height
        .to_u32()
        .filter(|&h| h > 0)
        .context("game height must fit in a positive u32 pixel count")?;
    let mut renderer = runtime().block_on(Renderer::offscreen(width, height))?;
    engine.resize(width, height);
    engine.boot();
    let quit_at_boot = tick(&mut engine, &mut renderer);

    if !quit_at_boot {
        for (index, step) in steps.into_iter().enumerate() {
            if run_step(&mut engine, &mut renderer, index + 1, &step)? {
                break;
            }
        }
    }
    engine.quit();
    handle_requests(&mut engine, &mut renderer);
    engine.flush_storage();
    info!("Test script finished in {:.1?}", started.elapsed());
    Ok(())
}

/// Runs one test step; returns true if the game requested quit.
fn run_step(
    engine: &mut Engine,
    renderer: &mut Renderer,
    step_number: usize,
    step: &Step,
) -> Result<bool> {
    trace!("Step {step_number}");
    if let Some(ms) = step.wait {
        let until = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < until {
            if tick(engine, renderer) {
                return Ok(true);
            }
            std::thread::sleep(FRAME.min(until.saturating_duration_since(Instant::now())));
        }
    }
    if let Some(pos) = step.r#move {
        engine.pointer_moved(Some(pos.into()));
    }
    if let Some(pos) = step.click {
        engine.pointer_moved(Some(pos.into()));
        if tick(engine, renderer) {
            return Ok(true);
        }
        engine.mouse_down(step.button.as_deref().unwrap_or("left"));
        if step.release != Some(false) {
            engine.mouse_up();
        }
    } else if step.release == Some(true) {
        engine.mouse_up();
    }
    if let Some(key) = &step.key {
        if let Some(down) = step.down {
            engine.key(key, down, false, &KeyModifiers::default());
        } else {
            engine.key(key, true, false, &KeyModifiers::default());
            engine.key(key, false, false, &KeyModifiers::default());
        }
    }
    if let Some(text) = &step.r#type {
        engine.text_input(text);
    }
    if let Some(dy) = step.wheel {
        engine.wheel(dy);
    }
    let mut quit = tick(engine, renderer);
    let deadline = step
        .timeout
        .map(|ms| Instant::now() + Duration::from_millis(ms));
    if let Some(label) = &step.choose {
        if quit {
            bail!("step {step_number}: game quit before choice {label:?} could be selected");
        }
        quit = choose_with_timeout(engine, renderer, step_number, label, deadline)?;
    }
    if let Some(assertion) = &step.assert {
        quit = assert_with_timeout(engine, renderer, step_number, assertion, deadline, quit)?;
    }
    if quit {
        return Ok(true);
    }
    if let Some(path) = &step.shot {
        // Let pending images finish decoding so screenshots are complete.
        let deadline = Instant::now() + Duration::from_secs(2);
        while engine.is_loading() && Instant::now() < deadline {
            if tick(engine, renderer) {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if save_screenshot(engine, renderer, path)? {
            return Ok(true);
        }
    }
    if handle_requests(engine, renderer) {
        info!("The game quit at step {step_number}");
        return Ok(true);
    }
    Ok(false)
}

fn choose_with_timeout(
    engine: &mut Engine,
    renderer: &mut Renderer,
    step_number: usize,
    label: &str,
    deadline: Option<Instant>,
) -> Result<bool> {
    loop {
        if engine.choose(label)? {
            return Ok(tick(engine, renderer));
        }
        let Some(limit) = deadline else {
            break;
        };
        let now = Instant::now();
        if now >= limit {
            break;
        }
        std::thread::sleep(FRAME.min(limit.saturating_duration_since(now)));
        if tick(engine, renderer) {
            bail!("step {step_number}: game quit while waiting for choice {label:?}");
        }
    }
    let state = engine.runtime_state()?;
    let visible: Vec<&str> = state
        .choices
        .iter()
        .map(|choice| choice.text.as_str())
        .collect();
    bail!(
        "step {step_number}: {}",
        with_error_context(
            format!(
                "choice {label:?} is not visible (visible choices: {visible:?}, shown: {:?})",
                state.screens
            ),
            &state,
        )
    );
}

fn assert_with_timeout(
    engine: &mut Engine,
    renderer: &mut Renderer,
    step_number: usize,
    assertion: &Assertion,
    deadline: Option<Instant>,
    mut quit: bool,
) -> Result<bool> {
    loop {
        let state = engine.runtime_state()?;
        match assertion.check(&state) {
            Ok(()) => return Ok(quit),
            Err(reason) => {
                if quit {
                    bail!("step {step_number}: {reason}");
                }
                let Some(limit) = deadline else {
                    bail!("step {step_number}: {reason}");
                };
                let now = Instant::now();
                if now >= limit {
                    bail!("step {step_number}: {reason}");
                }
                std::thread::sleep(FRAME.min(limit.saturating_duration_since(now)));
                quit = tick(engine, renderer);
            }
        }
    }
}

/// Draws and saves a screenshot, returning true if frame events asked to quit.
fn save_screenshot(engine: &mut Engine, renderer: &mut Renderer, path: &Path) -> Result<bool> {
    deflorta_common::profile_scope!("headless.screenshot");
    let now = Instant::now();
    let items = engine.frame(now);
    let clear = engine.clear_color();
    renderer.render(
        items,
        &mut engine.ui,
        &mut engine.assets,
        clear,
        #[cfg(feature = "dev-console")]
        None,
    )?;
    engine.after_frame(now);
    if handle_requests(engine, renderer) {
        return Ok(true);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    renderer
        .capture()?
        .save(path)
        .with_context(|| format!("cannot save {}", path.display()))?;
    info!("Saved screenshot {}", path.display());
    Ok(false)
}

/// Serves engine requests; returns true when the game asked to quit.
fn handle_requests(engine: &mut Engine, renderer: &mut Renderer) -> bool {
    let requests = engine.take_requests();
    for source in &requests.unload_textures {
        renderer.unload_texture(source);
    }
    if requests.capture {
        let items = engine.frame(Instant::now());
        let clear = engine.clear_color();
        let image = renderer
            .render_to_image(items, &mut engine.ui, &mut engine.assets, clear)
            .map_err(|e| error!("Thumbnail capture failed: {e:#}"))
            .ok();
        engine.set_thumbnail(image);
    }
    requests.quit
}

/// Advances timers, background loading and a frame so hit testing and events stay current.
fn tick(engine: &mut Engine, renderer: &mut Renderer) -> bool {
    deflorta_common::profile_scope!("headless.tick");
    engine.fire_timers();
    engine.poll();
    engine.collect_unused_resources(renderer, Instant::now());
    if handle_requests(engine, renderer) {
        deflorta_common::profile::frame_mark();
        return true;
    }
    let now = Instant::now();
    engine.frame(now);
    engine.after_frame(now);
    let quit = handle_requests(engine, renderer);
    deflorta_common::profile::frame_mark();
    quit
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::engine::{RuntimeChoice, RuntimeDialogue};

    fn sample_state() -> RuntimeState {
        RuntimeState {
            screens: vec!["say".into(), "choice".into(), "tooltip".into()],
            dialogue: Some(RuntimeDialogue {
                speaker: Some("Éline".into()),
                source_speaker: Some("Eileen".into()),
                text: "Hello world!".into(),
                source_text: "Hello world!".into(),
            }),
            choices: vec![
                RuntimeChoice {
                    text: "Ouvrir la porte".into(),
                    translated: "Ouvrir la {b}porte{/b}".into(),
                    source_plain: "Open the door".into(),
                    source: "Open the {b}door{/b}".into(),
                },
                RuntimeChoice {
                    text: "Stay".into(),
                    translated: "Stay".into(),
                    source_plain: "Stay".into(),
                    source: "Stay".into(),
                },
            ],
            store: serde_json::json!({
                "ending": "quiet",
                "count": 3,
                "flags": { "visited": true }
            }),
            error: None,
        }
    }

    #[test]
    fn validate_steps_rejects_misplaced_timeout_and_empty_assert() {
        let bad_timeout: Vec<Step> =
            serde_json::from_str(r#"[{"wait": 100, "timeout": 500}]"#).expect("valid step json");
        assert!(validate_steps(&bad_timeout).is_err());

        let empty_assert: Vec<Step> =
            serde_json::from_str(r#"[{"assert": {}}]"#).expect("valid step json");
        assert!(validate_steps(&empty_assert).is_err());

        let ok: Vec<Step> = serde_json::from_str(
            r#"[{"choose": "Open", "timeout": 1000}, {"assert": {"screen": "ending"}}]"#,
        )
        .expect("valid step json");
        assert!(validate_steps(&ok).is_ok());
    }

    #[test]
    fn assertions_check_screens_dialogue_choices_store_and_errors() {
        let state = sample_state();
        let passing: Assertion = serde_json::from_value(serde_json::json!({
            "screen": ["say", "choice"],
            "notScreen": "error",
            "dialogue": "Hello world!",
            "dialogueContains": "world",
            "speaker": "Eileen",
            "choice": ["Open the door", "Stay"],
            "store": {
                "ending": "quiet",
                "count": 3,
                "flags.visited": true,
                "flags": { "visited": true }
            }
        }))
        .unwrap();
        assert_eq!(passing.check(&state), Ok(()));

        let wrong_store: Assertion = serde_json::from_value(serde_json::json!({
            "store": { "ending": "loud" }
        }))
        .unwrap();
        assert!(
            wrong_store
                .check(&state)
                .unwrap_err()
                .contains("store.ending")
        );

        let missing_store: Assertion = serde_json::from_value(serde_json::json!({
            "store": { "flags.missing": null }
        }))
        .unwrap();
        assert!(missing_store.check(&state).unwrap_err().contains("missing"));

        let narration_only: Assertion = serde_json::from_value(serde_json::json!({
            "speaker": null
        }))
        .unwrap();
        assert!(
            narration_only
                .check(&state)
                .unwrap_err()
                .contains("expected no speaker")
        );

        let mut errored = state;
        errored.error = Some("ReferenceError: boom".into());
        let missing_screen: Assertion = serde_json::from_value(serde_json::json!({
            "screen": "ending"
        }))
        .unwrap();
        let err = missing_screen.check(&errored).unwrap_err();
        assert!(err.contains("ending"));
        assert!(err.contains("ReferenceError: boom"));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::script::ScriptHost;

    #[test]
    #[ignore = "requires an offscreen GPU"]
    fn quit_at_boot_during_wait_and_after_input_stops_headless_steps() {
        let name = "headless::tests::quit_at_boot_during_wait_and_after_input_stops_headless_steps";
        if std::env::var_os("DEFLORTA_HEADLESS_TEST_MODE").is_none() {
            let temp =
                std::env::temp_dir().join(format!("deflorta-headless-{}", std::process::id()));
            for mode in ["boot", "wait", "input"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", name, "--ignored"])
                    .env("DEFLORTA_HEADLESS_TEST_MODE", mode)
                    .env("XDG_DATA_HOME", temp.join(mode))
                    .status()
                    .unwrap();
                assert!(status.success(), "{mode}");
            }
            let _ = std::fs::remove_dir_all(temp);
            return;
        }
        let mode = std::env::var("DEFLORTA_HEADLESS_TEST_MODE").unwrap();
        let temp = deflorta_common::data_dir();
        let game = temp.join("game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::copy(
            crate::workspace_dir().join("tests/headless-regressions/main.js"),
            game.join("main.js"),
        )
        .unwrap();
        std::fs::write(game.join("mode.txt"), &mode).unwrap();
        let script = temp.join("steps.json");
        let shot = temp.join("after-quit.png");
        let mut steps = Vec::new();
        if mode == "input" {
            steps.push(serde_json::json!({"key": "q"}));
        }
        steps.push(serde_json::json!({"wait": 1000, "shot": shot}));
        std::fs::write(&script, serde_json::to_vec(&steps).unwrap()).unwrap();
        let files = crate::GameFiles::open(&game).unwrap();
        let mut host = ScriptHost::new(files.clone()).unwrap();
        host.run_main().unwrap();
        let ui = crate::ui::Ui::new(crate::ui::text::TextSystem::new(&files));
        let engine = Engine::new(host, crate::assets::Assets::new(files), ui, None);
        run(engine, &script).unwrap();
        let data = temp.join("deflorta/headless-regressions");
        assert_eq!(
            std::fs::read_to_string(data.join("quit-count.json")).unwrap(),
            "1"
        );
        assert!(!data.join("after-quit.json").exists());
        assert!(!shot.exists());
    }

    #[test]
    #[ignore = "requires an offscreen GPU"]
    fn choose_and_assertions_drive_branching_routes_and_fail_when_unmet() {
        let name =
            "headless::tests::choose_and_assertions_drive_branching_routes_and_fail_when_unmet";
        if std::env::var_os("DEFLORTA_HEADLESS_ASSERT_MODE").is_none() {
            let temp = std::env::temp_dir()
                .join(format!("deflorta-headless-assert-{}", std::process::id()));
            for mode in ["pass", "fail"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", name, "--ignored"])
                    .env("DEFLORTA_HEADLESS_ASSERT_MODE", mode)
                    .env("XDG_DATA_HOME", temp.join(mode))
                    .status()
                    .unwrap();
                assert!(status.success(), "{mode}");
            }
            let _ = std::fs::remove_dir_all(temp);
            return;
        }
        let mode = std::env::var("DEFLORTA_HEADLESS_ASSERT_MODE").unwrap();
        let temp = deflorta_common::data_dir();
        let game = temp.join("game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(
            game.join("main.js"),
            r#"
            import {
              character, configure, defaults, label, menu, newGame, on, pause, say, store,
            } from "deflorta";
            configure({ id: "headless-asserts", title: "Asserts", textSpeed: 0, autosave: false });
            defaults({ ending: null });
            const narrator = character("Guide");
            label("start", async () => {
              await pause(0.05);
              await narrator("Choose a path.");
              const chosen = await menu([
                { label: "Take the quiet hall", action: "quiet" },
                { label: "Take the loud hall", action: "loud" },
              ]);
              store.ending = chosen;
              await narrator(`Reached ${chosen}.`);
            });
            on("key", (event) => {
              if (event.down && event.key === "n") {
                newGame();
                return true;
              }
            });
            "#,
        )
        .unwrap();
        let script = temp.join("steps.json");
        let steps = if mode == "pass" {
            serde_json::json!([
                { "assert": { "screen": "main_menu" }, "timeout": 2000 },
                { "key": "n" },
                { "assert": { "speaker": "Guide", "dialogue": "Choose a path." }, "timeout": 2000 },
                { "key": " " },
                { "assert": { "choice": "Take the quiet hall" }, "timeout": 2000 },
                { "choose": "Take the quiet hall", "timeout": 2000 },
                { "assert": { "dialogueContains": "quiet", "store": { "ending": "quiet" } }, "timeout": 2000 },
                { "key": " " },
                { "assert": { "screen": "main_menu", "notScreen": "error" }, "timeout": 2000 }
            ])
        } else {
            serde_json::json!([
                { "key": "n" },
                { "assert": { "dialogue": "Choose a path." }, "timeout": 2000 },
                { "key": " " },
                { "choose": "Take the quiet hall", "timeout": 2000 },
                { "assert": { "store": { "ending": "loud" } }, "timeout": 100 }
            ])
        };
        std::fs::write(&script, serde_json::to_vec(&steps).unwrap()).unwrap();
        let files = crate::GameFiles::open(&game).unwrap();
        let mut host = ScriptHost::new(files.clone()).unwrap();
        host.run_main().unwrap();
        let ui = crate::ui::Ui::new(crate::ui::text::TextSystem::new(&files));
        let engine = Engine::new(host, crate::assets::Assets::new(files), ui, None);
        let result = run(engine, &script);
        if mode == "pass" {
            result.unwrap();
        } else {
            let err = format!("{:#}", result.unwrap_err());
            assert!(err.contains("store.ending"), "unexpected error: {err}");
        }
    }
}
