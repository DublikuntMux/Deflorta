declare module "deflorta" {
  export interface Language {
    /** Translation id (`tl/<id>.json`); null is the language the script is written in. */
    id: string | null;
    name: string;
  }

  export interface Config {
    /** Save directory name; must be unique per game. */
    id: string;
    title: string;
    /** Shown in logs and stored in saves. */
    version?: unknown;
    /** Virtual resolution; layout happens in these units and is scaled to the window. */
    width: number;
    height: number;
    /** Default font family, loaded from the game's fonts/ directory. */
    font: string;
    /** Characters per second for dialogue; 0 shows text instantly. */
    textSpeed: number;
    /** Delay between lines while skipping, in milliseconds. */
    skipDelay: number;
    clearColor: Color;
    autosave?: boolean;
    /** Continuous window redraws with `frame` events. Disabled by default. */
    frameEvents?: boolean;
    /** Desktop Rich Presence; null disables it. Use an application ID, never a bot token. */
    discord?: DiscordConfig | null;
    languages?: Language[];
    menuBackground?: string;
    /** Main menu background video (loops). */
    menuVideo?: string;
    [option: string]: unknown;
  }

  export const config: Config;
  /** Updates the configuration. Call at the top level of main.js. */
  export function configure(options: Partial<Config>): void;

  export interface DiscordConfig {
    /** Discord Developer Portal application ID, supplied as a decimal string. */
    applicationId: string;
  }

  export interface DiscordActivity {
    /** Optional text fields contain 2..128 UTF-8 bytes. */
    details?: string | null;
    state?: string | null;
    /** Developer Portal asset keys or image URLs; 1..256 UTF-8 bytes. */
    largeImage?: string | null;
    largeText?: string | null;
    smallImage?: string | null;
    smallText?: string | null;
    /** Unix timestamp in seconds; use Math.floor(Date.now() / 1000). */
    startTimestamp?: number | null;
  }

  /** Desktop Discord integration. Updates replace the previous activity. */
  export const discord: Readonly<{
    setActivity(activity: DiscordActivity): void;
    clearActivity(): void;
  }>;

  /**
   * Tracy profiler instrumentation for game scripts.
   * When built without the `tracy` feature, `enabled` is false and calls are no-ops.
   */
  export const profile: Readonly<{
    readonly enabled: boolean;
    /** Measures `fn` as a named Tracy CPU zone and returns its result. */
    zone<T>(name: string, fn: () => T): T;
    /** Emits a timestamped message on the Tracy timeline. */
    message(text: string): void;
    /** Records a numeric sample on a named Tracy plot. */
    plot(name: string, value: number): void;
  }>;

  /** Logs at info level (shown under `deflorta::js`). */
  export function log(...values: unknown[]): void;

  /** Calls `fn` after `ms` milliseconds; returns an id for clearTimer. */
  export function setTimer(ms: number, fn: () => void): number;
  export function clearTimer(id: number): void;

  export interface StorageEntry {
    name: string;
    /** Milliseconds since the Unix epoch. */
    modified: number;
  }

  /** Per-game JSON storage in the user data directory. Names: letters, digits, `-`, `_`. */
  export const storage: Readonly<{
    /** Reads the session snapshot, including queued writes. */
    read<T = unknown>(name: string): T | null;
    /** Queues atomic disk persistence; failures report through the error event. */
    write(name: string, value: unknown): void;
    /** Removes a snapshot entry and queues deletion; returns whether it existed. */
    remove(name: string): boolean;
    list(): StorageEntry[];
  }>;

  /** Reads a text file from the game, or null if it does not exist. */
  export function readText(path: string): string | null;

  /** Stable desktop controller names; left-stick directions use a dead zone. */
  export type GamepadKey =
    | "GamepadSouth"
    | "GamepadEast"
    | "GamepadNorth"
    | "GamepadWest"
    | "GamepadC"
    | "GamepadZ"
    | "GamepadLeftTrigger"
    | "GamepadLeftTrigger2"
    | "GamepadRightTrigger"
    | "GamepadRightTrigger2"
    | "GamepadSelect"
    | "GamepadStart"
    | "GamepadMode"
    | "GamepadLeftThumb"
    | "GamepadRightThumb"
    | "GamepadDPadUp"
    | "GamepadDPadDown"
    | "GamepadDPadLeft"
    | "GamepadDPadRight"
    | "GamepadLeftStickUp"
    | "GamepadLeftStickDown"
    | "GamepadLeftStickLeft"
    | "GamepadLeftStickRight";

  export interface KeyEvent {
    type: "key";
    /** Character text, stable named key (Space is " "), or a GamepadKey. */
    key: string;
    down: boolean;
    /** Keyboard repeat or held gamepad direction (400 ms delay, 100 ms interval). */
    repeat: boolean;
    ctrl: boolean;
    shift: boolean;
    alt: boolean;
    /** Typewriter text is still appearing. */
    revealing: boolean;
  }

  export interface ClickEvent {
    type: "click";
    handler: ((event: ClickEvent) => void) | null;
    button: "left" | "right" | "middle" | string;
    revealing: boolean;
  }

  export interface WheelEvent {
    type: "wheel";
    dy: number;
    revealing: boolean;
  }

  export interface HandlerEvent {
    type: "handler";
    handler: (value?: number | string) => void;
    value?: number | string;
  }

  export interface TooltipEvent {
    type: "tooltip";
    text: string | null;
  }

  export interface TimerEvent {
    type: "timer";
    id: number;
  }

  export interface EngineEvents {
    boot: { type: "boot" };
    quit: { type: "quit" };
    revealed: { type: "revealed" };
    /** Interval between successful window presentations, from a monotonic clock.
     * Headless simulation does not emit this event. Requires `frameEvents: true`.
     */
    frame: { type: "frame"; frameMs: number };
    key: KeyEvent;
    click: ClickEvent;
    wheel: WheelEvent;
    handler: HandlerEvent;
    tooltip: TooltipEvent;
    /** Clicks that no element handled, and non-primary buttons. */
    backgroundClick: ClickEvent;
    error: unknown;
  }

  export type EngineEvent =
    | EngineEvents[Exclude<keyof EngineEvents, "backgroundClick" | "error">]
    | TimerEvent
    | { type: "storageError"; message: string };

  /**
   * Subscribes to an engine event. Returning `true` stops later listeners.
   * Returns a function that unsubscribes.
   */
  export function on<K extends keyof EngineEvents>(
    type: K,
    fn: (event: EngineEvents[K]) => boolean | void,
  ): () => void;
  export function on(
    type: string,
    fn: (event: any) => boolean | void,
  ): () => void;

  export interface NativeModules {
    log(
      level: "error" | "warn" | "info" | "debug" | "trace",
      message: string,
    ): void;
    connect(dispatch: (event: EngineEvent) => void, flush: () => void): void;
    readonly files: Readonly<{ readText(path: string): string | null }>;
    readonly storage: Readonly<{
      /** Reads the session snapshot, including queued writes. */
      read(name: string): string | null;
      /** Queues atomic disk persistence; failures report through the error event. */
      write(name: string, text: string): void;
      /** Removes a snapshot entry and queues deletion; returns whether it existed. */
      remove(name: string): boolean;
      list(): StorageEntry[];
    }>;
    readonly timers: Readonly<{
      set(id: number, ms: number): void;
      clear(id: number): void;
    }>;
    readonly discord: Readonly<{
      setActivity(activity: DiscordActivity): void;
      clearActivity(): void;
    }>;
    readonly profile: Readonly<{
      enabled(): boolean;
      zone<T>(name: string, fn: () => T): T;
      message(text: string): void;
      plot(name: string, value: number): void;
    }>;
    readonly notifications: Readonly<{
      create(message: string, options: NotificationOptions): number;
      update(id: number, message: string, options: NotificationOptions): void;
      dismiss(id: number): void;
    }>;
    readonly app: Readonly<{
      /** Operating system of the running engine (e.g. "android", "linux", "windows", "macos"). */
      platform(): string;
      configure(config: Config): void;
      fullscreen(on: boolean): void;
      selfVoicing(on: boolean): void;
      quit(): void;
    }>;
    readonly audio: Readonly<{
      music(
        music: { file: string; loop?: boolean; volume?: number } | null,
        fade?: { fadeIn?: number; fadeOut?: number },
      ): void;
      sound(file: string, volume?: number): void;
      /** Plays a voice line (stopping the previous one); null stops voice. */
      voice(file: string | null): void;
      volume(channel: "music" | "sound" | "voice", value: number): void;
    }>;
    readonly ui: Readonly<{
      /**
       * Shows a native tree and returns its generation. Nodes `{ key, unchanged: true }`
       * reuse the node with that identity from the commit with generation `base`; when
       * another commit followed it, nothing is committed and the result is null.
       */
      commit(
        tree: NativeElement,
        options?: {
          instant?: boolean;
          exits?: Record<string, Animation | null | undefined>;
          base?: number;
        },
      ): number | null;
      /** Shows typewriter text up to the next click-wait. */
      revealSkip(): void;
      /** Feeds a key through native focus handling, then screen/story bindings. */
      key(key: string, down?: boolean, repeat?: boolean): void;
      preload(images: string[]): void;
      /** Captures a save thumbnail now, or with `after`, once the next tree is shown. */
      captureThumbnail(after?: boolean): void;
      saveThumbnail(name: string): void;
      deleteThumbnail(name: string): void;
    }>;
  }

  export const native: Readonly<NativeModules>;

  export interface Span {
    text: string;
    b?: boolean;
    i?: boolean;
    u?: boolean;
    s?: boolean;
    color?: Color;
    size?: number;
    font?: string;
    ruby?: string;
    /** Pause in seconds before the text continues ({w=0.5}). */
    wait?: number;
    /** Wait for a click ({w}, {p}). */
    click?: boolean;
    /** Everything before this marker appears instantly ({fast}). */
    fast?: boolean;
  }

  /** Parses text tags (`{b}`, `{color=#f88}`, `{w}`, …) into spans. */
  export function parseMarkup(
    markup: unknown,
    options?: { baseSize?: number },
  ): { spans: Span[]; noWait: boolean };
  export function plainText(markup: unknown): string;
  export function translations(
    language: string,
    table: Record<string, string | null>,
  ): void;
  /** Translates into the current language (unchanged when untranslated). */
  export function _(source: string): string;
  export function missingTranslations(): string[];

  /** `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`. */
  export type Color = string;
  /** Virtual pixels, `"50%"`, `"12px"` or `"auto"`. */
  export type Dimension = number | `${number}%` | `${number}px` | "auto";
  /** Named box edges in virtual pixels; omitted sides default to zero. */
  export interface EdgeInsets {
    top?: number;
    right?: number;
    bottom?: number;
    left?: number;
  }
  /** A number applies to all sides; an object sets individual sides. */
  export type Edges = number | EdgeInsets;
  /** Fraction of the image's size placed at its layout position. */
  export interface Anchor {
    x: number;
    y: number;
  }
  /** Fractional crop rectangle within an image. */
  export interface Crop {
    x: number;
    y: number;
    width: number;
    height: number;
  }
  export type Alignment =
    | "flex-start"
    | "flex-end"
    | "center"
    | "stretch"
    | "baseline"
    | "space-between"
    | "space-around"
    | "space-evenly";
  export type Ease =
    "linear" | "ease" | "easein" | "easeout" | "easeinout" | "bounce";

  export interface Style {
    display?: "flex" | "grid" | "none";
    position?: "relative" | "absolute";
    left?: Dimension;
    top?: Dimension;
    right?: Dimension;
    bottom?: Dimension;
    width?: Dimension;
    height?: Dimension;
    minWidth?: Dimension;
    minHeight?: Dimension;
    maxWidth?: Dimension;
    maxHeight?: Dimension;
    padding?: Edges;
    margin?: Edges;
    gap?: number;
    flexDirection?: "row" | "column" | "row-reverse" | "column-reverse";
    flexWrap?: "nowrap" | "wrap";
    flexGrow?: number;
    flexShrink?: number;
    justifyContent?: Alignment;
    alignItems?: Alignment;
    alignSelf?: Alignment;
    /** Number of equal grid columns (implies `display: "grid"`). */
    gridColumns?: number;
    gridRows?: number;
    overflow?: "visible" | "hidden" | "scroll";
    background?: Color;
    radius?: number;
    borderWidth?: number;
    borderColor?: Color;
    opacity?: number;
    scale?: number;
    /** Degrees. */
    rotate?: number;
    /** Slider track fill. */
    fillColor?: Color;
    thumbColor?: Color;
    thumbSize?: number;
    scrollbarColor?: Color;
    // Inherited text properties.
    color?: Color;
    fontSize?: number;
    lineHeight?: number;
    fontFamily?: string;
    fontWeight?: number | "normal" | "bold";
    italic?: boolean;
    textAlign?: "left" | "center" | "right" | "justify";
    textShadow?: { color: Color; x?: number; y?: number };
  }

  export type Mask =
    | { kind: "image"; src: string; ramp?: number }
    | { kind: "wipe"; dir?: "left" | "right" | "up" | "down"; ramp?: number }
    | { kind: "pixellate"; size?: number };

  /** An enter/exit/move animation: starting (enter) or final (exit) values. */
  export interface Animation {
    dur: number;
    ease?: Ease;
    opacity?: number;
    x?: number;
    y?: number;
    scale?: number;
    rotate?: number;
    mask?: Mask;
  }

  export interface ElementProps {
    /** Stable identity across renders (animations, layout caches, focus). */
    key?: string;
    style?: Style;
    /** Style overrides while hovered or focused. */
    hover?: Style;
    onClick?: (event: ClickEvent) => void;
    tooltip?: string | null;
    /** Accessible control name. Defaults to text content or image alt text. */
    label?: string;
    /** Politely announce changes to this subtree through the screen reader. */
    live?: boolean;
    focusable?: boolean;
    autofocus?: boolean;
    enter?: Animation;
    exit?: Animation;
    move?: Animation;
    transform?: Atl | null;
  }

  export interface BoxElement extends ElementProps {
    t: "box";
    children: NativeElement[];
    startAtEnd?: boolean;
  }

  export interface TextElement extends ElementProps {
    t: "text";
    text?: string;
    spans?: Span[];
    /** Typewriter speed in characters per second. */
    cps?: number;
    /** Shows the hovered element's tooltip, updated natively without re-rendering. */
    tooltipText?: boolean;
  }

  export type Fit = "fill" | "cover" | "contain";

  export interface ImageElement extends ElementProps {
    t: "image";
    src: string;
    /** Describe the image or button action; "" marks a decorative image. */
    alt?: string;
    hoverSrc?: string;
    fit?: Fit;
    /** Point placed at the image's position: { x: 0.5, y: 1 } is bottom center. */
    anchor?: Anchor;
  }

  export interface VideoElement extends ElementProps {
    t: "video";
    src: string;
    loop?: boolean;
    onEnd?: () => void;
    fit?: Fit;
  }

  export interface SliderElement extends ElementProps {
    t: "slider";
    value: number;
    onChange: (value: number) => void;
    min: number;
    max: number;
    step?: number;
  }

  export interface InputElement extends ElementProps {
    t: "input";
    value: string;
    onInput: (text: string) => void;
    onSubmit?: (text: string) => void;
    placeholder?: string;
    maxLength?: number;
  }

  /** The node with this identity in the commit that `native.ui.commit` names as its base. */
  export interface UnchangedElement {
    key: string;
    unchanged: true;
  }

  export type NativeElement =
    | BoxElement
    | TextElement
    | ImageElement
    | VideoElement
    | SliderElement
    | InputElement
    | UnchangedElement;

  export interface ComponentElement {
    readonly $$typeof: symbol;
    readonly type: Component<any>;
    readonly props: Record<string, any>;
    readonly key?: string | number;
  }
  export type Element = NativeElement | ComponentElement;
  /** Nested arrays and fragments are supported; empty children are skipped. */
  export type Child =
    Element | string | number | Child[] | null | undefined | boolean;
  export type Component<P = {}> = (props: P) => Child;
  export type TextChild =
    string | number | TextChild[] | null | undefined | boolean;
  export type StyleProp = Style | StyleProp[] | null | undefined | false;
  export interface UIProps extends Omit<
    ElementProps,
    "key" | "style" | "hover" | "onClick"
  > {
    key?: string | number;
    style?: StyleProp;
    hover?: StyleProp;
    onPress?: (event: ClickEvent) => void;
  }
  export interface ViewProps extends UIProps {
    children?: Child;
    startAtEnd?: boolean;
    disabled?: boolean;
  }
  export interface TextProps extends UIProps {
    children?: TextChild;
    cps?: number;
    tooltipText?: boolean;
  }
  export interface ImageProps extends UIProps {
    src: string;
    alt?: string;
    hoverSrc?: string;
    fit?: Fit;
    anchor?: Anchor;
  }
  export interface VideoProps extends UIProps {
    src: string;
    loop?: boolean;
    onEnd?: () => void;
    fit?: Fit;
  }
  export interface SliderProps extends UIProps {
    value: number;
    onValueChange: (value: number) => void;
    min?: number;
    max?: number;
    step?: number;
  }
  export interface TextInputProps extends UIProps {
    value: string;
    onChangeText: (value: string) => void;
    onSubmit?: (value: string) => void;
    placeholder?: string;
    maxLength?: number;
  }

  export interface Theme {
    font: string | null;
    accent: Color;
    text: Color;
    mutedText: Color;
    panel: Color;
    panelBorder: Color;
    menuBackground: Color;
    button: Color;
    buttonHover: Color;
    dialogueSize: number;
    nameSize: number;
    uiSize: number;
    radius: number;
  }

  /** Colors and sizes used by the default screens. */
  export const theme: Theme;
  /** Absolute positioning that fills the parent. */
  export const FILL: Readonly<Style>;

  export function View(props: ViewProps): BoxElement;
  /** A grid with `columns` equal columns. */
  export function Grid(props: ViewProps & { columns: number }): BoxElement;
  /** A vertical container that scrolls with the wheel and focus. */
  export function ScrollView(props: ViewProps): BoxElement;
  export function Text(props: TextProps): TextElement;
  /** Text with text tags (`{b}`, `{color=…}`, `{ruby=…}`, …). */
  export function RichText(props: TextProps): TextElement;
  export function Image(props: ImageProps): ImageElement;
  export function Video(props: VideoProps): VideoElement;
  export function Slider(props: SliderProps): SliderElement;
  export function TextInput(props: TextInputProps): InputElement;
  export function Pressable(props: ViewProps): BoxElement;

  export function Fragment(props: {
    children?: Child;
    key?: string | number;
  }): Child;
  export function createElement<P>(
    type: Component<P>,
    props: P | null,
    ...children: Child[]
  ): ComponentElement;
  export type StateSetter<S> = (value: S | ((previous: S) => S)) => void;
  /** Local UI state; setters schedule rendering automatically. Use store for saved story state. */
  export function useState<S>(initial: S | (() => S)): [S, StateSetter<S>];
  export function useState<S = undefined>(): [
    S | undefined,
    StateSetter<S | undefined>,
  ];
  export function useReducer<S, A>(
    reducer: (state: S, action: A) => S,
    initial: S,
  ): [S, (action: A) => void];
  export function useReducer<S, A, I>(
    reducer: (state: S, action: A) => S,
    initial: I,
    init: (value: I) => S,
  ): [S, (action: A) => void];
  /** Runs after native commits; cleanup runs before changed dependencies and on unmount. */
  export function useEffect(
    effect: () => void | (() => void),
    deps?: readonly unknown[],
  ): void;
  export function useRef<T>(initial: T): { current: T };
  /**
   * Recomputes the value when dependencies change. A memoized element keeps its
   * rendered output until its dependencies or the state inside it change, even
   * across `invalidate()`.
   */
  export function useMemo<T>(factory: () => T, deps?: readonly unknown[]): T;
  export function useCallback<T extends (...args: any[]) => any>(
    callback: T,
    deps?: readonly unknown[],
  ): T;

  export interface ScreenOptions {
    /** Stacking order; higher is on top. */
    z?: number;
    /** Blocks clicks and keys from reaching lower screens. */
    modal?: boolean;
    /** Key handlers active while the screen is shown. */
    keys?: Record<string, (event: KeyEvent) => void>;
  }

  /** Props passed to the `"say"` screen. */
  export interface SayScreenProps {
    /** Speaker metadata, or null for narration or a menu prompt. */
    who: Who | null;
    /** Source dialogue string; translate with `_()` when rendering. */
    what: string;
    /** Typewriter speed in characters per second (0 for instant). */
    cps: number;
    /** Unique checkpoint ID; include in the typewriter text element's `key`. */
    revealKey: number;
    /** Voice file passed in `SayOptions`, if any. */
    voice?: string;
    [prop: string]: unknown;
  }

  /** One selectable option in `ChoiceScreenProps` or `NvlScreenProps.items`. */
  export interface ChoiceScreenItem {
    /** Source choice label; translate with `_()` when rendering. */
    text: string;
    /** Selects this choice and resumes the story. */
    select: () => void;
  }

  /** Props passed to the `"choice"` screen. */
  export interface ChoiceScreenProps {
    items: ChoiceScreenItem[];
  }

  /** One line displayed on the `"nvl"` screen. */
  export interface NvlLine {
    who: { name: string | null; color?: Color } | null;
    /** Source dialogue string; translate with `_()` when rendering. */
    what: string;
  }

  /** Props passed to the `"nvl"` screen. */
  export interface NvlScreenProps {
    lines: NvlLine[];
    /** Typewriter speed in characters per second (0 for instant). */
    cps: number;
    /** Unique checkpoint ID; include in the latest line's `key`. */
    revealKey: number;
    /** Present during an NVL `menu()`. */
    items?: ChoiceScreenItem[];
    /** Voice file passed in `SayOptions`, if any. */
    voice?: string;
    [prop: string]: unknown;
  }

  /** Props passed to the `"input"` screen. */
  export interface InputScreenProps {
    /** Speaker asking the question, or null. */
    who: Who | null;
    /** Source prompt string; translate with `_()` when rendering. */
    question: string;
    value: string;
    maxLength: number;
    submit: (value: string) => void;
  }

  /** Props passed to the `"movie"` screen. */
  export interface MovieScreenProps {
    src: string;
    /** Call when playback finishes to resume the story. */
    end: () => void;
  }

  export type GameMenuPage = "main" | "save" | "load" | "prefs" | (string & {});

  /** Props passed to the `"game_menu"` screen. */
  export interface GameMenuScreenProps {
    page: GameMenuPage;
  }

  /** Props passed to the `"confirm"` screen. */
  export interface ConfirmScreenProps {
    /** Translated confirmation message. */
    message: string;
    yes: () => void;
  }

  /** Props passed to the `"error"` screen. */
  export interface ErrorScreenProps {
    message: string;
  }

  export interface QuickMenuScreenProps {}
  export interface HistoryScreenProps {}
  export interface MainMenuScreenProps {}
  export interface TooltipScreenProps {}

  /** Props received by each built-in screen. */
  export interface BuiltInScreenProps {
    say: SayScreenProps;
    nvl: NvlScreenProps;
    choice: ChoiceScreenProps;
    input: InputScreenProps;
    movie: MovieScreenProps;
    quick_menu: QuickMenuScreenProps;
    history: HistoryScreenProps;
    main_menu: MainMenuScreenProps;
    game_menu: GameMenuScreenProps;
    confirm: ConfirmScreenProps;
    tooltip: TooltipScreenProps;
    error: ErrorScreenProps;
  }

  /**
   * Defines or replaces a screen. Replacing a built-in screen such as `say`,
   * `nvl`, `choice`, `input`, `movie`, `history`, `quick_menu`, `main_menu`,
   * `game_menu`, `confirm`, `tooltip`, or `error` restyles the game.
   *
   * Story screen props contain source strings (`say.what`, `choice.items[].text`,
   * `input.question`); translate them with `_()` when rendering a custom screen.
   * `say` and `nvl` receive `revealKey`, a unique checkpoint ID to use in the
   * typewriter text element's key, so repeated lines reveal independently.
   */
  export function screen<K extends keyof BuiltInScreenProps>(
    name: K,
    render: Component<BuiltInScreenProps[K]>,
    options?: ScreenOptions,
  ): void;
  export function screen<P = any>(
    name: string,
    render: Component<P>,
    options?: ScreenOptions,
  ): void;
  export function showScreen<K extends keyof BuiltInScreenProps>(
    name: K,
    ...args: keyof BuiltInScreenProps[K] extends never
      ? [props?: BuiltInScreenProps[K]]
      : [props: BuiltInScreenProps[K]]
  ): void;
  export function showScreen(name: string, props?: unknown): void;
  export function hideScreen(name: string): void;
  export function isShown(name: string): boolean;
  /** Names and props of shown screens accepted by `filter`, bottom to top. */
  export function shownScreens(
    filter?: (name: string) => boolean,
  ): { name: string; props: any }[];
  /** Replaces every shown screen accepted by `filter` with `list`. */
  export function replaceScreens(
    list: { name: string; props?: unknown }[],
    filter?: (name: string) => boolean,
  ): void;
  export function screenProps<K extends keyof BuiltInScreenProps>(
    name: K,
  ): BuiltInScreenProps[K] | undefined;
  export function screenProps<P = any>(name: string): P | undefined;
  /** Re-renders external state such as store/theme; hook setters already schedule rendering. */
  export function invalidate(): void;
  /** Tooltip of the hovered or focused element, or null. */
  export function tooltip(): string | null;
  export type NotificationState = "info" | "loading" | "success" | "error";

  export interface NotificationOptions {
    /** Plain message by default; loading shows an animated spinner. */
    state?: NotificationState;
    /** Seconds until dismissal, or null to keep it open. Defaults to 2; loading defaults to null. */
    duration?: number | null;
  }

  export interface NotificationUpdate extends NotificationOptions {
    message?: string;
  }

  export interface NotificationHandle {
    readonly id: number;
    /** Updates this notification and restarts its lifetime. A new state uses its default duration. */
    update(changes: NotificationUpdate): void;
    /** Dismisses only this notification. Repeated calls are harmless. */
    dismiss(): void;
  }

  /** Creates a centered notification pill, separate from saved story screens. */
  export function notify(
    message: string,
    options?: NotificationOptions,
  ): NotificationHandle;

  /** Places the image's anchor at xalign/yalign of the screen. */
  export interface Position {
    xalign: number;
    yalign: number;
    zoom?: number;
    /** Degrees. */
    rotate?: number;
  }

  export const left: Readonly<Position>;
  export const center: Readonly<Position>;
  export const right: Readonly<Position>;
  export const truecenter: Readonly<Position>;
  export const offscreenleft: Readonly<Position>;
  export const offscreenright: Readonly<Position>;
  export function at(
    xalign: number,
    yalign?: number,
    extra?: { zoom?: number; rotate?: number },
  ): Position;

  type AnimationValues = Omit<Animation, "dur" | "ease">;

  /** How elements enter (`in`: starting values) and leave (`out`: final values). */
  export interface Transition {
    dur: number;
    ease?: Ease;
    in?: AnimationValues;
    out?: AnimationValues;
    /** Slides a shown image to its new position instead. */
    move?: boolean;
  }

  export function dissolve(dur?: number): Transition;
  export function fade(dur?: number): Transition;
  export function moveinleft(dur?: number): Transition;
  export function moveinright(dur?: number): Transition;
  export function moveoutleft(dur?: number): Transition;
  export function moveoutright(dur?: number): Transition;
  export function zoomin(dur?: number): Transition;
  /** Slides a shown image to its new position: `show(name, { at, with: move() })`. */
  export function move(dur?: number, ease?: Ease): Transition;
  /** Reveals in the order of the mask image's brightness (dark first). */
  export function imageDissolve(
    mask: string,
    dur?: number,
    ramp?: number,
  ): Transition;
  export function wipeleft(dur?: number): Transition;
  export function wiperight(dur?: number): Transition;
  export function wipeup(dur?: number): Transition;
  export function wipedown(dur?: number): Transition;
  export function pixellate(dur?: number, size?: number): Transition;

  export interface TransformProps {
    x?: number;
    y?: number;
    opacity?: number;
    scale?: number;
    rotate?: number;
    /** Fractional crop rectangle. */
    crop?: Crop;
  }

  export type TransformStep =
    | { set: TransformProps }
    | { dur: number; ease?: Ease; to: TransformProps }
    | { pause: number }
    | { parallel: TransformStep[][] }
    | { repeat: boolean | number; steps: TransformStep[] };

  export interface Transform {
    steps: TransformStep[];
  }

  /** An immutable ATL-style animation program; each method returns a new program. */
  export class Atl {
    constructor(steps?: TransformStep[]);
    readonly steps: TransformStep[];
    set(props: TransformProps): Atl;
    tween(dur: number, props: TransformProps, ease?: Ease): Atl;
    linear(dur: number, props: TransformProps): Atl;
    ease(dur: number, props: TransformProps): Atl;
    easeIn(dur: number, props: TransformProps): Atl;
    easeOut(dur: number, props: TransformProps): Atl;
    bounce(dur: number, props: TransformProps): Atl;
    pause(seconds: number): Atl;
    after(program: Atl): Atl;
    /** Repeats the program `times` times, or forever. */
    repeat(times?: number | true): Atl;
    toJSON(): Transform;
  }

  export function atl(): Atl;
  export function parallel(...programs: Atl[]): Atl;
  export function shake(strength?: number, dur?: number): Atl;
  export function bob(height?: number, period?: number): Atl;
  export function scale(factor?: number): Atl;

  /**
   * Declares an image. The first word of the name is its tag: showing
   * "eileen happy" replaces a shown "eileen …". Undeclared names resolve to
   * `images/<name>.png`.
   */
  export function image(
    name: string,
    src: string,
    options?: { zoom?: number },
  ): void;

  export type Layer =
    | { src: string }
    | { group: string; options: Record<string, string>; default?: string }
    | { attribute: string; src: string };

  export function layeredImage(
    tag: string,
    layers: Layer[],
    options?: { zoom?: number },
  ): void;

  export interface ShowOptions {
    at?: Position;
    with?: Transition;
    zorder?: number;
    /** A transform program, or null to remove the current one. */
    transform?: Atl | null;
  }

  /** Shows an image, replacing the image with the same tag. `-attribute` removes a layered attribute. */
  export function show(name: string, options?: ShowOptions): void;
  export function hide(name: string, options?: { with?: Transition }): void;
  /** Clears the scene, optionally showing a background, and hides the dialogue window. */
  export function scene(
    name?: string | null,
    options?: { with?: Transition },
  ): void;
  export function preload(...names: string[]): void;

  /** Background music; saved with the scene. */
  export const music: Readonly<{
    play(
      file: string,
      options?: {
        loop?: boolean;
        fadeIn?: number;
        fadeOut?: number;
        volume?: number;
      },
    ): void;
    stop(options?: { fadeOut?: number }): void;
  }>;

  /** One-shot sound effects; skipped while fast-forwarding a load or rollback. */
  export const sound: Readonly<{
    play(file: string, options?: { volume?: number }): void;
  }>;

  /** Game variables; augment to type them. Must stay JSON-serializable. */
  export interface Store {
    [key: string]: any;
  }
  /** Data shared by all playthroughs; augment to type it. */
  export interface Persistent {
    [key: string]: any;
  }

  export const store: Store;
  /**
   * Declares default store values, applied when a new game starts, and returns
   * `store` typed by them: `const store = defaults({ trust: 0 })`. Call it once
   * per group of variables; declaring a key twice throws.
   *
   * Types are inferred from the values. Annotate the result to allow unions,
   * such as variables that start as `null` or hold one of several strings:
   *
   * ```js
   * /** @type {{ mood: "calm" | "angry", partner: string | null }} *\/
   * const store = defaults({ mood: "calm", partner: null });
   * ```
   */
  export function defaults<T extends object>(values: T): T;
  export const persistent: Persistent;
  export function savePersistent(): void;

  export interface Prefs {
    textSpeed: number | null;
    autoForward: boolean;
    /** Seconds before auto-forward advances. */
    autoDelay: number;
    musicVolume: number;
    soundVolume: number;
    voiceVolume: number;
    /** Keep voice playing into the next line. */
    voiceSustain: boolean;
    /** Read dialogue and controls with the system speech service (F6 toggles). */
    selfVoicing: boolean;
    skipUnseen: boolean;
    fullscreen: boolean;
    language: string | null;
  }

  export const prefs: Prefs;
  /** Saves and applies `prefs`. */
  export function savePrefs(): void;
  /** Switches the language; null is the language the script is written in. */
  export function setLanguage(language: string | null): void;

  /** A random number in [0, 1) that replays identically after loading and rollback. */
  export function random(): number;
  /** A random integer in [min, max]. */
  export function randInt(min: number, max: number): number;

  /** Declares a label. `"start"` begins a new game; `"splashscreen"` runs at boot. */
  export function label(
    name: string,
    fn: (...args: any[]) => Promise<unknown> | unknown,
  ): void;
  /** Transfers control to another label, ending the current one. */
  export function jump(name: string): never;
  /** Ends the story and returns to the main menu, as when the last label finishes. */
  export function end(): never;
  /** Runs another label and returns when it finishes. */
  export function call(name: string, ...args: unknown[]): Promise<unknown>;

  export interface Who {
    name: string | null;
    color?: Color;
    /** Lines go to the full-screen NVL page. */
    nvl?: boolean;
    [prop: string]: unknown;
  }

  export interface SayOptions {
    voice?: string;
    [prop: string]: unknown;
  }

  /** A speaker: `await eileen("Hi!")` or ``await eileen`Hi!` ``. */
  export interface Speaker {
    (text: string, options?: SayOptions): Promise<void>;
    (strings: TemplateStringsArray, ...values: unknown[]): Promise<void>;
    readonly who: Who;
    /** `menu()` with the prompt spoken by this character. */
    menu<const T = string>(
      prompt: string | null,
      choices: Choice<T>[],
      options?: Omit<MenuOptions, "who">,
    ): Promise<T>;
    menu<const T = string>(
      choices: Choice<T>[],
      options?: Omit<MenuOptions, "who">,
    ): Promise<T>;
    /** `prompt()` with the question asked by this character. */
    prompt(
      question: string,
      options?: Omit<PromptOptions, "who">,
    ): Promise<string>;
  }

  /** Creates a speaker. Extra options reach custom say screens. */
  export function character(
    name: string | null,
    options?: { color?: Color; nvl?: boolean; [prop: string]: unknown },
  ): Speaker;
  export const nvlNarrator: Speaker;
  export function nvlClear(): void;
  /** Plays a voice file with the next line. */
  export function voice(file: string): void;

  export function say(text: string): Promise<void>;
  export function say(
    who: string | Who | null,
    text: string,
    options?: SayOptions,
  ): Promise<void>;

  /** Waits for `seconds`, or for a click when omitted. */
  export function pause(seconds?: number): Promise<void>;

  export interface Choice<T = string> {
    label: string;
    action: T;
    /** Hides the choice when supplied and falsy. */
    if?: unknown;
  }

  export interface MenuOptions {
    /**
     * Shows the prompt and choices on the NVL page. Defaults to the speaker's
     * `nvl`, otherwise to true while the NVL page has lines.
     */
    nvl?: boolean;
    /** Speaker of the prompt; `eileen.menu(…)` sets it. */
    who?: Who | null;
  }

  /**
   * Shows choice labels and resolves with the selected action. Literal actions
   * keep their types: choices with actions "yes" and "no" resolve to `"yes" | "no"`.
   */
  export function menu<const T = string>(
    choices: Choice<T>[],
    options?: MenuOptions,
  ): Promise<T>;
  export function menu<const T = string>(
    prompt: string | null,
    choices: Choice<T>[],
    options?: MenuOptions,
  ): Promise<T>;

  export interface PromptOptions {
    default?: string;
    maxLength?: number;
    allowEmpty?: boolean;
    /** Speaker of the question; `eileen.prompt(…)` sets it. */
    who?: Who | null;
  }

  /** Asks the player to type text; resolves with the trimmed answer. */
  export function prompt(
    question: string,
    options?: PromptOptions,
  ): Promise<string>;

  /** Plays a full-screen video until it ends or, if skippable, the player clicks. */
  export function playMovie(
    src: string,
    options?: { skippable?: boolean },
  ): Promise<void>;

  export interface Checkpoint<T> {
    kind: string;
    index: number;
    resolve(value?: T): void;
    cleanup: (() => void) | null;
    [prop: string]: unknown;
  }

  /**
   * Suspends the story until the player responds, for custom interactions.
   * With `record`, the resolved value is saved and replayed on load.
   */
  export function checkpoint<T = void>(
    kind: string,
    present: (pending: Checkpoint<T>) => void,
    options?: { record?: boolean; rollback?: boolean },
  ): Promise<T>;

  export function windowHide(): void;

  export interface HistoryEntry {
    who: { name: string | null; color?: Color } | null;
    what: string;
    voice?: string | null;
    choice?: boolean;
    root?: number;
    index: number;
  }

  export const history: HistoryEntry[];

  export function inGame(): boolean;
  export function isSkipping(): boolean;
  export function toggleSkip(on?: boolean): void;
  export function advance(): void;
  /** Starts a new game at `start` (default "start"). */
  export function newGame(start?: string): void;
  export function endGame(): void;
  export function rollback(): boolean;
  export function rollbackTo(entry: HistoryEntry): boolean;

  /** True when the story is waiting for the player and can be saved. */
  export function canSave(): boolean;
  /** Saves to a slot name (letters, digits, `-`, `_`), with a thumbnail by default. */
  export function saveGame(
    slot: string,
    options?: { thumbnail?: boolean },
  ): boolean;
  export function loadGame(slot: string): boolean;
  export function saveInfo(
    slot: string,
  ): { time: number; preview: string; thumbnail: string } | null;
  export function deleteSave(slot: string): void;
  export function quickSave(): boolean;
  export function quickLoad(): boolean;
  /** Saves to the oldest autosave slot. */
  export function autosave(options?: { now?: boolean }): boolean;

  export type ActionName =
    | "confirm"
    | "focusUp"
    | "focusDown"
    | "focusLeft"
    | "focusRight"
    | "skipHeld"
    | "advance"
    | "rollback"
    | "menu"
    | "history"
    | "skip"
    | "auto"
    | "hideUi"
    | "quickSave"
    | "quickLoad"
    | "fullscreen"
    | "selfVoicing";

  /** Keyboard and gamepad bindings; screen-specific keys take precedence. */
  export const keymap: Record<string, ActionName | string>;
  export const actions: Record<
    ActionName,
    (event?: KeyEvent | ClickEvent | WheelEvent) => void
  > &
    Record<string, (event?: unknown) => void>;
}

declare module "deflorta/core" {
  export {
    native,
    log,
    config,
    configure,
    discord,
    profile,
    setTimer,
    clearTimer,
    storage,
    readText,
    on,
  } from "deflorta";
  /** Calls listeners of `type`; returns true when one handled the event. */
  export function emit(type: string, event?: unknown): boolean;
  export function reportError(error: unknown): void;
  export function onFlush(fn: () => void): void;
}

declare module "deflorta/text" {
  export {
    parseMarkup,
    plainText,
    translations,
    _,
    missingTranslations,
  } from "deflorta";
  /** Switches the translation table (null: source language). */
  export function useLanguage(language: string | null): void;
}

declare module "deflorta/ui" {
  export {
    theme,
    FILL,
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
    Fragment,
    createElement,
    useState,
    useReducer,
    useEffect,
    useRef,
    useMemo,
    useCallback,
    screen,
    showScreen,
    hideScreen,
    isShown,
    shownScreens,
    replaceScreens,
    screenProps,
    invalidate,
    tooltip,
  } from "deflorta";
  export type {
    BuiltInScreenProps,
    ChoiceScreenItem,
    ChoiceScreenProps,
    ConfirmScreenProps,
    ErrorScreenProps,
    GameMenuPage,
    GameMenuScreenProps,
    HistoryScreenProps,
    InputScreenProps,
    MainMenuScreenProps,
    MovieScreenProps,
    NvlLine,
    NvlScreenProps,
    QuickMenuScreenProps,
    SayScreenProps,
    TooltipScreenProps,
  } from "deflorta";
  import type { Animation, Element } from "deflorta";
  /** The next commit skips enter/exit animations. */
  export function markInstant(): void;
  /** Plays `spec` when the element with `key` disappears in the next commit. */
  export function exitWith(key: string, spec: Animation | undefined): void;
  export function setSceneLayer(render: () => Element | null): void;
  /** Hides all screens until the next click or key. */
  export function setUiHidden(hidden: boolean): void;
  export function isUiHidden(): boolean;
}

declare module "deflorta/jsx-runtime" {
  export { Fragment } from "deflorta";
  import type { Component, ComponentElement } from "deflorta";
  export function jsx<P>(
    type: Component<P>,
    props: P,
    key?: string | number,
  ): ComponentElement;
  export const jsxs: typeof jsx;
  export namespace JSX {
    export type Element = import("deflorta").Element;
    export type ElementType = Component<any>;
    export interface ElementChildrenAttribute {
      children: {};
    }
    export interface IntrinsicAttributes {
      key?: string | number;
    }
  }
}

declare module "deflorta/scene" {
  export {
    image,
    layeredImage,
    left,
    center,
    right,
    truecenter,
    offscreenleft,
    offscreenright,
    at,
    dissolve,
    fade,
    moveinleft,
    moveinright,
    moveoutleft,
    moveoutright,
    zoomin,
    move,
    imageDissolve,
    wipeleft,
    wiperight,
    wipeup,
    wipedown,
    pixellate,
    Atl,
    atl,
    parallel,
    shake,
    bob,
    scale,
    show,
    hide,
    preload,
    music,
    sound,
  } from "deflorta";
  import type { Position, Transition, Atl } from "deflorta";

  export interface Sprite {
    tag: string;
    name: string;
    attrs?: string[];
    at: Position;
    zorder: number;
    transform?: ReturnType<Atl["toJSON"]> | null;
  }

  /** Serializable scene state, saved and rolled back with the store. */
  export const scene: {
    bg: string | null;
    sprites: Sprite[];
    music: { file: string; loop: boolean; volume: number } | null;
    nvl: {
      who: { name: string | null; color?: string } | null;
      what: string;
    }[];
  };
  export function resetScene(): void;
  export function restoreScene(data: unknown): void;
  export function setReplayCheck(fn: () => boolean): void;
  /** Clears the scene and optionally shows a background (keeps the dialogue window). */
  export function setScene(
    name?: string | null,
    options?: { with?: Transition },
  ): void;
  export function imageSources(name: string): string[];
}

declare module "deflorta/story" {
  export {
    store,
    defaults,
    persistent,
    savePersistent,
    prefs,
    savePrefs,
    setLanguage,
    random,
    randInt,
    label,
    jump,
    end,
    call,
    history,
    inGame,
    checkpoint,
    isSkipping,
    toggleSkip,
    character,
    nvlNarrator,
    voice,
    nvlClear,
    say,
    advance,
    pause,
    menu,
    prompt,
    playMovie,
    scene as sceneStatement,
    windowHide,
    newGame,
    endGame,
    rollback,
    rollbackTo,
    canSave,
    saveGame,
    loadGame,
    saveInfo,
    deleteSave,
    quickSave,
    quickLoad,
    autosave,
    keymap,
    actions,
  } from "deflorta";
  /** Text speed slider maximum; at this value text appears instantly. */
  export const INSTANT_SPEED: number;
  /** Characters per second for dialogue (0 = instant). */
  export function textSpeed(): number;
  /** Screens managed by the runtime; other shown screens are saved with the game. */
  export const SYSTEM_SCREENS: Set<string>;
  export const SAVE_VERSION: number;
  export const AUTOSAVE_SLOTS: number;
  export function setNoticeHandler(fn: (message: string) => void): void;
  export function setQuickNotice(fn: (message: string) => void): void;
  export function updatePromptValue(value: string): void;
}

declare module "deflorta/notifications" {
  export {
    notify,
    NotificationHandle,
    NotificationOptions,
    NotificationState,
    NotificationUpdate,
  } from "deflorta";
}

// Globals provided by the engine.
declare namespace JSX {
  type Element = import("deflorta/jsx-runtime").JSX.Element;
  type ElementType = import("deflorta/jsx-runtime").JSX.ElementType;
  type ElementChildrenAttribute =
    import("deflorta/jsx-runtime").JSX.ElementChildrenAttribute;
  type IntrinsicAttributes =
    import("deflorta/jsx-runtime").JSX.IntrinsicAttributes;
}

declare var console: {
  log(...values: unknown[]): void;
  info(...values: unknown[]): void;
  debug(...values: unknown[]): void;
  warn(...values: unknown[]): void;
  error(...values: unknown[]): void;
};
declare function setTimeout<A extends unknown[]>(
  fn: (...args: A) => void,
  ms?: number,
  ...args: A
): number;
declare function clearTimeout(id: number): void;
