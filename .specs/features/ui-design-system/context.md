# ui-design-system: user decisions

2026-12-04. Answers to Q1-Q13 of the spec draft. The user's words are quoted; the numbering follows the summary the orchestrator sent.

1. "Checking frames" phase in core and in the batch bar: "Ok". Add `GroupRunState::Checking`.
2. Turning off suspect frames at the end, as the design shows: "Seguir o que nós determinamos, o design pode errar." Keep the product rule: only excluded frames can be re-included (Wizard AC 10 unchanged).
3. Output name: "Manter o atual." Keep A4 `<stem>_stack.tif`.
4. Button label: "Start Stacking é melhor." Adopt "Start stacking"; amend the Wizard AC 7 wording.
5. Groups appearing during grouping: "Manter como hoje". Groups install when grouping ends.
6. Parameter ranges and defaults: "Sim, o design é focado apenas em design, nós que determinamos o conteúdo." Use the core's ranges and defaults.
7. Metrics the core does not measure: "Mesma coisa, nós faremos do nosso jeito." Show the core's real metrics with a plain-language reason.
8. Phase 2 slots (preview, queue, GPU): "Não, isso fica pra depois." Layout only, no build.
9. Preferences: "Muito util ter o preferences para depois ajustar o nivel de paralelismo, etc... Pode fazer um modal vazio por enquanto mas deixa ele ali." Ship an empty Preferences modal, reachable from the toolbar, ready for later settings. The theme toggle is not required in it.
10. Hide "Focus stacking" while a batch runs: "Sim".
11. Minor differences ("3 TIFF" text, wizard greys, drag tilt), PNG exports and screenshots: "12 e 13. Aceito, vou instalar o grim." Accept the minor differences. The user installs `grim` for window captures; PNG exports of the artboards are expected from the user.

General rule from the user: the design binds the look; content and behaviour come from the product spec ("o design é focado apenas em design, nós que determinamos o conteúdo").

## Captures for the screens judge (2026-12-05)

`captures/claude-design/` held only the `.dc.html` artboards and no PNG exports. The orchestrator offered two options: the user exports PNGs, or the orchestrator renders the HTML headless. The user's answer: "Eu mando print". The user supplies screenshots of the artboards, saved as `captures/claude-design/<Artboard>.png`. The screens judge compares each running picture against them.

Update the same day. The user then said "Ah, usa o chromium fio", so the orchestrator rendered every artboard itself. The tool was headless Chrome, using the Claude Design runtime fetched from the user's design artifact as `support.js`. Each artboard rendered at its `$preview` size, which matches the design.md picture list, into `captures/claude-design/<Artboard>.png`.

The bar for the screens judge, in the user's words: "Lembrando que nada precisa ficar 100% igual, só tem que ficar no mesmo estilo". A running picture passes when it matches the capture's style: layout structure, tokens, type, components and states. Pixel-exact equality and identical sample data are not required.
