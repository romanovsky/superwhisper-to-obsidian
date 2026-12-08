#!/usr/bin/env python3
"""Copy finished Superwhisper meeting notes into the Obsidian vault.

    ~/Documents/superwhisper/recordings/<id>/meta.json   (kind "meeting")
        ->  <vault>/2026/2026-12-08 Meeting-name.md

A meeting is copied once, after Superwhisper has finished writing its notes: the notes
as Superwhisper wrote them (already Markdown, action items are Obsidian tasks), then
private notes and attendees if there are any, then a block of #tags. Copied meetings
are remembered in a state file, so a note you delete or rename in the vault does not
come back, and an existing note is never overwritten.

    sw2obsidian.py --dry-run VAULT   print the actions, change nothing
    sw2obsidian.py VAULT             copy new meetings

VAULT is required; without it the script lists the vaults Obsidian knows about.

Cron, every 5 minutes (prints only when something was copied or went wrong, every line
starting with the date and time). Paths come from $HOME, which cron sets; nothing here
depends on $USER:

    */5 * * * * /usr/bin/python3 $HOME/dev/sketchpad/bin/sw2obsidian.py ~/Documents/obsidian/my-vault >> $HOME/Library/Logs/sw2obsidian.log 2>&1

The recordings and the vault are both under ~/Documents, which macOS protects: add
/usr/sbin/cron to System Settings > Privacy & Security > Full Disk Access.

Reads the recordings folder directly instead of calling the `superwhisper` CLI; only
iter_meetings() knows where the data comes from.
"""
import argparse
import fcntl
import json
import os
import re
import sys
import time
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

OBSIDIAN_CONFIG = Path.home() / "Library" / "Application Support" / "obsidian" / "obsidian.json"
DEFAULT_RECORDINGS = Path.home() / "Documents" / "superwhisper" / "recordings"
DEFAULT_STATE = Path.home() / ".local" / "state" / "sw2obsidian" / "state.json"
# A meta.json touched more recently than this may still be being written (a meeting that is
# still recording keeps updating it); it is picked up by a later run.
SETTLE_SECONDS = 60
# macOS limits a file name to 255 bytes; the date prefix, "-NN" and ".md" need about 20 of them.
MAX_NAME_BYTES = 180
# Characters that are illegal in file names or break [[wikilinks]] in Obsidian.
UNSAFE_NAME_CHARS = re.compile(r'[\\/:*?"<>|#^\[\]\x00-\x1f\x7f]')
FULL_DISK_ACCESS_HINT = "under cron, add /usr/sbin/cron to System Settings > Privacy & Security > Full Disk Access"


@dataclass(frozen=True)
class Meeting:
    id: str  # recording folder name (Unix time of the start); the key in the state file
    start: datetime  # local time
    title: str
    attendees: tuple
    notes: str  # Superwhisper's summary; empty until it has finished writing it
    private_notes: str  # what was typed into the meeting window


class Timestamped:
    """Wraps a text stream so that every line written to it starts with the date and time."""

    def __init__(self, stream):
        self.stream = stream
        self.pending = ""  # the last line, until its newline arrives

    def write(self, text):
        *lines, self.pending = (self.pending + text).split("\n")
        for line in lines:
            self.stream.write(f"{datetime.now():%Y-%m-%d %H:%M:%S} {line}\n")
        self.stream.flush()
        return len(text)

    def flush(self):
        self.stream.flush()

    def __getattr__(self, name):  # encoding, isatty(), ...
        return getattr(self.stream, name)


def log(message, err=False):
    print(message, file=sys.stderr if err else sys.stdout, flush=True)


def text(value):
    return value.strip() if isinstance(value, str) else ""


def start_time(folder, meta, mtime):
    """Local start time. The folder name is the Unix time; meta.json 'datetime' is the same moment in UTC."""
    try:
        return datetime.fromtimestamp(int(folder))
    except (ValueError, OverflowError, OSError):
        pass
    try:
        utc = datetime.strptime(text(meta.get("datetime"))[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc)
        return utc.astimezone().replace(tzinfo=None)
    except ValueError:
        return datetime.fromtimestamp(mtime)


def iter_meetings(recordings, skip):
    """Every meeting in the recordings folder whose folder name is not in skip, oldest first."""
    now = time.time()
    for folder in sorted(os.listdir(recordings)):
        if folder in skip:
            continue
        meta_path = recordings / folder / "meta.json"
        try:
            mtime = meta_path.stat().st_mtime
            if now - mtime < SETTLE_SECONDS:
                continue
            with open(meta_path, encoding="utf-8") as f:
                meta = json.load(f)
        except (FileNotFoundError, NotADirectoryError, ValueError):
            continue  # not a recording, or half-written; a later run retries
        if not isinstance(meta, dict) or meta.get("kind") != "meeting":
            continue
        attendees = meta.get("attendees")
        yield Meeting(
            id=folder,
            start=start_time(folder, meta, mtime),
            title=text(meta.get("title")) or text(meta.get("calendarEventTitle")) or "Meeting",
            attendees=tuple(a for a in map(text, attendees) if a) if isinstance(attendees, list) else (),
            notes=text(meta.get("llmResult")),
            private_notes=text(meta.get("privateNotes")),
        )


def slug(title):
    """'Q&A: Roadmap / Q1' -> 'Q&A-Roadmap-Q1'"""
    name = re.sub(r"[\s-]+", "-", UNSAFE_NAME_CHARS.sub(" ", title)).strip("-.")
    name = name.encode("utf-8")[:MAX_NAME_BYTES].decode("utf-8", errors="ignore")  # may cut a character in half
    return name.rstrip("-.") or "Meeting"


def render(meeting):
    parts = [meeting.notes]
    if meeting.private_notes:
        parts.append(f"## Private notes\n\n{meeting.private_notes}")
    if meeting.attendees:
        parts.append("## Attendees\n" + "\n".join(f"- {a}" for a in meeting.attendees))
    # At the end of the note the '#' is what makes them tags (Obsidian reads YAML properties only from
    # the top of a file); the blank line before '---' keeps the last paragraph from turning into a heading.
    parts.append(f"---\ntags:\n  - #y{meeting.start:%Y}\n  - #y{meeting.start:%Y-%m}\n  - #meeting\n  - #superwhisper\n---")
    return "\n\n".join(parts) + "\n"


def write_new(path, content):
    """Create path with content; raises FileExistsError instead of overwriting."""
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(content)
    except BaseException:
        path.unlink(missing_ok=True)  # don't leave a half-written note behind
        raise


def export(meeting, vault, taken, dry_run):
    """Write the meeting under the first free name in <vault>/<year>/ and return its path."""
    folder = vault / f"{meeting.start:%Y}"
    stem = f"{meeting.start:%Y-%m-%d} {slug(meeting.title)}"
    content = render(meeting)
    for n in range(1, 1000):
        path = folder / (f"{stem}.md" if n == 1 else f"{stem}-{n}.md")
        if str(path).casefold() in taken:  # claimed earlier in this run; a dry-run writes nothing to show it
            continue
        if dry_run:
            if path.exists():
                continue
        else:
            folder.mkdir(exist_ok=True)
            try:
                write_new(path, content)
            except FileExistsError:
                continue
        taken.add(str(path).casefold())
        return path
    raise OSError(f"no free file name for {stem}.md")


def load_state(path):
    try:
        state = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        return {"synced": {}}
    except ValueError as e:
        # Starting over would copy every meeting a second time.
        sys.exit(f"Corrupt state file {path}: {e}\nFix or delete it (deleting copies every meeting again).")
    state.setdefault("synced", {})
    return state


def save_state(path, state):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(state, indent=2, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf-8")
    os.replace(tmp, path)


def known_vaults():
    """Vault paths registered in Obsidian's own config, most recently opened first."""
    try:
        vaults = json.loads(OBSIDIAN_CONFIG.read_text(encoding="utf-8")).get("vaults", {})
        entries = sorted((v for v in vaults.values() if isinstance(v, dict) and text(v.get("path"))),
                         key=lambda v: v.get("ts") if isinstance(v.get("ts"), (int, float)) else 0, reverse=True)
        return [text(v["path"]) for v in entries]
    except (OSError, ValueError, AttributeError):
        return []


def missing_vault_message():
    found = known_vaults()
    if found:
        hint = "Available Obsidian vaults:\n" + "\n".join(f"  {v}" for v in found) + f"\nExample: {Path(sys.argv[0]).name} '{found[0]}'"
    else:
        hint = f"No vaults found in {OBSIDIAN_CONFIG}; pass the path of a vault directory."
    return f"Vault argument is required.\n{hint}"


def run(args):
    if args.vault is None:
        sys.exit(missing_vault_message())
    vault = args.vault.expanduser().resolve()
    recordings = args.recordings.expanduser().resolve()
    state_path = args.state.expanduser()
    if not vault.is_dir():
        sys.exit(f"Vault not found: {vault}")
    if not recordings.is_dir():
        sys.exit(f"Recordings folder not found: {recordings}")

    if not args.dry_run:
        state_path.parent.mkdir(parents=True, exist_ok=True)
        lock = open(state_path.with_suffix(".lock"), "w")  # released when the process exits
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return 0  # the previous run is still going
    state = load_state(state_path)
    synced = state["synced"]

    tag = "[dry-run] " if args.dry_run else ""
    exported = waiting = failed = 0
    taken = set()
    for meeting in list(iter_meetings(recordings, skip=synced)):
        if not meeting.notes:
            waiting += 1  # still recording, or Superwhisper is still writing the notes
            continue
        try:
            note = export(meeting, vault, taken, args.dry_run)
        except OSError as e:
            hint = f" ({FULL_DISK_ACCESS_HINT})" if isinstance(e, PermissionError) else ""
            log(f"ERROR {meeting.id}: {e}{hint}", err=True)
            failed += 1
            continue
        rel = note.relative_to(vault)
        if not args.dry_run:
            synced[meeting.id] = {"note": rel.as_posix(), "exported": datetime.now().isoformat(timespec="seconds")}
            save_state(state_path, state)
        log(f"{tag}{meeting.id} -> {rel}")
        exported += 1

    if args.verbose or args.dry_run:
        verb = "would export" if args.dry_run else "exported"
        log(f"{tag}{verb} {exported}, waiting for notes {waiting}, failed {failed}")
    return 1 if failed else 0


def main():
    parser = argparse.ArgumentParser(description="Copy Superwhisper meeting notes into an Obsidian vault.")
    parser.add_argument("vault", nargs="?", type=Path,
                        help="vault directory (required; if omitted, the known Obsidian vaults are listed)")
    parser.add_argument("--recordings", type=Path, default=DEFAULT_RECORDINGS,
                        help="Superwhisper recordings folder (default: %(default)s)")
    parser.add_argument("--state", type=Path, default=DEFAULT_STATE,
                        help="file remembering which meetings were copied (default: %(default)s)")
    parser.add_argument("-n", "--dry-run", action="store_true",
                        help="print the actions without writing anything")
    parser.add_argument("-v", "--verbose", action="store_true",
                        help="also print a summary when nothing was copied")
    # Every line the script prints starts with the date and time (tracebacks, sys.exit() messages and
    # usage errors included), so the crontab line only has to append to the log. --help goes to stdout,
    # which is wrapped only after the arguments are parsed, so it stays clean.
    sys.stderr = Timestamped(sys.stderr)
    args = parser.parse_args()
    sys.stdout = Timestamped(sys.stdout)
    try:
        return run(args)
    except PermissionError as e:
        sys.exit(f"{e} ({FULL_DISK_ACCESS_HINT})")


if __name__ == "__main__":
    sys.exit(main())
