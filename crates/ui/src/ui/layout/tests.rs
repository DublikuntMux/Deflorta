use super::*;
use deflorta_common::handler::Handler;

fn setup() -> (Ui, Assets) {
    let game = crate::GameFiles::open(&crate::workspace_dir().join("game")).unwrap();
    (Ui::new(TextSystem::new(&game)), Assets::new(game))
}

fn fixture() -> super::super::desc::NodeDesc {
    serde_json::from_value(serde_json::json!({
        "key": "root", "style": { "gap": 20 }, "children": [
            { "key": "panel", "style": { "width": 300, "flexDirection": "column" }, "children": [
                { "key": "label", "t": "text", "text": "Short text" },
                { "key": "field", "t": "input", "value": "hi", "autofocus": true }
            ] },
            { "key": "sibling", "style": { "width": 300, "height": 100 } }
        ]
    }))
    .unwrap()
}

fn commit(ui: &mut Ui, tree: super::super::desc::NodeDesc, assets: &Assets, now: Instant) {
    ui.commit(tree, true, &HashMap::new(), assets, now);
}

fn assert_matches_fresh(
    ui: &mut Ui,
    tree: super::super::desc::NodeDesc,
    assets: &mut Assets,
    now: Instant,
) {
    ui.draw(assets, now);
    let (mut fresh, mut fresh_assets) = setup();
    fresh.set_config(ui.virtual_size.0, ui.virtual_size.1, &ui.default_font);
    fresh.scale = ui.scale;
    commit(&mut fresh, tree, &fresh_assets, now);
    fresh.draw(&mut fresh_assets, now);
    for node in ui.nodes.iter().filter(|n| !n.in_ghost) {
        let expected = &fresh.nodes[fresh.index[&node.id]];
        assert_eq!(node.rect, expected.rect, "rectangle for {}", node.id);
        assert_eq!(node.content, expected.content, "content for {}", node.id);
    }
}

#[test]
fn unchanged_references_share_nodes_with_current_inherited_styles() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    commit(&mut ui, fixture(), &assets, now);
    ui.draw(&mut assets, now);
    let label = ui.nodes[ui.index["/root/panel/label"]].desc.clone();
    let layout = ui.nodes[ui.index["/root/panel"]].layout_id;
    // The panel is unchanged, but the font size it inherits is not.
    let mut full = fixture();
    full.style.font_size = Some(40.0);
    let mut referenced = full.clone();
    referenced.children[0] =
        serde_json::from_value(serde_json::json!({ "key": "panel", "unchanged": true })).unwrap();
    commit(&mut ui, referenced, &assets, now);
    let reused = &ui.nodes[ui.index["/root/panel/label"]];
    assert!(std::sync::Arc::ptr_eq(&reused.desc, &label));
    assert!((reused.text_style.font_size - 40.0).abs() < f32::EPSILON);
    assert_eq!(ui.nodes[ui.index["/root/panel"]].layout_id, layout);
    assert_matches_fresh(&mut ui, full, &mut assets, now);

    // A reference the displayed tree cannot resolve becomes an empty node.
    let (mut fresh, mut fresh_assets) = setup();
    let dangling = serde_json::from_value(serde_json::json!({ "key": "root", "children": [
            { "key": "panel", "unchanged": true }
        ] }))
    .unwrap();
    commit(&mut fresh, dangling, &fresh_assets, now);
    fresh.draw(&mut fresh_assets, now);
    assert_eq!(
        fresh.nodes[fresh.index["/root/panel"]].children,
        Vec::<usize>::new()
    );
}

#[test]
fn paint_and_handler_updates_skip_layout() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let mut tree = fixture();
    commit(&mut ui, tree.clone(), &assets, now);
    ui.draw(&mut assets, now);
    let ids: Vec<_> = ui.nodes.iter().map(|n| n.layout_id).collect();
    tree.style.background = Some(super::super::desc::Color::WHITE);
    tree.style.color = Some(super::super::desc::Color::WHITE);
    tree.children[0].children[0].spans = Some(vec![SpanDesc {
        text: "Short text".into(),
        color: Some(super::super::desc::Color::WHITE),
        u: true,
        ..Default::default()
    }]);
    tree.children[1].on_click = Some(Handler {
        generation: 2,
        index: 3,
    });
    commit(&mut ui, tree.clone(), &assets, now);
    assert!(!ui.layout_dirty);
    assert_eq!(
        ids,
        ui.nodes.iter().map(|n| n.layout_id).collect::<Vec<_>>()
    );
    assert!(
        ids.into_iter()
            .flatten()
            .all(|id| !ui.layout_tree.dirty(id).unwrap())
    );
    assert_matches_fresh(&mut ui, tree, &mut assets, now);
    ui.pointer_moved(Some((325.0, 10.0)));
    assert_eq!(
        ui.click_target(),
        Some(Handler {
            generation: 2,
            index: 3
        })
    );
}

#[test]
fn text_and_inherited_font_changes_invalidate_only_affected_layout() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let mut tree = fixture();
    commit(&mut ui, tree.clone(), &assets, now);
    ui.draw(&mut assets, now);
    tree.children[0].children[0].text =
        Some("A much longer sentence that wraps over multiple lines inside the panel.".into());
    tree.children[0].style.font_size = Some(32.0);
    commit(&mut ui, tree.clone(), &assets, now);
    assert!(ui.layout_dirty);
    let sibling = ui.nodes[ui.index["/root/sibling"]].layout_id.unwrap();
    assert!(!ui.layout_tree.dirty(sibling).unwrap());
    assert_matches_fresh(&mut ui, tree, &mut assets, now);
}

#[test]
fn keyed_reorders_insertions_removals_and_kind_changes_match_fresh_layout() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let mut tree = fixture();
    commit(&mut ui, tree.clone(), &assets, now);
    ui.draw(&mut assets, now);
    let label = ui.nodes[ui.index["/root/panel/label"]].layout_id;
    tree.children.swap(0, 1);
    tree.children[1].children.insert(
        0,
        serde_json::from_value(serde_json::json!({
            "key": "inserted", "t": "text", "text": "Before the label"
        }))
        .unwrap(),
    );
    tree.children[1].children[1].text =
        Some("Updated after moving to a different arena index".into());
    commit(&mut ui, tree.clone(), &assets, now);
    assert_eq!(ui.nodes[ui.index["/root/panel/label"]].layout_id, label);
    assert_matches_fresh(&mut ui, tree.clone(), &mut assets, now);

    tree.children.remove(0);
    tree.children[0].children[1].t = Some(NodeKind::Input);
    tree.children[0].children[1].value = Some(serde_json::json!("replacement"));
    commit(&mut ui, tree.clone(), &assets, now);
    assert_ne!(ui.nodes[ui.index["/root/panel/label"]].layout_id, label);
    assert_eq!(ui.layout_tree.total_node_count(), ui.nodes.len());
    assert_matches_fresh(&mut ui, tree, &mut assets, now);
}

#[test]
fn native_input_edits_and_surface_resize_invalidate_measurements() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let mut tree = fixture();
    commit(&mut ui, tree.clone(), &assets, now);
    ui.draw(&mut assets, now);
    ui.type_text(" with a longer value");
    tree.children[0].children[1].value = Some(serde_json::json!("hi with a longer value"));
    assert_matches_fresh(&mut ui, tree.clone(), &mut assets, now);
    commit(&mut ui, tree.clone(), &assets, now);
    assert!(!ui.layout_dirty);
    ui.set_surface_size(1920.0, 1080.0);
    assert!(ui.layout_dirty);
    assert_matches_fresh(&mut ui, tree, &mut assets, now);
}

#[test]
fn exit_ghosts_keep_frozen_rectangles_outside_layout_tree() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let mut tree = fixture();
    tree.children[0].exit =
        Some(serde_json::from_value(serde_json::json!({"dur": 1, "opacity": 0})).unwrap());
    commit(&mut ui, tree.clone(), &assets, now);
    ui.draw(&mut assets, now);
    let old_rect = ui.nodes[ui.index["/root/panel"]].rect;
    tree.children.remove(0);
    ui.commit(tree.clone(), false, &HashMap::new(), &assets, now);
    assert_eq!(ui.layout_tree.total_node_count(), 2);
    assert_matches_fresh(&mut ui, tree.clone(), &mut assets, now);
    let ghost = ui.nodes.iter().find(|n| n.ghost.is_some()).unwrap();
    assert_eq!(ghost.rect, old_rect);
    assert!(ghost.layout_id.is_none());
    ui.commit(tree, false, &HashMap::new(), &assets, now);
    assert_eq!(ui.layout_tree.total_node_count(), 2);
    assert!(!ui.layout_dirty);
}

#[test]
fn tooltip_hover_updates_native_text_without_replacing_the_tree() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let mut tree = fixture();
    tree.children[0].children[1].focus.autofocus = false;
    tree.children[0].tooltip = Some("Saved dialogue".into());
    tree.children[1].tooltip = Some("Another slot".into());
    tree.children.push(
        serde_json::from_value(serde_json::json!({
            "key": "tooltip", "t": "text", "tooltipText": true,
            "style": { "position": "absolute", "bottom": 0, "maxWidth": 800 }
        }))
        .unwrap(),
    );
    commit(&mut ui, tree.clone(), &assets, now);
    ui.draw(&mut assets, now);
    let indices = ui.index.clone();
    let ids: Vec<_> = ui.nodes.iter().map(|n| n.layout_id).collect();
    let tip_index = ui.index["/root/tooltip"];
    assert!(ui.nodes[tip_index].tooltip_hidden);

    for (position, expected) in [
        ((10.0, 10.0), Some("Saved dialogue")),
        ((325.0, 10.0), Some("Another slot")),
        ((800.0, 400.0), None),
    ] {
        let (_, events) = ui.pointer_moved(Some(position));
        assert_eq!(
            events,
            vec![super::super::InputEvent::Tooltip(
                expected.map(str::to_owned)
            )]
        );
        assert_eq!(ui.index, indices);
        assert_eq!(
            ui.nodes[tip_index].spans.as_ref().unwrap()[0].text,
            expected.unwrap_or_default()
        );
        assert_eq!(ui.nodes[tip_index].tooltip_hidden, expected.is_none());
        let slot = ui.nodes[ui.index["/root/panel"]].layout_id.unwrap();
        assert!(!ui.layout_tree.dirty(slot).unwrap());
        ui.draw(&mut assets, now);
        assert_eq!(
            ids,
            ui.nodes.iter().map(|n| n.layout_id).collect::<Vec<_>>()
        );
        assert_eq!(ui.pointer_moved(Some(position)).1, []);
        assert!(!ui.layout_dirty);
    }
    ui.pointer_moved(Some((10.0, 10.0)));
    ui.draw(&mut assets, now);
    commit(&mut ui, tree, &assets, now);
    assert_eq!(
        ui.nodes[tip_index].spans.as_ref().unwrap()[0].text,
        "Saved dialogue"
    );
    assert!(!ui.layout_dirty);
}

#[test]
fn root_styles_do_not_shift_the_viewport_or_its_absolute_overlays() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    ui.set_config(640.0, 480.0, "");
    let tree = serde_json::from_value(serde_json::json!({
        "key": "root", "style": {
            "position": "absolute", "left": 99, "top": 99,
            "width": 1, "height": 1, "margin": { "left": 70, "top": 40 }
        }, "children": [{
            "key": "overlay", "style": {
                "position": "absolute", "right": 10, "bottom": 20,
                "width": 30, "height": 40
            }
        }]
    }))
    .unwrap();
    commit(&mut ui, tree, &assets, now);
    ui.draw(&mut assets, now);
    assert_eq!(
        ui.nodes[0].rect,
        Rect {
            x: 0.0,
            y: 0.0,
            w: 640.0,
            h: 480.0
        }
    );
    let overlay = ui.nodes[ui.index["/root/overlay"]].rect;
    assert_eq!((overlay.x, overlay.y), (600.0, 420.0));
}

#[test]
fn nested_absolute_boxes_use_the_immediate_parent_as_containing_block() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    for position in [None, Some("relative"), Some("absolute")] {
        let mut tree = serde_json::json!({
            "key": "root", "style": { "alignItems": "flex-start" }, "children": [{
                "key": "panel",
                "style": { "left": 80, "top": 60, "width": 300, "height": 200 },
                "children": [{
                    "key": "inner",
                    "style": {
                        "left": 30, "top": 20, "width": 120, "height": 80,
                        "borderWidth": 4, "padding": 12
                    },
                    "children": [{
                        "key": "badge", "style": {
                            "position": "absolute", "right": 10, "bottom": 6,
                            "width": 20, "height": 10
                        }
                    }]
                }]
            }]
        });
        if let Some(position) = position {
            tree["children"][0]["style"]["position"] = position.into();
        }
        commit(&mut ui, serde_json::from_value(tree).unwrap(), &assets, now);
        ui.draw(&mut assets, now);
        for (id, expected) in [
            ("/root/panel", (80.0, 60.0, 300.0, 200.0)),
            ("/root/panel/inner", (110.0, 80.0, 120.0, 80.0)),
            ("/root/panel/inner/badge", (196.0, 140.0, 20.0, 10.0)),
        ] {
            let rect = ui.nodes[ui.index[id]].rect;
            assert_eq!(
                (rect.x, rect.y, rect.w, rect.h),
                expected,
                "{id}: {position:?}"
            );
        }
        let inner = ui.nodes[ui.index["/root/panel/inner"]].layout_id.unwrap();
        let badge = ui.nodes[ui.index["/root/panel/inner/badge"]]
            .layout_id
            .unwrap();
        assert_eq!(ui.layout_tree.hoisted_children(inner).unwrap(), &[badge]);
    }
}

#[test]
fn anchored_absolute_overlays_keep_descendants_in_parent_coordinates() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let mut tree: super::super::desc::NodeDesc = serde_json::from_value(serde_json::json!({
        "key": "root", "children": [{
            "key": "panel", "style": {
                "position": "absolute", "left": 200, "top": 100,
                "width": 400, "height": 200
            }, "children": [{
                "key": "overlay", "anchor": { "x": 0.5, "y": 0.5 },
                "style": {
                    "position": "absolute", "left": "50%", "top": "50%",
                    "width": 80, "height": 40
                }, "children": [{
                    "key": "button",
                    "style": {
                        "position": "absolute", "left": 5, "top": 6,
                        "width": 10, "height": 8
                    }
                }]
            }]
        }]
    }))
    .unwrap();
    tree.children[0].children[0].children[0].on_click = Some(Handler {
        generation: 1,
        index: 7,
    });
    commit(&mut ui, tree, &assets, now);
    ui.draw(&mut assets, now);
    let overlay = ui.nodes[ui.index["/root/panel/overlay"]].rect;
    assert_eq!((overlay.x, overlay.y), (360.0, 180.0));
    let button = ui.nodes[ui.index["/root/panel/overlay/button"]].rect;
    assert_eq!((button.x, button.y), (365.0, 186.0));
    ui.pointer_moved(Some((370.0, 190.0)));
    assert_eq!(
        ui.click_target(),
        Some(Handler {
            generation: 1,
            index: 7
        })
    );
}

#[test]
fn text_measurement_subtracts_margins_and_padding_once() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let text = "This sentence wraps over several lines when its content width is constrained.";
    let tree = serde_json::from_value(serde_json::json!({
        "key": "root", "style": { "alignItems": "flex-start" }, "children": [
            { "key": "panel", "style": { "width": 200, "flexDirection": "column" },
                "children": [{ "key": "margined", "t": "text", "text": text,
                    "style": { "margin": { "left": 20, "right": 20 }, "padding": 10 }
                }]
            },
            { "key": "sized", "t": "text", "text": text,
                "style": { "width": 160, "padding": 10 }
            }
        ]
    }))
    .unwrap();
    commit(&mut ui, tree, &assets, now);
    ui.draw(&mut assets, now);
    let margined = ui.nodes[ui.index["/root/panel/margined"]].rect;
    let sized = ui.nodes[ui.index["/root/sized"]].rect;
    assert_eq!(margined.x, 20.0);
    assert_eq!(margined.w, 160.0);
    assert_eq!(margined.h, sized.h);
    assert!(margined.h > 60.0, "the fixture must wrap");
}

#[test]
fn clearing_last_absolute_child_of_retained_container_does_not_panic() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let with_bg = serde_json::from_value(serde_json::json!({
        "key": "root",
        "style": { "position": "absolute", "left": 0, "top": 0, "right": 0, "bottom": 0 },
        "children": [{
            "key": "scene",
            "style": { "position": "absolute", "left": 0, "top": 0, "right": 0, "bottom": 0 },
            "children": [{
                "key": "bg:room",
                "t": "image",
                "src": "images/masks/clouds.png",
                "style": { "position": "absolute", "left": 0, "top": 0, "right": 0, "bottom": 0 }
            }]
        }]
    }))
    .unwrap();
    commit(&mut ui, with_bg, &assets, now);
    ui.draw(&mut assets, now);

    // Clearing the scene (as resetScene()/endGame() does) leaves the retained
    // container empty after removing its last out-of-flow child.
    let empty_scene: super::super::desc::NodeDesc = serde_json::from_value(serde_json::json!({
        "key": "root",
        "style": { "position": "absolute", "left": 0, "top": 0, "right": 0, "bottom": 0 },
        "children": [{
            "key": "scene",
            "style": { "position": "absolute", "left": 0, "top": 0, "right": 0, "bottom": 0 },
            "children": []
        }]
    }))
    .unwrap();
    commit(&mut ui, empty_scene.clone(), &assets, now);
    assert_matches_fresh(&mut ui, empty_scene, &mut assets, now);
}

#[test]
fn hiding_container_or_ancestor_while_removing_absolute_child_does_not_panic() {
    let (mut ui, mut assets) = setup();
    let now = Instant::now();
    let visible = serde_json::from_value(serde_json::json!({
        "key": "root",
        "children": [{
            "key": "wrapper",
            "children": [{
                "key": "panel",
                "style": { "width": 200, "height": 100 },
                "children": [
                    { "key": "badge", "style": { "position": "absolute", "left": 4, "top": 4, "width": 20, "height": 20 } },
                    { "key": "keep", "style": { "width": 50, "height": 50 } }
                ]
            }]
        }]
    }))
    .unwrap();
    commit(&mut ui, visible, &assets, now);
    ui.draw(&mut assets, now);

    // Hide the ancestor via display: none while removing the hoisted child.
    let hidden_ancestor: super::super::desc::NodeDesc = serde_json::from_value(serde_json::json!({
        "key": "root",
        "children": [{
            "key": "wrapper",
            "style": { "display": "none" },
            "children": [{
                "key": "panel",
                "style": { "width": 200, "height": 100 },
                "children": [
                    { "key": "keep", "style": { "width": 50, "height": 50 } }
                ]
            }]
        }]
    }))
    .unwrap();
    commit(&mut ui, hidden_ancestor.clone(), &assets, now);
    assert_matches_fresh(&mut ui, hidden_ancestor, &mut assets, now);
}
