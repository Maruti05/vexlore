# Third-party notices

Vexlore is MIT-licensed (see [LICENSE](LICENSE)). It also includes the following
third-party works.

## Material Icon Theme

The file-type logos under `crates/app/assets/icons/brand/` come from
[Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme)
and are used under the MIT licence below. The same notice is kept beside the icons in
`crates/app/assets/icons/brand/LICENSE-material-icon-theme.txt`. The logos are trademarks of
their respective projects and are used only to identify file types.

```
The MIT License (MIT)
Copyright (c) 2025 Material Extensions

Permission is hereby granted, free of charge, to any person obtaining a copy of this software
and associated documentation files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

## Runtime libraries

Vexlore uses two small MIT-licensed crates for native Windows integration:

- [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) reads drive capacity for the
  sidebar storage bars.
- [`window-vibrancy`](https://github.com/tauri-apps/window-vibrancy) applies the Windows 11
  DWM acrylic backdrop; it wraps the platform calls so Vexlore itself contains no `unsafe`.

Both are MIT licensed and their full source and licence text are pinned in `Cargo.lock` /
the Cargo registry.

## Rust crates

The full dependency tree and its licences are recorded in `Cargo.lock` and checked with
`cargo deny` (see [deny.toml](deny.toml)). Run `cargo deny check licenses` to reproduce the
report.
