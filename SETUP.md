# Setting up Smooth and Rogue with Claude

This page is for Claude Code on the computer of somebody who wants Smooth. They may never have used a terminal, so explain
each step in a sentence, in plain words. If you are a person: paste this into Claude Code on Windows.

> Set up Smooth on this PC for me. Read https://raw.githubusercontent.com/karimdc5/smooth/main/SETUP.md first and follow it. I'm not
> technical, so tell me in plain words what you're about to do, and ask me before you install or download anything.

## Rules

- **Ask before every install and every download**, with its size. One question may cover several, if it lists them all.
- **Never touch Windows Defender or any other protection.** No exclusions, no restoring from quarantine, no switching off, and no advice
  to do so. If it flags anything here, stop, tell the user what it said word for word, and leave the decision to them. Smooth is not
  signed, and Defender has flagged builds of it as `Trojan:Win32/Bearfoos.A!ml` before. That was probably a false alarm, but it is not
  proven, so say it like that. Do not rebuild with other options to get around it.
- Leave approval windows of Windows, licence terms, accounts and passwords to the user.
- **The user runs the commands marked “In their own terminal”.** They open Start, type `Terminal`, press Enter, and paste the command. The
  Claude app can keep what it writes to `AppData` and to the registry to itself, so what is installed from in there may not be there for the rest
  of Windows, and a bar started from there can end together with Claude.
- Check after each step that it worked, and do not go on if it did not.

## 1. Look at the PC

Find out, without changing anything:

| | Needed |
|---|---|
| Windows | 11, 64-bit Intel or AMD. Smooth has only been tried on build 26300, so say so if theirs is another |
| Memory | Smooth itself needs little; for Rogue see step 5 |
| Graphics card and its own memory | `nvidia-smi` for NVIDIA. `Win32_VideoController` never says more than 4 GB, so do not trust it for this |
| Free disk space | reckon with some 15 GB for the build tools and the build, and the size of the model on top |
| Already there? | `git`, `rustup`, Visual Studio Build Tools with C++, `ollama` |

Tell the user what you found, which model you suggest and why, and how much there is to download in all. Then ask whether to go on.

## 2. The tools to build it

Only what is missing. **In their own terminal**, one after the other; Windows asks for permission for some:

```powershell
winget install --id Git.Git -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

The last one is the large one, several GB. A terminal that was open before does not know the new programs: look in
`%USERPROFILE%\.cargo\bin`, or have the user start Claude Code anew.

## 3. Build it

You can do this yourself. Not in a folder that OneDrive keeps, as thousands of files come of it:

```powershell
git clone https://github.com/karimdc5/smooth "$env:USERPROFILE\smooth"
cd "$env:USERPROFILE\smooth"
cargo build --release --locked -p smooth-shell
```

This takes some minutes; run it in the background. Then `target\release\smooth.exe` has to be there. If the build said that it had finished and
the file is gone or cannot be opened, Defender has probably taken it: see the rules.

## 4. Try it, then install it

**In their own terminal**, first beside the normal taskbar, which changes nothing:

```powershell
& "$env:USERPROFILE\smooth\target\release\smooth.exe" --try
```

A short welcome asks for the look, and after it a tutorial shows everything Smooth can do. They can skip it: it is in the settings too, under
*General*. Leave *Start with Windows* off for now. Ask how they like it. Then end it, and install it:

```powershell
& "$env:USERPROFILE\smooth\target\release\smooth.exe" --quit
& "$env:USERPROFILE\smooth\target\release\smooth.exe" --install
```

`--install` copies it to their programs, puts it in Start, and starts it. It hides the Windows taskbar while it runs. If they want it there after every
sign-in, they turn on **Start with Windows** in its settings, under *General*. Have them restart the PC once, to see that it comes back.

Tell them how to get back, before they need it: *Settings → About → Quit* brings the Windows taskbar back at once, and if it ever
does not, `smooth.exe --restore` does.

## 5. Rogue: Ollama and a model

Rogue thinks on this PC, with [Ollama](https://ollama.com). The bar works without him, so this can also be done another day.

1. Ollama, about 2 GB. **In their own terminal**: `winget install --id Ollama.Ollama -e`, or the download at
   [ollama.com/download](https://ollama.com/download/windows).
2. A model. **You choose it for this PC, and test it.** The table is where to start, not the last word: look up what is current for this card,
   and prefer one that sees pictures and fits on the card as a whole, with room for a context of 16384 tokens. Rogue finds those in the table by
   name. Any other one he takes if it is called `rogue`:

```powershell
ollama pull huihui_ai/qwen3.5-abliterated:9b
ollama cp NAME-OF-ANOTHER-MODEL rogue
```

   A download that breaks off goes on where it was when the command is given again.

| Graphics card | Memory | Model | Download |
|---|---|---|---|
| **8 GB**, such as an RTX 4060 Ti 8 GB | 16 GB | `huihui_ai/qwen3.5-abliterated:9b` | 6.6 GB |
| 12 GB or more | 16 GB | `huihui_ai/gemma-4-abliterated:12b` | 7.6 GB |
| 12 GB or more | 32 GB | that one, and `huihui_ai/Qwen4-abliterated:35b-a3b-UD-IQ4_XS` for hard questions | 7.6 GB + 33 GB |
| less than 8 GB, or none | 16 GB | `huihui_ai/qwen3.5-abliterated:4B` | 3.3 GB. Slow without a card |

All are under the Apache 2.0 licence. They are community versions with the refusals taken out, so Rogue is uncensored and says things other assistants
would not. Tell the user that before they choose.

**Only the 35B was tested with Rogue, and a close relative of the 12B.** The 9B and the 4B were chosen by their size and by what others report, so
tell the user that they are the first to try them here.

### Test the model

With the user's programs open as usual, but no game. Put the name in, and any small picture whose content you know:

```powershell
$model = "huihui_ai/qwen3.5-abliterated:9b"
$picture = "C:\path\to\picture.png"
function Ask($text, $images) {
  $m = @{ role = "user"; content = $text }
  if ($images) { $m.images = @($images) }
  $body = @{ model = $model; messages = @($m); stream = $false; think = $false; options = @{ num_ctx = 16384 } } | ConvertTo-Json -Depth 6
  $r = Invoke-RestMethod http://127.0.0.1:11434/api/chat -Method Post -ContentType "application/json; charset=utf-8" -Body $body
  "{0}`n[{1:n0} words or parts of words a second]" -f $r.message.content, ($r.eval_count / ($r.eval_duration / 1e9))
}
Ask "In three sentences: why is the sky blue?"
Ask "What is in this picture? One sentence." ([Convert]::ToBase64String([IO.File]::ReadAllBytes($picture)))
ollama ps
```

It is good if the answers make sense, the picture is described correctly, there are 15 a second or more, and `ollama ps` shows all or nearly all of
it on the GPU. If not, try a smaller one, such as `huihui_ai/qwen3.5-abliterated:4B` (3.3 GB), and remove the one that did not work with `ollama rm` once the
user agrees: Rogue takes the largest he knows.

Then have the user press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd> and ask him something, something from today's news too. The first answer takes longer,
as the model has to be read from the disk.

### What to tell them about Rogue

- He can find and read files on this PC, and use mouse and keyboard when he is told to. Both are on from the start and both can be switched off: the fingerprint at the
  top of his chat, under *Files*, and the screen button next to the paperclip, under *Mouse and keyboard: settings and info*.
- Conversations and files stay on the PC. When a question needs current facts, a few search words go out to search engines.
- **With 8 GB he is not what he is on a larger card.** He was made and tested with the 35B model. Chat, web questions, short texts and pictures are
  what to use the 9B for. Expect more mistakes on hard questions and long files, *Think hard* makes no difference, and working the PC with mouse and
  keyboard is the weakest: above all clicking what he can only see in a picture. Do not let him do anything important that way unwatched.
- With a game or another program that fills the graphics card he gets much slower.

## Later

- **A newer version:** Smooth says so itself, on the bar where other notifications show too. A click tells what is new, and *Update now* fetches it from
  GitHub, already built. Nothing is installed without that click, and settings and chats stay. *Skip this version* keeps quiet until there is a newer
  one. If the new version does not start, the old one comes back. *Settings → About* looks for one at once, and has a skipped one too.
- **If you or the user changed the code:** not *Update now*, see below. Commit such changes right away, on a branch of their own.
- **Away with it:** *Installed apps* in Windows, then Smooth. It asks whether settings and chats should go too. The folder `smooth` can be
  deleted, and `ollama rm` with the name of a model frees its space.
- **If it ends by itself:** `%LOCALAPPDATA%\Smooth\crash.txt` says why.

## When the code was changed

*Update now* puts a finished program in the place of the one that runs. The code in the folder stays as it is, but changes to it, such as support for
another headset, would be gone from the bar until it is built again. So a copy that knows it was built from changed code has *Copy for Claude* there
instead. **Version 2026.12.1 and older do not know it, and are therefore told of no newer version.** For them this is the way to get one, whether the
code was changed or not; from then on Smooth tells by itself. If such a copy still offers *Update now* for 2026.12.1, tell the user not to press it.

To bring a new version in and lose nothing:

1. Find the folder with the code yourself: it has `Cargo.toml` and `crates` in it, and can be on any drive. The Smooth that runs often tells:

   ```powershell
   (Get-Process smooth -ErrorAction SilentlyContinue).Path
   ```

   If that ends in `target\release\smooth.exe`, the folder is the one that `target` is in. If it is `%LOCALAPPDATA%\Programs\Smooth\smooth.exe`, that is only
   the installed copy; then look at `%USERPROFILE%\smooth` and search the drives for `crates\shell\Cargo.toml`. With more than one, take the one whose
   changes the user knows, and ask. `<folder>` stands for it below.

   Look with `git status` and `git log --oneline origin/main..` at what was changed, and tell the user in plain words. If the folder has no git history,
   make a copy of it, clone the repository next to it, and carry the changes over one by one; do not write over the folder.

   Keep a copy of the `smooth.exe` that runs and of `config.toml` from `%LOCALAPPDATA%\Smooth`, in a new folder outside the code. The other files there
   are private, such as the chats with Rogue: do not open them.
2. Save the changes before anything else. If they are not on a branch of their own yet, `git switch -c my-changes`, which keeps them. Then `git add` the
   files that belong to them, and commit. Without a name in git, use one for this folder only: `git config user.name "me"` and
   `git config user.email "me@localhost"`. Push nothing unless the user asks.
3. Look at `git remote -v`. One has to be `https://github.com/karimdc5/smooth`; it is called `origin` here. If none is, add it as `smooth`.
4. Fetch and merge the newest version. Its number is on https://github.com/karimdc5/smooth/releases/latest, and stands for `<version>` here:

   ```powershell
   git fetch origin main tag "v<version>"
   git merge "v<version>"
   ```

   Only merge. No `reset`, no `checkout` or `restore` over files, no `clean`, no force, and no stash that is not brought back. `git merge --abort`
   goes back to where it was.
5. Where git stops with a conflict, say in plain words what each side wants, and **ask the user** which to keep, or whether both can stay. Never
   settle it by taking one side for all files.
6. Go through the user's changes from step 1 and check that each is still in the code. Then run `cargo test --workspace`.
7. Build and start it. Windows does not let a program that runs be written over, so if Smooth runs from this folder, end it first. **In their own terminal:**

   ```powershell
   cd "<folder>"
   .\target\release\smooth.exe --quit
   cargo build --release --locked -p smooth-shell
   .\target\release\smooth.exe --install
   ```

   If it was never installed but started from the folder, leave out `--install` and start the file as before. If the new one does
   not start, start the copy from step 1. Without `--locked` if the user's changes
   brought a new dependency.
8. Ask the user to try what they had changed, and check that *Settings → About* shows the new number.

If *Update now* was pressed after all, nothing in the folder is lost: do the same steps, and the bar has the changes back.

A change that others could use too, such as another headset, can become part of Smooth: offer the user to send it as a pull request.
