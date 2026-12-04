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
