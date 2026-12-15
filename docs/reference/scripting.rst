Story, scene, and engine API
============================

Import the API from ``"deflorta"``. This page is a compact reference; start
with :doc:`../guides/writing-stories` for examples. The
:download:`editor declarations <../../crates/js-bridge/runtime/deflorta.d.ts>`
contain complete types and additional exports. ``deflorta types`` refreshes
the declarations in a game project.

API objects ``native`` (including its modules), ``storage``, ``music``, and
``sound`` are frozen: call their methods rather than replacing them. Built-in
position constants and ``FILL`` are frozen too; use ``at(...)`` or a copied
object for a custom position or style. Game state and customization objects
(``store``, ``persistent``, ``prefs``, ``theme``, ``keymap``, and ``actions``)
remain mutable. Use ``configure(...)`` to apply configuration changes.

Story flow and state
--------------------

.. list-table::
   :header-rows: 1
   :widths: 45 55

   * - API
     - Purpose
   * - ``label(name, asyncFn)``
     - Declare a label. ``start`` begins a new game; ``splashscreen`` runs
       at boot.
   * - ``jump(name)``, ``await call(name)``
     - Transfer control, or run a label and return.
   * - ``await say(text)``, ``await say(who, text, { voice })``
     - Narration or dialogue, optionally with a voice recording.
   * - ``character(name, { color, nvl })``
     - Create a speaker callable with a string or a tagged template.
       ``eileen.menu(...)`` and ``eileen.prompt(...)`` take the same
       arguments as ``menu`` and ``prompt`` and show the character as the
       speaker of the question.
   * - ``end()``
     - End the story and return to the main menu, as when the last label
       finishes. Like ``jump``, it does not return.
   * - ``voice(file)``
     - Associate a recording with the next dialogue line.
   * - ``nvlNarrator``, ``nvlClear()``
     - Narrate in full-screen accumulating NVL mode, or clear its page.
       A character can use ``{ nvl: true }`` too.
   * - ``await menu(prompt?, choices, { nvl, who })``
     - Choices must be objects with ``label`` and ``action`` fields. The
       selected choice's ``action`` is returned, typed as the union of the
       literal actions. An optional ``if`` field controls whether a choice is
       visible. While the NVL page has lines, the prompt and choices appear on
       it; ``nvl`` overrides this. ``who`` names the prompt's speaker.
   * - ``await prompt(question, { default, maxLength, allowEmpty, who })``
     - Ask for text input and return the trimmed answer.
   * - ``await pause(seconds?)``
     - Wait for time, or for a click if no time is given.
   * - ``await playMovie(src, { skippable })``
     - Play a full-screen movie until it ends or is skipped.
   * - ``checkpoint(kind, present, { record, rollback })``
     - Build a custom interaction such as a minigame. ``present`` receives
       a checkpoint with ``resolve(value)``; recorded values replay on load.
   * - ``store``, ``defaults({...})``
     - JSON-serializable story state and defaults for a new game.
       ``defaults`` returns ``store`` typed by the declared values, so
       ``const store = defaults({ trust: 0 })`` gives checked access. A JSDoc
       ``@type`` on that constant declares unions such as ``string | null``.
       Call it as often as needed; declaring a key twice throws.
   * - ``persistent``, ``savePersistent()``
     - Data shared by all playthroughs and its explicit save operation.
   * - ``random()``, ``randInt(min, max)``
     - Deterministic randomness. ``random`` returns a number in [0, 1);
       integer endpoints are inclusive.
   * - ``history``
     - Dialogue backlog, oldest first.

.. _text-tags:

Text tags
---------

Tags work in dialogue, menus, and ``RichText``. Close formatting tags with
the corresponding closing tag, for example ``{color=#f88}text{/color}``.

.. list-table::
   :header-rows: 1
   :widths: 45 55

   * - Tag
     - Effect
   * - ``{b}``, ``{i}``, ``{u}``, ``{s}``
     - Bold, italic, underline, strikethrough.
   * - ``{color=#f88}``, ``{font=Name}``
     - Text color or font family.
   * - ``{size=32}``, ``{size=+4}``, ``{size=*1.5}``
     - Absolute, additive, or multiplied font size.
   * - ``{ruby=furigana}base{/ruby}``
     - Ruby annotation above base text.
   * - ``{w}``, ``{w=0.5}``
     - Wait for a click, or pause for seconds during text reveal.
   * - ``{p}``
     - Wait, then insert a line break.
   * - ``{nw}``
     - Advance automatically.
   * - ``{fast}``
     - Reveal preceding text instantly.
   * - ``{{``
     - Literal opening brace.

Images and positions
--------------------

.. list-table::
   :header-rows: 1
   :widths: 45 55

   * - API
     - Purpose
   * - ``image(name, src, { zoom })``
     - Declare an image. The first word of its name is its tag.
   * - ``layeredImage(tag, layers)``
     - Compose attribute groups. Select with ``show("eileen sad blush")``;
       remove an optional attribute with ``show("eileen -blush")``.
   * - ``scene(name?, { with })``
     - Clear the scene and optionally set a background.
   * - ``show(name, { at, with, zorder, transform })``
     - Show a sprite; another image with the same tag replaces it.
   * - ``hide(tag, { with })``
     - Remove a sprite.
   * - ``left``, ``center``, ``right``, ``truecenter``
     - Built-in anchor-based positions.
   * - ``offscreenleft``, ``offscreenright``
     - Positions outside the visible scene.
   * - ``at(x, y, { zoom, rotate })``
     - Custom anchor-based position.
   * - ``preload(...names)``
     - Decode images ahead of time.

Transitions and transforms
--------------------------

Pass transitions as ``with`` options:

.. code-block:: javascript

   scene("bg room", { with: dissolve(1) });
   show("eileen", { at: left, with: move() });

Available transition builders include ``dissolve``, ``fade``, ``moveinleft``,
``moveinright``, ``moveoutleft``, ``moveoutright``, and ``zoomin``.
``move(dur)`` animates a shown image to its new position.
``imageDissolve(mask, dur, ramp)``, ``wipeleft``, ``wiperight``, ``wipeup``,
``wipedown``, and ``pixellate(dur, size)`` use reveal masks.

A custom transition has ``dur``, ``ease``, ``in``, and ``out`` fields; the
last two can define ``opacity``, ``x``, ``y``, ``scale``, and ``rotate``.

ATL-style transforms build a program interpreted by the native engine:

.. code-block:: javascript

   atl().linear(1, { x: 50 }).ease(1, { y: -10 }).pause(0.5).repeat()

Transform properties include ``x``, ``y``, ``opacity``, ``scale``, ``rotate``,
and ``crop``. Crops use fractional bounds, for example
``crop: { x: 0.1, y: 0.2, width: 0.6, height: 0.7 }``.
Easing names include ``linear``, ``ease``, ``easeIn``,
``easeOut``, and ``bounce``. Use ``parallel(a, b)`` to combine programs,
or the ``shake()`` and ``bob()`` helpers.

Audio
-----

``music.play(file, { loop, fadeIn, fadeOut, volume })`` starts background
music; ``music.stop()`` stops it. Music is saved with the scene.
``sound.play(file)`` plays a one-shot effect, suppressed during load/rollback
replay. ``voice(file)`` sets the next line's voice recording.

Saves and game control
----------------------

.. list-table::
   :header-rows: 1
   :widths: 45 55

   * - API
     - Purpose
   * - ``canSave()``
     - Whether the story is waiting for the player and can be saved.
   * - ``saveGame(slot, { thumbnail })``, ``loadGame(slot)``
     - Save or load a named slot; return success. Thumbnails default to on.
       Slot names use letters, digits, hyphens, and underscores.
   * - ``saveInfo(slot)``
     - Return ``{ time, preview, thumbnail }``, or null for an empty slot.
   * - ``deleteSave(slot)``
     - Delete a slot and its thumbnail.
   * - ``quickSave()``, ``quickLoad()``, ``autosave()``
     - Quick-save/load, or save to the oldest autosave slot.
   * - ``rollback()``, ``rollbackTo(historyEntry)``
     - Replay to a previous checkpoint or backlog entry; return success.
   * - ``newGame(start?)``, ``endGame()``
     - Begin a game at ``start`` (default ``"start"``), or return to the
       main menu.
   * - ``advance()``, ``toggleSkip(on?)``, ``isSkipping()``, ``inGame()``
     - Advance the current interaction and manage/query play state.

The default save interface has nine manual pages plus autosave and quick-save
pages. Saves include thumbnails. When replay detects incompatible story
changes, recovery restarts the scene; removed labels or unsupported save
formats still prevent loading. See :ref:`replay-model`.

Configuration and services
--------------------------

Call ``configure(options)`` at module scope. ``config`` exposes the current
configuration. Common fields are:

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - Field
     - Meaning
   * - ``id``, ``title``, ``version``
     - Per-game save directory id, displayed title, and version stored in saves
       and logs. Android exports also use the version name.
   * - ``width``, ``height``
     - Virtual resolution, scaled and letterboxed to the window.
   * - ``font``
     - Default family loaded from the game's ``fonts/`` directory.
   * - ``textSpeed``
     - Dialogue characters per second; 0 reveals instantly.
   * - ``skipDelay``
     - Skip delay in milliseconds.
   * - ``clearColor``
     - Renderer clear color.
   * - ``autosave``
     - Set false to disable autosaves.
   * - ``languages``
     - Preferences language entries: ``{ id, name }``. Null id is the
       source language.
   * - ``menuBackground``, ``menuVideo``
     - Main-menu background image or looping movie.
   * - ``discord``
     - Desktop Discord Rich Presence configuration: ``{ applicationId }``.
       The application id is a decimal string. Null disables integration.

Discord Rich Presence
~~~~~~~~~~~~~~~~~~~~~

Create an application in the `Discord Developer Portal
<https://discord.com/developers/applications>`_, then use its application
id as a string. Rich Presence uses the locally running, signed-in Discord desktop
client; it requires no bot token, in-game login, or bundled Discord SDK. The implementation is
Rust and supports Linux, Windows, and macOS. Android and headless tests do not
publish presence. If Discord is unavailable, the game continues and the native
worker retries the connection automatically.
Activity updates are coalesced to at most one update every 15 seconds; clearing
activity takes effect immediately. Unavailable connections retry every five
seconds.

.. code-block:: javascript

   import { configure, discord } from "deflorta";

   configure({ discord: { applicationId: "1234567890123456789" } });
   discord.setActivity({
     details: "Reading chapter one",
     state: "At the station",
     largeImage: "cover",
     largeText: "My visual novel",
     startTimestamp: Math.floor(Date.now() / 1000),
   });

   // Hide presence while keeping the integration configured.
   discord.clearActivity();
   // Disconnect and disable integration entirely.
   configure({ discord: null });

Configuring Discord initially displays the application with an empty activity.
``setActivity(activity)`` replaces the previous activity, so omitted fields are
removed; ``clearActivity()`` hides it until the next update. Activity updates
are retained while Discord is disconnected and sent when it reconnects.
Optional ``details``, ``state``, ``largeText``, and ``smallText`` contain 2–128
UTF-8 bytes. ``largeImage`` and ``smallImage`` contain 1–256 UTF-8 bytes and name
assets registered in the Developer Portal or image URLs. ``startTimestamp``
is a non-negative integer Unix timestamp in seconds. Invalid configuration or
activity fields throw before changing the current configuration or activity.

Other services
~~~~~~~~~~~~~~

``prefs`` contains player preferences. Call ``savePrefs()`` to save and apply
changes. ``setLanguage(id)``, ``translations(language, table)``, and ``_(text)``
provide localization. ``keymap`` and ``actions`` customize input behavior.
Gamepad buttons use independent stable names such as ``GamepadSouth`` and
``GamepadDPadUp`` in these bindings and in screen-specific ``keys``. The
``confirm`` and ``focusUp``/``focusDown``/``focusLeft``/``focusRight`` actions
feed native focus handling; ``skipHeld`` handles both press and release.
``native.ui.key(name, down = true, repeat = false)`` feeds a key through the
same native and script path. See :doc:`controls` for all names and touch
gesture rules.

``on(event, fn)`` subscribes to an engine event and returns an unsubscribe
function. ``setTimer(ms, fn)`` and ``clearTimer(id)`` manage timers; global
``setTimeout(fn, ms)`` and ``clearTimeout(id)`` are available too.
``readText(path)`` reads game text files or returns null. ``storage`` provides
per-game JSON ``read``, ``write``, ``remove``, and ``list`` operations.
Reads and listings use a session snapshot and see queued writes immediately.
``write`` and ``remove`` queue disk persistence; ``remove`` returns whether
an entry existed in the snapshot. Disk failures are logged and reported to
``on("error", fn)``; the affected snapshot entry returns to its persisted
value unless a newer operation is pending. Normal shutdown finishes queued
writes. Changes made outside the engine are read on the next session.

``configure({ frameEvents: true })`` requests continuous window redraws and
enables ``on("frame", ({ frameMs }) => ...)``. ``frameMs`` is the monotonic
interval between successful window presentations in milliseconds; the first
presentation establishes the baseline. Disabling the option resets it.
Skipped surface acquisitions and headless simulation ticks do not emit frame
events. This measures presentation cadence, including VSync and CPU work,
rather than GPU execution time. The option is disabled by default.

``native`` exposes low-level ``app``, ``audio``, ``ui``, ``timers``, ``files``,
and ``storage`` modules, plus logging and runtime connection functions.
Examples are ``native.app.quit()`` and ``native.audio.voice(file)``.
Events and UI trees cross as direct JavaScript values; saves use JSON.
See :doc:`../architecture/runtime` for the boundary and callback lifetimes.
