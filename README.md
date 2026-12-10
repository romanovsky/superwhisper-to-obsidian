# superwhisper-to-obsidian

Copies finished [Superwhisper](https://superwhisper.com) meeting notes into an [Obsidian](https://obsidian.md) vault.

```mermaid
flowchart LR
    subgraph sw["Superwhisper"]
        direction TB
        meeting["Meeting recording"] --> ai["AI model generates summary"] --> summary["Meeting summary<br/>(meta.json)"]
    end

    subgraph cron["cron"]
        direction TB
        subgraph tool["superwhisper-to-obsidian"]
            direction TB
            grab["Grabs new meeting summaries"] --> enrich["Names file & adds tags"] --> save["Saves note to vault"]
        end
    end

    subgraph obs["Obsidian"]
        direction TB
        vault["vault/"] --> year["2026/"] --> note["2026-12-01 Meeting-about-important-stuff.md<br/>#meeting #superwhisper #y2026 #y2026-12"]
    end

    sw --> cron --> obs
```

```
~/Documents/superwhisper/recordings/<id>/meta.json   (kind "meeting")
    ->  <vault>/2026/2026-12-08 Meeting-name.md
```

A meeting is copied once, after Superwhisper has finished writing its notes: the notes as Superwhisper wrote them,
then private notes and attendees if there are any, then a block of `#tags`. Copied meetings are remembered in
`~/.local/state/sw2obsidian/state.json`, so a note you delete or rename in the vault does not come back, and an
existing note is never overwritten.

> **Only macOS is supported.** The recordings and Obsidian config paths are the macOS ones
> (`~/Documents/superwhisper`, `~/Library/Application Support/obsidian`).

## Two implementations, same behaviour

| | Path | Needs |
|---|---|---|
| Python | [`src/python/sw2obsidian.py`](src/python/sw2obsidian.py) | `python3` (standard library only) |
| Rust | [`src/rust/`](src/rust/main.rs) | nothing at run time; Rust 1.89+ to build |

Use either. **Prefer Rust if you run it from cron every minute:** it is a single native binary, so each run avoids
starting a Python interpreter, which saves CPU.

## Install with Homebrew

```sh
brew tap romanovsky/superwhisper-to-obsidian https://github.com/romanovsky/superwhisper-to-obsidian
brew install sw2obsidian
```

To upgrade later:

```sh
brew update && brew upgrade sw2obsidian
```

## Usage

The vault is required. Without it the tool lists the vaults Obsidian knows about.

```sh
sw2obsidian --dry-run ~/Documents/obsidian/my-vault   # print the actions, change nothing
sw2obsidian ~/Documents/obsidian/my-vault             # copy new meetings
```

Options: `--recordings DIR`, `--state FILE`, `-n/--dry-run`, `-v/--verbose`, `-h/--help`.
The Python script takes the same arguments.

## Build the Rust version

```sh
cargo build --release          # -> target/release/sw2obsidian
cargo test                     # unit tests
cargo install --path .         # installs to ~/.cargo/bin
```

Install for cron:

```sh
mkdir -p ~/.local/bin && cp target/release/sw2obsidian ~/.local/bin/
```

### Prebuilt macOS binaries

[`.github/workflows/build.yml`](.github/workflows/build.yml) builds Apple silicon (`aarch64-apple-darwin`) and
Intel (`x86_64-apple-darwin`) binaries on every push and pull request, and uploads them as workflow artifacts
(`sw2obsidian-<target>.tar.gz` plus a `.sha256`). Pushing a tag such as `v0.1.0` also publishes them as a GitHub
release and updates [`Formula/sw2obsidian.rb`](Formula/sw2obsidian.rb):

```sh
git tag v0.1.0 && git push origin v0.1.0
```

A downloaded binary is quarantined by macOS; clear it once with `xattr -d com.apple.quarantine sw2obsidian`.

## Run from cron

Run `crontab -e` and add the following line to sync every 5 minutes (or `* * * * *` for every minute). It prints only
when something was copied or went wrong, and every line starts with the date and time:

```cron
*/5 * * * * $HOME/.local/bin/sw2obsidian ~/Documents/obsidian/my-vault >> $HOME/Library/Logs/sw2obsidian.log 2>&1
```

Or append it directly without opening an editor (preserving any existing crontab entries):

```sh
(crontab -l 2>/dev/null; echo '*/5 * * * * $HOME/.local/bin/sw2obsidian ~/Documents/obsidian/my-vault >> $HOME/Library/Logs/sw2obsidian.log 2>&1') | crontab -
```

Verify with `crontab -l`.

If you installed via Homebrew, replace `$HOME/.local/bin/sw2obsidian` with `/opt/homebrew/bin/sw2obsidian` (Apple
silicon) or `/usr/local/bin/sw2obsidian` (Intel). For Python, use
`/usr/bin/python3 $HOME/path/to/sw2obsidian.py ~/Documents/obsidian/my-vault` instead of the binary.

The recordings and the vault are under `~/Documents`, which macOS protects: add `/usr/sbin/cron` to
System Settings > Privacy & Security > Full Disk Access.
