# Command line

`synthra` opens the studio window when it is started on its own or with a
project file. Started with one of the commands below, it works on a project
from the terminal instead and never opens a window, so it also runs on a
server or in a script. Every command prints JSON on stdout; errors go to
stderr.

| Command | What it does |
| --- | --- |
| `synthra info FILE` | Name, tempo, time signature, patterns, channels, playlist clips and mixer effects. |
| `synthra notes FILE [--pattern ID] [--channel ID\|NAME]` | The notes of a pattern, sorted by time. |
| `synthra add-note FILE --channel ID\|NAME --pitch MIDI --start STEP --len STEPS [--vel 0..1] [--pattern ID]` | Adds a note. |
| `synthra clear-notes FILE --channel ID\|NAME [--pattern ID]` | Removes a channel's notes from a pattern. |
| `synthra set FILE KEY VALUE` | `bpm` (20–400), `swing` (0–1), `master-gain` (0–1.5), `name`, `loop` (`on`/`off`). |
| `synthra render FILE OUT [--song\|--pattern] [--rate 44100\|48000]` | Bounces to OUT; `.wav`, `.flac` and `.mp3` natively, `.ogg` and `.m4a` through ffmpeg. |
| `synthra help` | The list of commands. |

Steps are sixteenth notes from the start of the pattern, so a 2-bar pattern in
4/4 is 32 steps long. Pitches are MIDI note numbers (60 is middle C).
Channels and patterns can be named by id or by name (case does not matter).
Without `--pattern`, the project's current pattern is used.

Exit codes: 0 when the command worked, 1 when it failed (a missing file, an
unknown channel), 2 when it was used wrongly; the message then comes with the
command list.

## Files

Commands that change a project write it back in place, through a temporary
file, so a failed write never leaves half a project. An older `.obeats` file is
left as it was and the result is saved as a `.synthra` file beside it, the same
as saving it in the app. `.synthrapack` bundles can be read and rendered, but
not changed.

Keep the song closed in the app while a script changes it: the app does not
reload a file that changed on disk, and saving there would overwrite the
script's changes.

## Example

```bash
synthra info "Neon Drift.synthra"
```

```bash
synthra add-note "Neon Drift.synthra" --channel Kick --pitch 36 --start 14 --len 1 --vel 0.9
```

```bash
synthra set "Neon Drift.synthra" bpm 124
```

```bash
synthra render "Neon Drift.synthra" bounce.wav
```

The last command prints the length, sample rate and peak level of the bounce:

```json
{
  "rendered": "bounce.wav",
  "seconds": 17.0,
  "sample_rate": 48000,
  "peak": 0.656
}
```

## For agents

The JSON output and the id-or-name lookups are meant for programs as much as
for people: an agent can read a song with `info` and `notes`, change it with
`add-note`, `clear-notes` and `set`, and listen to the result by rendering it
and analysing the file. Nothing here reaches the network.
