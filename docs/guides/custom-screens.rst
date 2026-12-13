Build and customize screens
===========================

Screens are JSX function components rendered into native UI elements. JSX
works in both ``.js`` and ``.jsx`` files, including ``main.js``. Deflorta
compiles it automatically; no npm package or separate build step is needed.

Register a screen
-----------------

.. code-block:: jsx

   import {
     screen, showScreen, View, Text, Pressable, useState,
   } from "deflorta";

   function Counter({ title }) {
     const [count, setCount] = useState(0);
     return <View style={{ padding: 24, gap: 12, flexDirection: "column" }}>
       <Text>{title}: {count}</Text>
       <Pressable onPress={() => setCount(value => value + 1)}>
         <Text>Add one</Text>
       </Pressable>
     </View>;
   }

   screen("counter", Counter, { z: 20 });
   showScreen("counter", { title: "Clicks" });

``screen`` defines or replaces a screen. ``showScreen`` adds it to the stack
with props; ``hideScreen`` removes it, and ``isShown`` checks its visibility.
Use the ``z``, ``modal``, and ``keys`` registration options to control ordering,
modal behavior, and screen-specific input. Shown game screens are saved and
rolled back with the scene.

Replace a default screen
------------------------

Register your component under a default screen's name to replace it.
Change ``theme`` to adjust the colors and sizes used by the default screens, or
replace individual screens directly. Built-in prop interfaces
(``SayScreenProps``, ``ChoiceScreenProps``, ``NvlScreenProps``,
``InputScreenProps``, ``MovieScreenProps``, ``GameMenuScreenProps``,
``ConfirmScreenProps``, ``ErrorScreenProps``) are exported from ``"deflorta"``
and inferred automatically by ``screen(name, render, options)``.

.. list-table:: Built-in screens and their props
   :header-rows: 1
   :widths: 20 30 50

   * - Screen
     - Props interface
     - Fields
   * - ``say``
     - ``SayScreenProps``
     - ``who`` (``Who | null``), ``what`` (source string), ``cps``,
       ``revealKey``, plus any extra fields passed to ``say()``.
   * - ``choice``
     - ``ChoiceScreenProps``
     - ``items`` (array of ``{ text, select }``; ``text`` is a source string).
   * - ``nvl``
     - ``NvlScreenProps``
     - ``lines`` (array of ``{ who, what }``), ``cps``, ``revealKey``, and
       optional ``items`` during an NVL ``menu()``.
   * - ``input``
     - ``InputScreenProps``
     - ``question`` (source string), ``value``, ``maxLength``, ``submit(value)``.
   * - ``movie``
     - ``MovieScreenProps``
     - ``src``, ``end()``.
   * - ``game_menu``
     - ``GameMenuScreenProps``
     - ``page`` (``"main" | "save" | "load" | "prefs"``).
   * - ``confirm``
     - ``ConfirmScreenProps``
     - ``message`` (translated string), ``yes()``.
   * - ``error``
     - ``ErrorScreenProps``
     - ``message``.
   * - ``quick_menu``, ``history``, ``main_menu``, ``tooltip``
     - ``QuickMenuScreenProps``, ``HistoryScreenProps``, ``MainMenuScreenProps``,
       ``TooltipScreenProps``
     - No required props.

When replacing story screens (``say``, ``nvl``, ``choice``, ``input``):

* Translate source strings with ``_(source)`` (such as ``_(what)``,
  ``_(who.name)``, ``_(item.text)``, and ``_(question)``).
* Include ``revealKey`` in the typewriter text element's ``key`` (for example,
  ``key={`line:${revealKey}`}``) so identical consecutive lines still reveal
  independently.

.. code-block:: jsx

   import {
     FILL, Pressable, RichText, Text, View, _, screen, theme,
   } from "deflorta";

   screen(
     "say",
     ({ who, what, cps, revealKey }) => (
       <View
         key="say-window"
         live
         style={{
           position: "absolute",
           left: 80,
           right: 80,
           bottom: 36,
           minHeight: 160,
           padding: 24,
           gap: 8,
           flexDirection: "column",
           background: theme.panel,
           radius: 12,
         }}
       >
         {who?.name != null && (
           <Text style={{ color: who.color ?? theme.accent, fontWeight: 700 }}>
             {_(who.name)}
           </Text>
         )}
         <RichText key={`line:${revealKey}`} cps={cps}>
           {_(what)}
         </RichText>
       </View>
     ),
     { z: 10 },
   );

   screen(
     "choice",
     ({ items }) => (
       <View
         key="choice-list"
         style={{
           ...FILL,
           bottom: 220,
           flexDirection: "column",
           justifyContent: "center",
           alignItems: "center",
           gap: 12,
         }}
       >
         {items.map((item, i) => (
           <Pressable key={`choice-${i}`} onPress={item.select} style={{ width: 600 }}>
             <Text>{_(item.text)}</Text>
           </Pressable>
         ))}
       </View>
     ),
     { z: 20 },
   );

Manage component state
----------------------

``useState``, ``useReducer``, ``useEffect``, ``useRef``, ``useMemo``, and
``useCallback`` track state by component identity and dependencies.

* Call hooks unconditionally at the top of a component or custom hook.
* Define component functions outside render functions.
* Use stable ``key`` values in lists to preserve state when items reorder.
* Hook setters schedule rendering automatically. After changing external
  state a component reads, call ``invalidate()``; story functions already do so.
* Memoize expensive, mostly static content with ``useMemo(() => <Stage />, deps)``.
  The memoized element renders again only when ``deps`` or state inside it
  change, so list every external value it reads in ``deps``.
* Effects run after native commits. Cleanup runs before changed dependencies
  take effect and when the component unmounts.

Hiding a screen unmounts it. Temporarily hiding the entire interface preserves
its state. Hook state is local to the UI and is not saved or rolled back;
put story state in ``store``.

Layout and interactions
-----------------------

Use ``View`` for flexbox, ``Grid`` for grids, ``ScrollView`` for scrolling,
and ``Text`` or ``RichText`` for text. Interactive components include
``Pressable``, ``Slider``, ``TextInput``, and clickable ``Image`` elements.
``Video`` embeds a movie in a screen.

Styles use CSS-like property names. ``style`` and ``hover`` accept objects or
nested arrays, merged from left to right. Hover styles also apply to keyboard
and gamepad focus. Stable keys retain native layout caches, interaction state,
and animation state across commits. Paint and handler changes skip layout;
text and size changes invalidate affected nodes.

See :doc:`../reference/ui` for components, props, styles, and animation options.
Follow :doc:`accessibility` when naming image buttons, sliders, and text fields.
