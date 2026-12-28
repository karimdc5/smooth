# Changing Smooth

Start with [docs/DESIGN.md](docs/DESIGN.md); it is short and says which rules must hold.

## Building

[Rust](https://rustup.rs) and the Visual Studio C++ build tools are all that is needed.

```
cargo build -p smooth-shell --profile fast     builds in seconds, runs like the release
target\fast\smooth.exe --try                   beside your taskbar, no keys taken
```

Please use `--try` while working. If you do hide the taskbar and something goes wrong, `smooth --restore` brings it back.

## Before you send a change

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

- Logic belongs in `core`, with a test. A bug that can be tested gets a test that failed before the fix.
- A change to a view comes with a picture: `smooth --render home out.png`, dark and light, and once with `pl`, since Polish texts are longer.
- Nothing may run while nothing happens. After a change to timers or animations, look at the processor time of an idle copy.
- Anything near the taskbar must survive `taskkill /F` at any moment.
- `unsafe` stays in `platform`, `compose` and the few window files of `shell`, close to the call that needs it.
- Texts of the interface go through `tr("…")`. English is the key; Polish is in `crates/core/src/pl.txt`, one line each. Another language is
  one more such file.
- New dependencies need a reason. There are few on purpose.

## Making a release

Versions are the year, the month and a number that starts at 1 again each month: `2026.12.1`, `2026.12.2`, `2027.1.1`. They go up by
themselves, and nobody takes them for those of the original project.

1. Write a section `## 2026.12.2` at the top of [CHANGELOG.md](CHANGELOG.md). It is the text of the release and what people read before they
   update. Use headings, lists and plain sentences; the program shows nothing else. What every version has to say, from the licence to the
   warning of Windows, is in [release-notes-end.md](.github/release-notes-end.md) and comes after it by itself.
2. Set the same version in `Cargo.toml`, and run `cargo check` so that `Cargo.lock` follows. Commit, and push it to `main`.
3. `tools\release.ps1 build` has [GitHub](.github/workflows/release.yml) compare the three, test and build. The result is a preview, which no copy of
   Smooth is offered.
4. `tools\release.ps1 check` fetches it, compares the sum, looks for anything private in it, and starts it. Then update an older copy to it.
   If Windows Defender flags it, stop here: do not publish it, and do not change it to get past Defender.
5. `tools\release.ps1 publish` offers the very same file to everybody. Every copy from 2026.12.2 on hears of it within six hours.
6. Tell those who still have an older copy, 2026.12.1 or before. They are not offered it, on purpose: such a copy cannot tell whether its code was changed,
   and would replace it. They paste this into Claude Code, once, whether they have changed anything or not:

   > Update my Smooth without losing my changes. Find its folder yourself, for example from the smooth.exe that is running. First save all my own
   > changes in git on a separate branch, and don't upload anything. Then read https://raw.githubusercontent.com/karimdc5/smooth/main/SETUP.md, the part
   > "When the code was changed", and follow it to bring in the newest version. Keep all my changes, and ask me if something clashes. Keep a backup of my
   > current smooth.exe and my settings, then build it, start it, and check that my changes still work.

   Who has surely changed nothing can also download `smooth-x64.exe` from the release and run it with `--install`. Settings and chats stay either way.

So the program is `smooth-x64.exe` in a release, and there must never be a `smooth.exe` beside it. The workflows and the script see to that, and
2026.12.1, which has one, cannot be published again.

To take a release back, run `tools\release.ps1 hold`. Nobody is offered it from then on, and a copy that shows the offer already cannot fetch it.
Nothing is deleted, and `publish` brings it back. Never set the tag of a version a second time: take the next number. Whoever has updated keeps it until a higher number is out: nobody goes back to a lower one.

There is no key to sign with. Who can push
to this repository can send an update to everybody who has Smooth, so whoever can should have two-factor authentication turned on.

## Reporting a problem

Say which build of Windows you have (`winver`), how many screens and at what scaling, and whether it also happens with `--try`. If Smooth ended by itself,
add `%LOCALAPPDATA%\Smooth\crash.txt`.

## Licence

Contributions to `motion`, `shapes` and `compose` are under MIT or Apache-2.0, at the choice of whoever uses them; everything else is under GPL-3.0.
