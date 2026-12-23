# Cruor in Blood

The engine, written in Blood. There is no Rust tree: the code lives in
`src/` (engine modules) and `lanes/*-port` (complete ports, one lane per
historical crate). Nothing here compiles Rust.

## Working rules on this machine

- **Write long batches, then compile once.** The Blood compiler is
  self-hosted and LLVM-based; this machine has 15 GB of RAM shared with the
  whole OpenCode session. Aim for thousands of lines (several modules and their
  tests) per batch, and compile only at the end of a batch.
- **One compile at a time.** Use `tools/blood1` (it sets `BLOOD_JOBS=1` and
  caps each build at 5 GB in its own cgroup) and never run two Blood builds in
  parallel. At most **2 compile-heavy agents** at once. Build stores live
  under `/home` (e.g. `/home/jp/.cache/blood`), never `/tmp`: it is a 7.7 GB
  RAM-backed tmpfs.
- **Modularity.** One file, one responsibility: target 400 lines per file,
  hard cap 500. Split a module before growing it past the cap; generated
  data (font atlas) is the only exception.

## Layout

- `src/` - the engine (DOM, HTML, CSS, style, layout, paint, raster, PNG, font,
  navigation, browser UI, main).
- `fixtures/` - test pages.
- `tools/` - the font generator, the comparison harness and `blood1`.
- `lanes/` - isolated packages used to develop modules in parallel; their code
  is integrated into `src/` when green.
- `third_party/` - vendored `ui.*` packages (with the WebGPU headers and
  `libwgpu_native.so` the desktop window needs).

## Quick start

```sh
tools/blood1 check            # typecheck + ownership
tools/blood1 test             # 1905 test blocks
tools/blood1 build -o out     # native binary
tools/blood1 run -- fixtures/01-simple-article.html out.png 800
```

Desktop window (needs the clang wrapper that enables GNU inline asm and
`libwgpu_native`):

```sh
BLOOD_CC=/home/jp/.cache/cruor-deps/clang-wrap tools/blood1 build
./cruor --ui                    # local fixture
./cruor --ui https://example.com/
```

The gate is both `blood1 test` and `blood1 build`; a green test run alone does
not prove the binary builds.
