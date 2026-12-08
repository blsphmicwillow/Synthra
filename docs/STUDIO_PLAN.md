# Studio plan: the full toolset

Goal: give Synthra (the GPUI app) a complete pattern-based studio toolset,
the kind of feature list a mature DAW manual covers. Each list below takes
the feature areas of such a manual and maps them to Synthra.

Rules:

- **Our own names and artwork.** We match *what a tool does*. Since
  2026-12-08 the piano roll tool windows follow the familiar layout of
  established DAWs' tool windows (sections, knobs, Reset/Accept), at the
  user's request; names, artwork and presets stay our own. Folded duplicates (three versions of one
  delay, two notebooks) become one tool.
- **Rust and GPUI only.** Nothing new goes into the Tauri or React app, which
  is being retired (see `FOLLOWUP.md` / ROADMAP).
- **One area per pull request**, each with tests, translations in all 13
  languages, and a screenshot.

Status: ✅ have · 🟡 partial · ⬜ missing. Phase numbers give the order.

---

## 1. Editors

### Piano roll (phase 1)
| Tool | Synthra name | Status |
|---|---|---|
| Draw, paint, delete, select | Draw / Brush / Erase / Select | ✅ |
| Mute notes | Mute tool | ✅ |
| Slice notes | Knife | ✅ |
| Playback scrub tool | Scrub | ✅ |
| Quantize (start, end, strength) | Quantize | ✅ |
| Chop | Chop | ✅ |
| Glue | Glue | ✅ |
| Arpeggiate | Arp | ✅ |
| Strum | Strum | ✅ |
| Flam | Flam | ✅ |
| Flip (time / pitch) | Mirror | ✅ |
| Key limiter (range + scale) | Fold to range + Snap to scale | ✅ |
| LFO shaper for velocity, pan or pitch | Shape velocity | 🟡 velocity only |
| Randomizer (generate notes) | Dice | ✅ |
| Scale levels (ramp a property) | Ramp | 🟡 velocity only |
| Claw machine (thin / repeat by pattern) | Thin out | ✅ |
| Articulator (length / legato variations) | Articulate | ✅ |
| Chord progression generator | Generate ▸ Chord progression | ✅ |
| Riff machine (melody generator) | Generate ▸ Riff maker | ✅ |
| Ghost notes from other channels | Ghosts | ✅ |
| Scale highlighting, chord stamps | Scales / Stamps | ✅ |
| Note properties (pan, release, mod X/Y, fine pitch) | Note inspector | 🟡 velocity lane only |
| Slide / portamento notes | Glide notes | ⬜ |
| Event lanes under the notes | Lanes | 🟡 velocity only |
| Mini overview strip | Overview | ✅ |
| Lit keys while playing | Live keys | ✅ |
| Scripted note tools | Scripts | ⬜ (later; needs a script host) |

### Channel rack and step sequencer (phase 2)
| Feature | Status |
|---|---|
| Steps, swing, per-step velocity graph, chance, ratchets, conditions | ✅ |
| Graph editor for pan, release, mod X/Y, fine pitch per step | 🟡 velocity only |
| Channel settings: sample (pitch, envelope, loop, reverse, normalize) | 🟡 |
| Channel settings: instrument (arp, time, keyboard range, root key) | 🟡 arp exists in the engine |
| Layer channels (one note plays several channels) | ⬜ |
| Channel filter groups | ⬜ |
| Loop starter (pick a drum loop to start) | 🟡 templates exist |

### Playlist (phase 3)
| Feature | Status |
|---|---|
| Pattern, audio and automation clips, markers, loop | ✅ |
| Tools: draw, paint, delete, mute, slice, select, zoom, scrub | 🟡 no mute, knife or scrub |
| Make clips unique, merge, split by channel | ⬜ |
| Time-stretch audio clips to the tempo | 🟡 destructive stretch only |
| Tempo and time-signature lanes | ⬜ |
| Performance mode (launch clips from pads) | ✅ Session view |
| Track groups, colours, lock | 🟡 folders exist |

### Mixer (phase 4)
| Feature | Status |
|---|---|
| Inserts, sends, routing, sidechain, freeze, folders, meters | ✅ |
| Per-track properties (colour, icon, latency, phase, swap L/R) | 🟡 |
| Audio input routing per track | ✅ |
| Mix snapshots (A/B mixer states) | ⬜ |
| Plugin delay compensation | ⬜ |

### Audio editor (phase 5)
Synthra name: **Wave desk**, a destructive editor and recorder for one sample.
| Tool | Status |
|---|---|
| Amplify, normalize, fade, reverse, invert, silence | ✅ clip processing |
| Noise removal, time-stretch, pitch-shift | ✅ |
| Spectral editing | ✅ |
| Blur / smear | ⬜ |
| Convolution with an impulse | ⬜ |
| Drum hit detection → slices | 🟡 slicer |
| EQ by drawing a curve | ⬜ |
| Tune a loop to the project tempo | ⬜ |
| Vocal denoiser | ⬜ |
| Region markers and loop points | ⬜ |

### Event editor and automation (phase 3)
- Automation clips with curve shapes ✅. Missing: an editor for every event type (tempo, pitch, CC) ⬜.
- Recording automation from knob moves ⬜.
- LFO-shaped clips ⬜.

### Browser (phase 6)
- Files and samples ✅, plugins ✅ (plugin library).
- Missing: a project browser (every channel, clip and effect in the project as a tree) ⬜, favourites and tags ⬜.

---

## 2. Workflow (phases 2–6)

| Feature | Status |
|---|---|
| Audio recording, note recording, count-in | ✅ |
| Step entry (record notes one step at a time) | ⬜ |
| Recording automation | ⬜ |
| Linking hardware controllers, MIDI learn | ✅ |
| Controller presets for common keyboards | ⬜ |
| Templates | ✅ |
| Export: wav/flac/mp3/ogg/m4a, stems, mastering | ✅ |
| Loudness presets on export | ⬜ |
| Import / export MIDI files | ✅ Exchange |
| Zipped project (samples included) | ✅ bundles |
| Stem separation | ✅ |
| Touch / on-screen keyboard | 🟡 computer keyboard only |
| Macros (one-click helpers) | 🟡 assistants |
| Big clock, notebook (project notes) | ⬜ |
| Tuner | ⬜ |
| Video track for scoring | ⬜ (later) |

---

## 3. Instruments (phases 7–9)

Our own designs, one engine each:

| Kind | Synthra name | Status |
|---|---|---|
| Three-oscillator subtractive synth | **Trio** | 🟡 synth presets cover it; needs its own editor |
| Small mono bass synth with a sequencer | **Acid line** | ⬜ |
| FM / modular matrix synth | **Matrix FM** | 🟡 FM bass preset only |
| Additive / resynthesis synth | **Partials** | ⬜ |
| Wavetable synth (with import) | **Tables** | ⬜ |
| Virtual-analog pad and lead synth | **Analog** | 🟡 presets |
| Physical-model pluck / string | **Pluck** | 🟡 preset |
| Electric piano / keys model | **Tines** | 🟡 keys preset |
| Drum synth (kick, snare, hats, toms) | **Drum synth** | ✅ drum presets |
| Kick designer | **Kick lab** | ⬜ |
| Pad-based drum sampler (16 pads, layers) | **Pads** | ⬜ |
| Multi-sample sampler (zones, round-robin) | **Zones** | ⬜ |
| Beat slicer | **Slicer** | ✅ |
| Granular sampler | **Grains** | 🟡 engine has `granular.rs` |
| SoundFont (.sf2) player | **SF2 player** | ⬜ |
| Speech synth | **Talker** | ⬜ (later) |
| Layer / split / MIDI out channels | **Layer**, **MIDI out** | ⬜ |
| Note-processing patch bay (key mapper, splitter, level scaler, note sequencer) | **Note patcher** | ⬜ |

## 4. Effects (phases 7–9)

Already in: chorus, compressor, delay, drive, filter, limiter, phaser, reverb, ring mod, tremolo, autopan, bitcrush, plus EQ, dynamic EQ, mid/side, true-peak and sidechain transmitter in the engine.

| Kind | Synthra name | Status |
|---|---|---|
| Parametric EQ with an analyzer (7+ bands) | **Curve EQ** | 🟡 engine EQ; needs a graph UI |
| Graphic 7-band EQ | **Bands** | ⬜ |
| Multiband compressor / maximizer | **Multiband** | ⬜ |
| Transient shaper | **Punch** | ⬜ |
| Gate / expander | **Gate** | ⬜ |
| Soft clipper | **Clipper** | ⬜ |
| Waveshaper (draw a curve) | **Shaper** | ⬜ |
| Amp / guitar effects | **Amp** | ⬜ |
| Tape / saturation | **Tape** | ⬜ |
| Convolution reverb with impulse import | **Space** | ⬜ |
| Algorithmic plate/hall reverb | **Reverb** | ✅ |
| Multi-tap / multiband delay | **Taps** | ⬜ |
| Flanger | **Flanger** | ⬜ |
| Vintage chorus / ensemble | **Ensemble** | ⬜ |
| Frequency shifter | **Shift** | ⬜ |
| Pitch shifter / harmonizer | **Harmony** | ⬜ |
| Pitch correction (auto-tune style) | **Tune** | ⬜ |
| Vocoder | **Vocoder** | ⬜ |
| Volume / time gate sequencer (stutter, half-speed) | **Gates** | ⬜ |
| Scratch / tape stop | **Stop** | ⬜ |
| Stereo enhancer / shaper / spreader | **Width** | 🟡 mid/side |
| Balance, phase invert, mono, swap | **Utility** | ⬜ |
| Low-cut / bass enhancer | **Low end** | ⬜ |
| Spectrum, oscilloscope, dB meter | **Scope** | 🟡 master analyzer |
| Envelope / peak / LFO / X-Y controllers | **Mod sources** | ⬜ |
| Formula controller | **Formula** | ⬜ (later) |
| Patch bay for chaining effects with routing | **Patcher** | ⬜ |
| Visualizer for videos | **Visuals** | ⬜ (later) |

---

## 5. Options and app

Already in: audio, MIDI, file and theme settings, project info, about, the updater.

Missing:
- Project general settings (time signature, PPQ, swing mix, tuning) ⬜.
- Toolbar editing (show or hide panels) ⬜.
- A debugging info page ⬜.

---

## Phases

1. **Piano roll:** new look plus the missing tools. **Done**, except the note inspector, glide notes, extra event lanes, a zoom tool and scripts, which move to phase 2.
2. **Channel rack:** graph editor lanes, channel settings, layers.
3. **Playlist and automation:** knife/mute/scrub, tempo lanes, event editor and automation recording.
4. **Mixer:** track properties, snapshots, plugin delay compensation.
5. **Wave desk:** the audio editor.
6. **Browser and workflow:** project tree, step entry, controller presets, loudness presets, tuner, notebook, clock.
7. **Effects batch 1:** Curve EQ UI, Multiband, Punch, Gate, Clipper, Shaper, Flanger, Taps, Width, Utility.
8. **Instruments batch 1:** Trio editor, Acid line, Pads, Zones, Kick lab, Tables (wavetable).
9. **The rest:** Partials, Matrix FM, SF2, Grains UI, Space, Tune, Vocoder, Gates, Harmony, Patcher, mod sources.

The follow-up items (templates, knob precision, crash report file, loudness presets, CLAP on Windows) are folded into the phases above. Retiring Tauri runs alongside, as in ROADMAP.
