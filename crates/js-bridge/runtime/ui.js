import { emit, native, on, onFlush, profile } from "deflorta/core";
import { parseMarkup } from "deflorta/text";
import {
  createElement,
  createRenderer,
  hostComponent,
  setComponentScheduler,
} from "deflorta/components";

export {
  Fragment,
  createElement,
  useState,
  useReducer,
  useRef,
  useMemo,
  useCallback,
  useEffect,
} from "deflorta/components";

export const theme = {
  font: null,
  accent: "#e8a8c8",
  text: "#f3f1f5",
  mutedText: "#ffffffaa",
  panel: "#10121bdd",
  panelBorder: "#ffffff1f",
  menuBackground: "#07070cec",
  button: "#ffffff14",
  buttonHover: "#ffffff30",
  dialogueSize: 25,
  nameSize: 27,
  uiSize: 22,
  radius: 12,
};

export const FILL = Object.freeze({
  position: "absolute",
  left: 0,
  top: 0,
  right: 0,
  bottom: 0,
});

export function View({ children, style, hover, onPress, ...props } = {}) {
  return {
    t: "box",
    ...props,
    onClick: onPress,
    style: mergeStyle(style),
    hover: mergeStyle(hover),
    children,
  };
}

export function Grid({ columns, style, ...props }) {
  return View({
    ...props,
    style: { gridColumns: columns, ...mergeStyle(style) },
  });
}

export function ScrollView({ style, ...props } = {}) {
  return View({
    ...props,
    style: {
      overflow: "scroll",
      flexDirection: "column",
      ...mergeStyle(style),
    },
  });
}

export function Text({ children, style, hover, onPress, ...props } = {}) {
  return {
    t: "text",
    text: textContent(children),
    ...props,
    onClick: onPress,
    style: mergeStyle(style),
    hover: mergeStyle(hover),
  };
}

export function RichText({ children, style, hover, onPress, ...props } = {}) {
  style = mergeStyle(style);
  return {
    t: "text",
    spans: parseMarkup(textContent(children), { baseSize: style?.fontSize })
      .spans,
    ...props,
    onClick: onPress,
    style,
    hover: mergeStyle(hover),
  };
}

export function Image({ style, hover, onPress, ...props }) {
  return {
    t: "image",
    ...props,
    onClick: onPress,
    style: mergeStyle(style),
    hover: mergeStyle(hover),
  };
}

export function Video({ style, hover, onPress, ...props }) {
  return {
    t: "video",
    ...props,
    onClick: onPress,
    style: mergeStyle(style),
    hover: mergeStyle(hover),
  };
}

export function Slider({
  min = 0,
  max = 1,
  onValueChange,
  style,
  hover,
  ...props
}) {
  return {
    t: "slider",
    ...props,
    min,
    max,
    onChange: onValueChange,
    style: mergeStyle(style),
    hover: mergeStyle(hover),
  };
}

export function TextInput({ value, onChangeText, style, hover, ...props }) {
  return {
    t: "input",
    ...props,
    value: String(value ?? ""),
    onInput: onChangeText,
    style: {
      padding: { top: 8, right: 12, bottom: 8, left: 12 },
      radius: 8,
      background: "#00000066",
      borderWidth: 1,
      borderColor: "#ffffff33",
      ...mergeStyle(style),
    },
    hover: { borderColor: theme.accent, ...mergeStyle(hover) },
  };
}

export function Pressable({
  children,
  onPress,
  style,
  hover,
  disabled,
  ...props
}) {
  return View({
    style: {
      padding: { top: 10, right: 24, bottom: 10, left: 24 },
      radius: 8,
      background: theme.button,
      justifyContent: "center",
      alignItems: "center",
      color: disabled ? "#ffffff55" : theme.text,
      ...mergeStyle(style),
    },
    hover: disabled
      ? undefined
      : {
          background: theme.buttonHover,
          color: "#ffffff",
          ...mergeStyle(hover),
        },
    ...props,
    onPress: disabled ? undefined : onPress,
    focusable: !disabled && (props.focusable ?? true),
    disabled: !!disabled,
    children,
  });
}

// Native element constructors use no hooks; the renderer calls them directly.
for (const fn of [
  View,
  Grid,
  ScrollView,
  Text,
  RichText,
  Image,
  Video,
  Slider,
  TextInput,
  Pressable,
]) {
  hostComponent(fn);
}

function mergeStyle(style) {
  if (!Array.isArray(style)) return style || undefined;
  return Object.assign({}, ...style.map(mergeStyle));
}

function textContent(children) {
  if (children == null || typeof children === "boolean") return "";
  if (Array.isArray(children)) return children.map(textContent).join("");
  if (typeof children !== "string" && typeof children !== "number") {
    throw new Error("Text and RichText children must be strings or numbers");
  }
  return String(children);
}

const screens = new Map();
let shown = [];
let showSeq = 0;
let dirty = true;
let instant = false;
let hidden = false;
let tooltipText = null;
let tooltipObserved = false;
let sceneLayer = () => null;
const exits = {};
const renderer = createRenderer();
setComponentScheduler(invalidate);

function screenRoot(name) {
  return `root/children/${JSON.stringify(["key", `screen:${name}`])}`;
}

export function screen(name, render, options = {}) {
  screens.set(name, {
    render,
    z: options.z ?? 0,
    modal: !!options.modal,
    keys: options.keys ?? {},
  });
  invalidate();
}

export function showScreen(name, props = {}) {
  shown = shown.filter((s) => s.name !== name);
  shown.push({ name, props, seq: ++showSeq });
  shown.sort(
    (a, b) =>
      (screens.get(a.name)?.z ?? 0) - (screens.get(b.name)?.z ?? 0) ||
      a.seq - b.seq,
  );
  invalidate();
  emit("screensChanged");
}

export function hideScreen(name) {
  const before = shown.length;
  shown = shown.filter((s) => s.name !== name);
  if (shown.length !== before) {
    renderer.unmount(screenRoot(name));
    invalidate();
    emit("screensChanged");
  }
}

export function isShown(name) {
  return shown.some((s) => s.name === name);
}

export function shownScreens(filter = () => true) {
  return shown
    .filter((s) => filter(s.name))
    .map(({ name, props }) => ({ name, props }));
}

export function replaceScreens(list, filter = () => true) {
  shown = shown.filter((entry) => {
    if (!filter(entry.name)) return true;
    renderer.unmount(screenRoot(entry.name));
    return false;
  });
  for (const { name, props } of list) showScreen(name, props);
  invalidate();
  emit("screensChanged");
}

export function screenProps(name) {
  return shown.find((s) => s.name === name)?.props;
}

export function invalidate() {
  dirty = true;
}

export function markInstant() {
  instant = true;
  dirty = true;
}

export function exitWith(key, spec) {
  exits[key] = spec;
}

export function setSceneLayer(fn) {
  sceneLayer = fn;
  invalidate();
}

export function setUiHidden(value) {
  hidden = value;
  invalidate();
}

export function isUiHidden() {
  return hidden;
}

export function isScreenBlocked(name) {
  if (hidden) return true;
  const index = shown.findIndex((s) => s.name === name);
  if (index < 0) return true;
  for (let i = shown.length - 1; i > index; i--) {
    if (screens.get(shown[i].name)?.modal) return true;
  }
  return false;
}

export function tooltip() {
  tooltipObserved = true;
  return tooltipText;
}

// Signatures of the last committed tree, to send unchanged subtrees by reference.
let committed = null;

/**
 * Replaces subtrees equal to `previous` with `{ key, unchanged: true }`, so the
 * engine reuses its copy instead of reading them again. Subtrees with callbacks
 * are always sent: each commit registers its own handlers.
 *
 * A node object committed before is the output of a component that kept it
 * (see `reuse` in the renderer), so it is referenced without being read.
 * Others are compared by signature strings, so objects mutated after a commit
 * still compare correctly. Nodes are updated in place; replaced children are
 * added to `replaced` as `[children, index, child]` to be restored.
 */
function compact(node, previous, replaced) {
  const { children, key } = node;
  if (previous?.node === node && previous.clean && key != null) {
    return { node: { key, unchanged: true }, record: previous, same: true };
  }
  // Keys are compared as identities, so long generated keys stay out of signatures.
  node.children = undefined;
  node.key = undefined;
  const sig = signature(node);
  node.key = key;
  let same = sig !== null && previous?.sig === sig;
  let clean = sig !== null;
  const ids = [];
  const records = [];
  if (children?.length) {
    same &&= previous.ids.length === children.length;
    for (let i = 0; i < children.length; i++) {
      const child = children[i];
      // Native node identity: the key, or the position of an unkeyed child.
      const id = child.key ?? i;
      const earlier =
        previous &&
        (previous.ids[i] === id ? previous.records[i] : find(previous, id));
      const result = compact(child, earlier, replaced);
      ids.push(id);
      records.push(result.record);
      clean &&= result.record.clean;
      same &&= result.same && previous.ids[i] === id;
      if (result.node !== child) {
        replaced.push([children, i, child]);
        children[i] = result.node;
      }
    }
  } else {
    same &&= previous.ids.length === 0;
  }
  node.children = children;
  const record = { sig, ids, records, index: null, node, clean };
  if (same && key != null)
    return { node: { key, unchanged: true }, record, same };
  return { node, record, same: false };
}

/** The record of a reordered child, by native identity. */
function find(record, id) {
  record.index ??= new Map(record.ids.map((id, i) => [id, i]));
  const i = record.index.get(id);
  return i === undefined ? undefined : record.records[i];
}

/** Node properties as JSON, or null when they include a callback. */
function signature(props) {
  for (const key in props) {
    if (typeof props[key] === "function") return null;
  }
  try {
    return JSON.stringify(props);
  } catch {
    return null;
  }
}

function renderRoot() {
  tooltipObserved = false;
  const children = [sceneLayer()];
  if (!hidden) {
    for (const entry of shown) {
      const def = screens.get(entry.name);
      if (!def) continue;
      const content = createElement(def.render, {
        ...entry.props,
        key: `screen:${entry.name}`,
      });
      if (def.modal) {
        children.push(
          View({
            key: `screen:${entry.name}`,
            style: FILL,
            onPress: () => {},
            focusable: false,
            modal: true,
            children: content,
          }),
        );
      } else {
        children.push(content);
      }
    }
  }
  return View({
    key: "root",
    style: { ...FILL, fontFamily: theme.font ?? undefined },
    onPress: (e) => emit("backgroundClick", e),
    focusable: false,
    children,
  });
}

onFlush(() => {
  let passes = 0;
  while (dirty) {
    if (++passes > 25)
      throw new Error("Too many UI updates; check effect dependencies");
    dirty = false;
    // Temporarily hiding the interface retains mounted screen state.
    const retainedRoots = hidden
      ? shown.map(({ name }) => screenRoot(name))
      : [];
    const tree = profile.zone("js.ui.render", () =>
      renderer.render(renderRoot(), retainedRoots),
    );
    const options = { instant, exits: { ...exits } };
    const base = committed;
    const replaced = [];
    let generation = null;
    let record;
    try {
      const compacted = profile.zone("js.ui.compact", () =>
        compact(tree, base?.record, replaced),
      );
      record = compacted.record;
      if (base) {
        generation = native.ui.commit(compacted.node, {
          ...options,
          base: base.generation,
        });
      }
    } finally {
      // Components may return these nodes again, so they must stay complete.
      for (const [children, i, child] of replaced) children[i] = child;
    }
    // Another commit replaced the base, so its nodes cannot be referenced.
    generation ??= native.ui.commit(tree, options);
    committed = { generation, record };
    instant = false;
    for (const k of Object.keys(exits)) delete exits[k];
    renderer.commit();
  }
});

on("click", (event) => {
  if (hidden) {
    setUiHidden(false);
    return;
  }
  if (event.button !== "left") emit("backgroundClick", event);
  else event.handler?.(event);
});

on("handler", (event) => {
  event.handler?.(event.value);
  invalidate();
});

on("tooltip", (event) => {
  const next = event.text ?? null;
  if (next === tooltipText) return;
  tooltipText = next;
  if (tooltipObserved) invalidate();
});

// Installed by story.js after this module initializes, avoiding an import
// cycle while letting screen-specific gamepad keys take precedence.
let gamepadInput = () => false;
export function setGamepadInput(handler) {
  gamepadInput = handler;
}

on("key", (event) => {
  const gamepad = event.key.startsWith("Gamepad");
  if (gamepad && !event.down) return gamepadInput(event);
  if (!event.down) return;
  if (event.key === "F6") return;
  if (hidden) {
    setUiHidden(false);
    return true;
  }
  for (let i = shown.length - 1; i >= 0; i--) {
    const def = screens.get(shown[i].name);
    if (!def) continue;
    const handler = def.keys[event.key];
    if (handler) {
      handler(event);
      return true;
    }
    if (def.modal) return gamepad ? gamepadInput(event, true) : true;
  }
  if (gamepad) return gamepadInput(event);
});
