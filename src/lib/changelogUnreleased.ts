// Generated from CHANGELOG.md by `npm run changelog:sync`. Do not edit by hand.

/** What this build carries beyond the last release, shown first in the Changelog tab. */
export const UNRELEASED_GROUPS: { title: string; items: string[] }[] = [
  {
    title: "Piano roll tool windows",
    items: [
      "Every piano roll tool now opens its own small window, laid out like a hardware panel: knobs, switches and pickers in titled sections, presets in the title bar, and Reset and Accept at the bottom. The roll previews every turn of a knob; Accept keeps the result as one undo step and ✕ puts the notes back.",
      "Thirteen windows: Quantizer (start, sensitivity, duration and how ends move), Chopper (five chop patterns, absolute or per note, decay), Arpeggiator (four directions, up to four octaves, range pattern, gate), Strum (time, velocity and end with tension curves, alternating direction), Flam (time, velocity, up to four strokes, before or after), Articulate, Thin out (period, remove every, time distortion, stretch to compensate), Fit to range (key, scale, snap direction and a keyboard to pick the range), Mirror, Scale levels, LFO (start and end settings, four shapes, phase), Randomizer and Riff maker (melody, chords, arpeggio, mirror, levels, articulation and key in one window, with Throw dice).",
      "Tools ▾ now lists quick one-click actions on the left and the tool windows on the right; Generate ▾ opens the Randomizer and Riff maker windows.",
    ],
  },
  {
    title: "Fixes",
    items: [
      "The piano roll opens on the channel's notes instead of the top of the keyboard, so a drum channel no longer looks empty.",
      "The piano roll grid fills the window; bars past the pattern's end are shaded, and drawing there lengthens the pattern.",
      "A plainer desktop look, closer to KDE and Xfce: toolbar buttons are flat text that looks pressed in when switched on, groups are split by thin lines, hovered menu rows and buttons get a dark, muted bar in the theme's colour, dialog buttons keep a simple frame, and the open tab joins the page under it. No more glows or coloured edge bars.",
      "Menu flyouts open beside the menu instead of overlapping it. The row whose flyout is open stays highlighted instead of looking greyed out, and greyed-out rows no longer open flyouts.",
      "Updates install even when the update feed spells the version differently from the package's signature (for example `1.1.4+build.142` against `1.1.4`), or when the signature carries no version. Every package is still checked against the release key, and an older version is still refused.",
    ],
  },
];
