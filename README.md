# fdlite

A minimal, fd-style file finder written in Rust. Not a replacement for
[`fd`](https://github.com/sharkdp/fd) — a teaching subset, about 500 lines
across four small modules, showing what you get when you stand on
[`walkdir`](https://crates.io/crates/walkdir),
[`ignore`](https://crates.io/crates/ignore) (the same crate fd and ripgrep
use for gitignore parsing), and [`regex`](https://crates.io/crates/regex).

![screenshot](assets/screenshot.png)

## What it does

```
fdlite <pattern> [path]
```

- Regex match against each entry's **filename** (not the full path).
- `--glob` / `-g` — parse the pattern as a glob (`*`, `?`, `[abc]`) instead.
- `--extension rs` / `-e rs` — filter by extension, combinable with a pattern.
- `--type f|d|l` / `-t` — only regular files, directories, or symlinks.
- `--hidden` / `-H` — include hidden entries (default: skip).
- `--no-gitignore` — stop reading `.gitignore` / `.ignore` / git excludes.
- `--depth N` / `-d` — limit recursion depth (0 = just the starting dir).
- `--exclude PAT` / `-E` — drop anything whose filename matches this glob.
  Repeatable.
- `--print0` / `-0` — NUL-terminate records for `xargs -0`.

Exit codes: `0` at least one match, `1` no matches, `2` bad pattern / bad
arguments / I/O error. Same convention as `fd` and `grep`.

## Try it in 30 seconds with Docker

```sh
git clone https://github.com/sen-ltd/fdlite && cd fdlite
docker build -t fdlite .

mkdir -p /tmp/demo/src/sub
echo a > /tmp/demo/src/hello.txt
echo b > /tmp/demo/src/README.md
echo c > /tmp/demo/src/sub/nested.txt
echo "*.log" > /tmp/demo/.gitignore
echo x > /tmp/demo/src/debug.log

docker run --rm -v /tmp/demo:/work fdlite '\.txt$' /work
# src/hello.txt
# src/sub/nested.txt

docker run --rm -v /tmp/demo:/work fdlite '' /work --extension md
# src/README.md

docker run --rm -v /tmp/demo:/work fdlite '' /work --type d
# src
# src/sub

docker run --rm -v /tmp/demo:/work fdlite '' /work --no-gitignore
# (includes debug.log)
```

The runtime image is around 10 MB (`alpine:3.20` + a stripped,
LTO-optimised musl binary).

## Build from source

```sh
cargo build --release
./target/release/fdlite --help
cargo test --release
```

Four runtime crates: `clap`, `walkdir`, `regex`, `ignore`. One dev
dependency: `tempfile`.

## Layout

```
src/
  cli.rs         # clap derive: all flags, one struct
  matcher.rs     # regex | glob dispatch, + extension filter
  walker.rs      # ignore-aware walk, type/exclude/depth filters
  formatter.rs   # \n or \0 separated output
  main.rs        # parse → options → walk → format → print
  lib.rs         # re-exports for integration tests
tests/
  integration.rs # builds a tmp tree, runs the real binary, asserts output
  matcher.rs     # extra pure-matcher tests
```

36 tests total (21 unit + 12 integration + 3 matcher).

## Why this exists, and what it is not

`fd` is one of the best-written Rust CLIs there is — fast, parallel,
colour-aware, smart-case by default, with an enormous set of niceties.
`fdlite` is not trying to match any of that. It is a teaching subset
that covers the 80% `fd` use case in ~500 lines so you can read the
whole thing in an afternoon and learn how `walkdir`, `ignore`, and
`regex` fit together.

If you want a production file finder, use `fd`. If you want to learn
how `fd` is put together, `fdlite` is a cheaper place to start.

## License

MIT © SEN 合同会社

<!-- sen-publish:links -->
## Links

- 📝 記事: https://sen.ltd/portfolio/articles/fdlite/
- 📝 dev.to: https://dev.to/sendotltd/reimplementing-fd-in-500-lines-of-rust-and-what-i-learned-about-the-crates-it-stands-on-54k8
<!-- /sen-publish:links -->
