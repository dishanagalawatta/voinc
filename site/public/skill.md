---
name: voinc
description: Read Voinc's local dictation history and meeting transcripts, or drive Voinc dictation, settings, vocabulary, and models from the command line. Use when asked what was said in a meeting, for a transcript or notes, to search past dictations, to teach Voinc a name it mishears, or to install, configure, and manage Voinc. Everything is local; Voinc has no cloud API.
---

# Voinc

Voinc is a local voice appliance for macOS, Windows, and Linux: dictation, no-bot
meeting transcription, screen capture, and a read-only MCP server. The `voinc`
command reads files on this machine. It never sends audio or text anywhere.

Source: https://github.com/dishanagalawatta/voinc (MIT). Docs:
https://anoma.ly/hex/llms-full.txt.

## Check what is installed

```sh
voinc --version
voinc status --json
```

`voinc status --json` names what Voinc is doing and the OS's capabilities. On a
Mac, Voinc links `voinc` into `/opt/homebrew/bin`, `/usr/local/bin`, or
`~/.local/bin` the first time it launches, and General › Control with an agent
does it on request. If `voinc` is still missing, the app may be installed
without the link:

```sh
ln -s /Applications/Voinc.app/Contents/MacOS/voinc ~/.local/bin/voinc
```

Linux and Windows installs put it on the PATH. Do not install Voinc unless the
person asks; read-only commands need no running app.

## Read meetings

Meetings runs on macOS, Windows, and Linux, off until it is turned on in the
Meetings tab. The read commands work on all three and can read a mirrored
folder with `--meetings-dir <path>`.

```sh
voinc meetings list --since 7d --json          # ids, titles, times, durations
voinc meetings show latest --md                # the whole transcript as Markdown
voinc meetings show <id> --from 12:30 --to 18:00 --md
voinc meetings chapters latest --json          # topics with time spans
voinc meetings search 'release schedule'       # ranked passages across meetings
voinc meetings search --meeting latest 'plan'
voinc meetings show latest --srt > call.srt
```

- `latest` is the newest finished meeting. A meeting still recording reports
  only its transcript so far.
- Transcripts are speech recognition, so words can be misheard. Search is
  stemmed and fuzzy; quote a phrase to require it exactly.
- Speakers are `You` (the microphone) and `Them` (system audio). Remote
  speakers are not separated.
- Notes are a stored title and at most two sentences. Decisions and action items
  are in the transcript, not the notes.
- Every command takes `--json`, for a stable shape. Output is versioned.

## Read dictation history

```sh
voinc history --since 3d --json
voinc history --since 7d --search 'problems board' --json
voinc history --app 'OpenCode' --grep 'migration' --json
voinc history stats --since 7d --json
```

History keeps 7 days by default, up to 10,000 entries or 16 MiB. It stores text,
never audio, unless Keep recordings was turned on. Do not clear history without
an explicit request: `voinc history clear --yes` is permanent.

## Manage vocabulary

Vocabulary is the list of names and terms Voinc should spell right: people,
products, projects. A term can carry "sounds like" spellings, which are what a
transcript shows when Voinc mishears it. These commands go through the running
app, which saves the change as an edit in its window would.

```sh
voinc vocabulary list --json                   # every term with its spellings
voinc vocabulary add OpenCode                  # a term on its own
voinc vocabulary add OpenCode --sounds-like "open code,opencoat"
voinc vocabulary add "Ada Lovelace" --sounds-like "aid a lovelace"
voinc vocabulary add Synter --sounds-like "center,sinter"   # a name that sounds like a common word
voinc vocabulary remove OpenCode
```

- `--sounds-like` takes the misheard spellings, comma-separated. There is no
  other flag: the term is the one positional argument, so quote one with
  spaces.
- Adding a term that is already listed merges the new spellings into it, and
  answers `changed: false` when there are none. Terms match in any case.
- To find what to add, read `voinc history --since 7d --json` and look in
  `final_text` for a name or word that comes out wrong the same way more than
  once. Add the right spelling as the term and the wrong ones as
  `--sounds-like`. One odd transcript is not a pattern.
- A name can sound exactly like an ordinary word ("Synter" heard as
  "center"). History then shows the word often, mostly in its real sense, so
  count only the uses where the person meant the name. Voinc replaces every
  listed spelling wherever it appears, so listing "center" also turns each real
  "center" into "Synter". List a common word only when the name comes up far
  more than the word, and ask the person first. A spelling the person almost
  never means ("sinter") costs little to list.
- Say what you added. Don't remove or respell a term the person didn't name.
- Voinc has to be running: without it these exit 3 with `not-running`. Start it
  with `voinc start` only if the person asks.

## MCP for apps without a shell

An agent with a shell should run `voinc`: it does everything on this page. For a
client without one (Claude Desktop, Cursor), the MCP server reads meetings
through typed tools and never starts Voinc.

OpenCode, `opencode.json`:

```json
{ "mcp": { "servers": { "voinc": { "type": "local", "command": ["voinc", "mcp"] } } } }
```

Claude Code:

```sh
claude mcp add voinc -- voinc mcp
```

Claude Desktop and Cursor:

```json
{ "mcpServers": { "voinc": { "command": "voinc", "args": ["mcp"] } } }
```

Tools: `list_meetings`, `search_transcripts`, `get_transcript`,
`get_meeting_notes`, `get_chapters`. Resource:
`voinc-meeting://<meeting_id>`. The server is read-only: it cannot record, edit,
delete, or generate anything. Setup for each client:
https://anoma.ly/hex/mcp.

## Read a screen capture

Voinc Annotate captures someone's screen while they talk, click, and draw red
marks, as a `.hexannotation` folder: read `summary.md` first, then
`contact-sheet.webp` and `frames/`; `annotation.json` holds every word, mark,
and click. Run `voinc annotate list` for the newest captures first. With Labs ›
Agent tools for captures on (`voinc labs on annotate-agent-tools`), look closer
from the command line:

```sh
voinc annotate inspect --marks                 # what was said, drawn, and clicked
voinc annotate zoom --mark 2                   # a closer look at one mark
voinc annotate frames --from 0:04 --to 0:06
voinc annotate skill                           # the full guide for agents
```

The capture is the bug report: read it before asking the person to explain.
More: https://anoma.ly/hex/annotate/.

## Drive the app

Only run these when asked; they change the person's machine.

```sh
voinc start
voinc dictation toggle
voinc dictation stop --print                    # answers with the transcript
voinc transcribe meeting.m4a                   # a file, no app needed
voinc settings list --json                     # every setting, its value and kind
voinc settings get dictation_hotkey
voinc settings set dictation_hotkey menu
voinc settings set meetings.enabled true
voinc labs list
```

Settings keys are dotted paths (`dictation_hotkey`, `history_retention`,
`meetings.retention`). Read before writing, and never change a setting the
person did not name. Managed Macs may lock features; a locked setting refuses
the write.

## Transcribe a file

```sh
voinc transcribe meeting.m4a
voinc transcribe interview.wav > transcript.txt
```

It reads WAV, AIFF, CAF, FLAC, MP3, Ogg, WebM, and MP4/M4A/MOV, including a
video's soundtrack, and works whether or not the app is running. Exit 4 means
no speech was heard; nothing is printed.

## Rules

- Never upload or copy Voinc audio, transcripts, or history to another service
  unless the person asks for that exact transfer.
- Never delete meetings, clear history, or change retention on your own.
- Say when a transcript is machine recognition, and quote the meeting id and
  time range with any excerpt.
- A read command never launches Voinc. Don't start it just to read.