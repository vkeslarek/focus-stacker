# packaging: user decisions

**Gathered:** 2026-12-04
**Spec:** `.specs/features/packaging/spec.md`
**Status:** Revision for dynamic linking (2026-12-05). Spec, design and tasks are redrafted and need re-approval. Q1-Q5 are answered (sections below); the plan puts the Windows zip first. The `**Approved**` lines in spec.md and tasks.md are not written yet.

---

## Feature Boundary

Focus Stacker ships as one executable per platform, Linux x86_64 and Windows x86_64, with every vendor library (LibRaw, libvips with GLib, OpenCV) linked in statically. Both executables are built on the user's Linux machine. The Windows executable ships in a portable zip.

---

## Implementation Decisions

The user's answers, verbatim and in order (2026-12-04, relayed by the orchestrator):

1. Formats, host and linking:
   > "Formato no Linux: executável direto. Formato no Windows: Zip portátil. Vamos deixar tudo simples. O Windows é compilado dentro do linux (inclusive o MEU linux pois ainda é um protótipo). Ligação estática pode ser uma boa, adoro isso. MacOS ainda não entra"
2. Answers to Q1-Q9 of the first draft:
   > "1. O código é público e sem licença ainda. Se eu colocar LGPL, posso linkar tudo estático? 2. Ja falei. 3. Ok por enquanto. 4. Sim, perfeito. 5. Não tenho VM mas tenho um windows, posso ir testando para ti 6. É pq no futuro podemos usar wgpu... Ainda não temos aceleração por gpu... 7. Não precisa 8. Não por enquanto, não está no github, é só um protótipo 9. Aprovado"
3. Correction:
   > "Ou seja, dá pra fazer TUDO estático"
4. Release versus debug, and the licence:
   > "Ok, sem problemas, compilar vai ser uma vez só em release, em debug pode tudo ser dinâmico... Cria o licencing LGPL-3 para mim"

### Formats
- Linux: a single executable that the user runs directly. There is no installer.
- Windows: a portable zip that holds a single `.exe`.
- "Vamos deixar tudo simples": take the option with fewer tools and steps.
- macOS is out of scope.

### Build host
- Windows is cross-compiled on Linux, on the user's own machine. There is no CI, because the repo is not on GitHub (Q8). There is no code signing (Q7).

### Linking
- Everything is static on both platforms, libvips included on Windows ("dá pra fazer TUDO estático").
- Static linking applies to release package builds only. The vendor libraries are built once and cached. Debug and dev builds stay dynamic, on the system's pkg-config libraries ("em debug pode tudo ser dinâmico").
- Fallback, used only if the static Windows libvips spike S4 fails: a single self-contained libvips DLL. This fallback goes back to the user before it is used.

### Licence
- The app's source is public, so static LGPL linking stays relinkable (Q1).
- The app is LGPL-3.0-or-later ("Cria o licencing LGPL-3 para mim"). The orchestrator writes `COPYING`, `COPYING.LESSER` and the Cargo `license` field. LibRaw is taken under its LGPL-2.1 option.
- None of this is legal advice.

### Platform floors
- Linux: the build host's glibc floor for now (Q3).
- Windows: Windows 10 22H2 and Windows 11, x64 (Q4).

### GPU
- The UI (gpui) needs a GPU: Vulkan on Linux, Direct3D 11 on Windows. Image processing stays on the CPU, and wgpu acceleration is a later feature (Q6, AD-006).

### Windows verification
- There is no VM and no Wine. The user tests by hand on their Windows PC ("tenho um windows, posso ir testando para ti"). Automated checks stay at build level.

### gpui patch
- Vendoring `gpui-pre-windows` with runtime shader compilation is approved (Q9: "Aprovado").

### Revision: dynamic linking (2026-12-05)

The user changed the linking decision after the release format became a tar.gz and a zip.
- The user's question: "Já que vamos usar um tar gz e um zip para as coisas, facilita muito empacotarmos as libs e linkar dinamicamente e foda-se. O que acha?"
- The orchestrator recommended dynamic linking with the libraries bundled, using prebuilt MSYS2 mingw-w64 DLLs on Windows.
- The user replied: "Confirma sim. Sobre as libs, depende daaaas versões. Se o MSYS2 bater certinho, beleza, senão vamos ter que ver"

The revision:
- **Release builds link dynamically on both platforms**, and the shared libraries ship inside the package. This replaces the static decision (AD-019).
- **Linux** ships a tar.gz. Its folder holds the executable and `lib/` with the bundled `.so` files, found through RPATH `$ORIGIN/lib`. The system keeps glibc, libstdc++, GPU drivers, X11/Wayland and fontconfig, per the allowlist.
- **Windows** ships a zip. It holds `focus-stacker.exe` and the DLLs beside it.
- **Windows DLL source:** prebuilt MSYS2 mingw-w64 packages, if their versions match what the project builds against: the libvips, LibRaw and OpenCV APIs used by the bindings and the build.rs probes. If they do not match, build those libraries ourselves with mingw, or pin older MSYS2 package versions from its archive. Which option applies is decided per library, from the version check.
- **The spec, design and tasks are re-approved** after this revision. The earlier approval covered the static plan.

### Agent's Discretion

- The cross toolchain (mingw-w64), the vendor recipes, the cache layout, the minimal libvips codec set, and the Windows cache and start folders. All are written in design.md and the spec's assumptions.

### Declined / Undiscussed Gray Areas → Assumptions

- None declined.

---

## Specific References

- "executável direto", "Zip portátil", "TUDO estático", "em debug pode tudo ser dinâmico".

---

## Deferred Ideas

- macOS build.
- CI on GitHub.
- Code signing.
- An older glibc floor.
- GPU processing through wgpu (AD-006).

### Toolchain installed (2026-12-05)

Q4 is answered. The user installed the UCRT toolchain and reported: "ming w64 ucrt64 instalado". The Windows target moves to UCRT, using Debian's `g++-mingw-w64-ucrt64`.

### Answers to Q1-Q3 (2026-12-05)

The user's words: "1. Pode usar 0.22.3, não acho que vá dar ruim. 2. Oxe, somos GPL-3! 3. Usar do debian"

- **Q1:** on Windows, LibRaw is MSYS2 UCRT64's 0.22.3 as it ships. Linux stays on Debian's 0.21.4. The version gap is accepted, and the bindings must build against both.
- **Q2:** GPL dependencies are accepted: fftw in libvips, and jbigkit in libtiff.
  - The distros' and MSYS2's libvips and libtiff ship as they are, and there are no minimal builds for licensing reasons.
  - The distributed binaries are therefore under GPL-3 terms.
  - The project's own source stays LGPL-3.0-or-later (`COPYING.LESSER`), which may be combined into a GPL-3 work.
  - The notices and the README state that the packages as a whole are GPL-3.
- **Q3:** on Linux, OpenCV is Debian's package as it ships.
- Q2 is confirmed in the user's words: "Mantém LGPL no código, pacote GPL-3 tá ok". The source stays LGPL-3.0-or-later, and the distributed packages are GPL-3 as a whole.

### Q5 and go-ahead (2026-12-05)

The user's words: "Segue o packing fio. Sem source empacotado, só preciso da version de windows para poder usar de verdade... Eu sei que preciso mas ainda não vou fazer release!"

- **Q5:** no source archive for now. The packages are for the user's own use, not a public release. The GPL-3 source obligation, a complete source archive per package, is deferred until the first public release. It is recorded as a precondition of any release.
- **Priority:** the Windows zip comes first, because the user needs it to use the app for real. The Linux package follows in the same feature.
- **Go-ahead:** the user approves executing the revised plan.
- **Wine (2026-12-05):** the user installed Wine for testing ("Instalei o wine para testar"). It can check the Windows zip on this machine before the user's walk on real Windows: the exe starts, the DLLs resolve, and `--version` and `--licenses` work. It does not replace the walk on real Windows, because the GPU path under Wine is not representative.

### AFK delegation (2026-12-05)

The user's words: "Vou ficar AFK, tu pode tomar as decisões. O objetivo aqui é sair com o zip. Pode tomar as decisões por mim e depois só me informa ok?"

The goal is the Windows zip. Until the user returns, the orchestrator decides every gray area: records each decision in tasks.md Handoff under "Settled mid-build", and reports them all when the user is back.
- Scope of the delegation, in the user's words: "E terminando o zip, continue a feature até o final. Não inicie outras". After the zip, finish the packaging feature: batch 4 (Linux), check_proofs, the Verifier, the closing gate. Start no other feature. The ui-design-system final verification and segmentation-models wait for the user.
