// Generated from CHANGELOG.md by `npm run changelog:sync`. Do not edit by hand.

/** What this build carries beyond the last release, shown first in the Changelog tab. */
export const UNRELEASED_GROUPS: { title: string; items: string[] }[] = [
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
