# packaging: user decisions

**Gathered:** 2026-12-04
**Spec:** `.specs/features/packaging/spec.md`
**Status:** All questions are answered. The spec is waiting for the user's approval.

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
