//! History tab: project snapshots for this session. One is taken
//! automatically at most every 20 s while editing; Compare lists what changed
//! since a snapshot and Restore brings it back as one undoable edit.

use super::app::Studio;
use super::style::{self, tok};
use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use openbeats_app::snapshots::{clock, diff, now_ms, side_by_side};

impl Studio {
    pub fn render_history(&self, cx: &Context<Self>) -> impl IntoElement {
        let count = self.snapshots.entries.len();
        let summary = if count == 0 {
            self.tr(
                "Nothing captured yet. One is taken automatically as you edit, or save one now.",
            )
        } else {
            self.trf(
                "{count} saved. Restoring never touches the undo stack.",
                &[("count", count.to_string())],
            )
        };
        let rows = self.snapshots.entries.iter().map(|snap| {
            let (cmp, res, del) = (snap.id.clone(), snap.id.clone(), snap.id.clone());
            let open = self.comparing.as_deref() == Some(snap.id.as_str());
            let label = match snap.label.as_str() {
                "Auto" => self.tr("Auto"),
                "Manual" => self.tr("Manual"),
                other => other.to_string().into(),
            };
            let side = (open && self.compare_side)
                .then(|| self.render_side_by_side(&snap.project, clock(snap.at), cx));
            let changes = (open && !self.compare_side).then(|| {
                let list = diff(&snap.project, &self.project);
                let body: Vec<SharedString> = list
                    .iter()
                    .map(|c| self.trf_dyn(c.template, &c.vars))
                    .collect();
                div()
                    .mt(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .border_l_2()
                    .border_color(rgb(tok::ACCENT()))
                    .rounded(px(4.))
                    .bg(style::alpha(tok::ACCENT(), 0.06))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(tok::DIM()))
                            .child(self.tr("Changes since this snapshot")),
                    )
                    .when(body.is_empty(), |d| {
                        d.child(div().text_size(px(11.)).text_color(rgb(tok::DIM())).child(
                            self.tr("No differences: the project is the same as this snapshot."),
                        ))
                    })
                    .children(
                        body.into_iter()
                            .map(|t| div().pl(px(8.)).text_size(px(12.)).child(format!("• {t}"))),
                    )
            });
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .min_w(px(86.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(12.))
                                .child(clock(snap.at)),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(tok::DIM()))
                                .child(label),
                        )
                        .child(div().flex_1())
                        .child(
                            style::btn_ghost_small(
                                SharedString::from(format!("cmp-{}", snap.id)),
                                self.tr("Compare"),
                            )
                            .when(open, |b| {
                                b.bg(rgb(tok::ACCENT()))
                                    .border_color(rgb(tok::ACCENT()))
                                    .text_color(rgb(tok::ACCENT_TEXT()))
                            })
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.comparing =
                                        if this.comparing.as_deref() == Some(cmp.as_str()) {
                                            None
                                        } else {
                                            Some(cmp.clone())
                                        };
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            style::btn_ghost_small(
                                SharedString::from(format!("res-{}", snap.id)),
                                self.tr("Restore"),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let Some(snap) = this.snapshots.get(&res).cloned() else {
                                        return;
                                    };
                                    this.edit(None, cx, |p| *p = snap.project.clone());
                                    this.comparing = None;
                                    this.status = this.trf(
                                        "Restored the snapshot from {time}",
                                        &[("time", clock(snap.at))],
                                    );
                                },
                            )),
                        )
                        .child(
                            style::btn_ghost_small(
                                SharedString::from(format!("del-{}", snap.id)),
                                self.tr("Delete"),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.snapshots.remove(&del);
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .when(open, |d| {
                    d.child(
                        div()
                            .mt(px(6.))
                            .flex()
                            .gap(px(6.))
                            .child(
                                style::btn_ghost_small(
                                    "cmp-view",
                                    self.tr(if self.compare_side {
                                        "List of changes"
                                    } else {
                                        "Side by side"
                                    }),
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.compare_side = !this.compare_side;
                                        cx.notify();
                                    },
                                )),
                            )
                            .when(self.compare_side, |d| {
                                d.child(
                                    style::btn_ghost_small(
                                        "cmp-all",
                                        self.tr(if self.compare_all {
                                            "Only differences"
                                        } else {
                                            "Show everything"
                                        }),
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.compare_all = !this.compare_all;
                                            cx.notify();
                                        },
                                    )),
                                )
                            }),
                    )
                })
                .children(changes)
                .children(side)
        });
        let sub = |t: SharedString| {
            div()
                .text_size(px(11.))
                .text_color(rgb(tok::DIM()))
                .child(t)
        };
        div()
            .id("history")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            // Without this the page is stretched to the panel's height, so
            // nothing overflows and the wheel has nothing to scroll.
            .items_start()
            .child(
                div()
                    .w_full()
                    .max_w(px(1000.))
                    .pt(px(18.))
                    .px(px(22.))
                    .pb(px(46.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(9.))
                                            .text_color(rgb(tok::DIM()))
                                            .child(self.tr("History").to_uppercase()),
                                    )
                                    .child(
                                        div()
                                            .mt(px(3.))
                                            .mb(px(4.))
                                            .text_size(px(20.))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(self.tr("Project snapshots")),
                                    )
                                    .child(sub(summary)),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.))
                                    .child(
                                        style::btn_ghost_small("snap-now", "")
                                            .child(style::icon("wave", 12., tok::TEXT()))
                                            .child(self.tr("Capture now"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.snapshots.capture(
                                                    &this.project,
                                                    "Manual",
                                                    now_ms(),
                                                );
                                                this.status = this.tr("Snapshot saved");
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        style::btn_ghost_small("snap-clear", self.tr("Clear all"))
                                            .when(count == 0, |b| b.opacity(0.45).cursor_default())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.snapshots.clear();
                                                this.comparing = None;
                                                this.status = this.tr("Snapshots cleared");
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .when(count == 0, |d| {
                        d.child(sub(self.tr("Snapshots stay in memory for this session.")))
                    })
                    .child(
                        div()
                            .mt(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .children(rows),
                    ),
            )
    }

    /// Snapshot and current project in two columns, row by row.
    fn render_side_by_side(
        &self,
        snapshot: &openbeats_app::model::Project,
        when: String,
        _cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let rows = side_by_side(snapshot, &self.project);
        let shown: Vec<_> = rows
            .iter()
            .filter(|r| self.compare_all || r.changed())
            .collect();
        let missing = || self.tr("(not there)");
        let cell = |text: SharedString, changed: bool, dim: bool| {
            div()
                .flex_1()
                .min_w(px(0.))
                .px(px(8.))
                .py(px(3.))
                .text_size(px(11.5))
                .when(changed, |d| d.bg(style::alpha(tok::ACCENT(), 0.10)))
                .when(dim, |d| d.text_color(rgb(tok::DIM())))
                .child(text)
        };
        let mut table = div()
            .mt(px(8.))
            .flex()
            .flex_col()
            .border_1()
            .border_color(rgb(tok::BORDER()))
            .rounded(px(4.))
            .child(
                div()
                    .flex()
                    .bg(style::alpha(tok::WHITE, 0.04))
                    .child(cell(self.tr("Item"), false, true).max_w(px(170.)))
                    .child(cell(
                        self.trf("Snapshot ({time})", &[("time", when)]),
                        false,
                        true,
                    ))
                    .child(cell(self.tr("Now"), false, true)),
            );
        if shown.is_empty() {
            return table
                .child(cell(
                    self.tr("No differences: the project is the same as this snapshot."),
                    false,
                    true,
                ))
                .into_any_element();
        }
        let mut section = "";
        for row in shown {
            if row.section != section {
                section = row.section;
                table = table.child(
                    div()
                        .px(px(8.))
                        .pt(px(6.))
                        .pb(px(2.))
                        .text_size(px(9.5))
                        .text_color(rgb(tok::DIM()))
                        .child(self.tr_dyn(section).to_uppercase()),
                );
            }
            let changed = row.changed();
            table = table.child(
                div()
                    .flex()
                    .child(cell(self.tr_dyn(&row.label), false, false).max_w(px(170.)))
                    .child(cell(
                        row.before.clone().map(Into::into).unwrap_or_else(missing),
                        changed,
                        row.before.is_none(),
                    ))
                    .child(cell(
                        row.after.clone().map(Into::into).unwrap_or_else(missing),
                        changed,
                        row.after.is_none(),
                    )),
            );
        }
        table.into_any_element()
    }
}
