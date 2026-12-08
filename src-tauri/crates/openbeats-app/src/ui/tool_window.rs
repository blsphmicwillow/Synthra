//! Piano roll tool windows: a small floating window per tool with knobs,
//! switches and option pickers in titled sections, presets in the title
//! bar and Reset / Accept at the bottom. The roll previews every change
//! live; Accept keeps the result as one undo step and ✕ puts the notes back.

use super::app::{Studio, ValueTarget};
use super::piano_roll::jitter;
use super::style::{self, alpha, tok};
use super::widgets::button;
use gpui::{div, prelude::*, px, rgb, Context, MouseButton, MouseDownEvent, SharedString};
use openbeats_app::model::Note;
use openbeats_app::note_tools::{Ids, SCALES};
use openbeats_app::roll_tools::{self as rt, Ctx, Kind, Spec, Tool, Values};

type Run = Box<dyn Fn(&mut Studio, &mut Context<Studio>)>;

pub struct ToolWindow {
    pub spec: Spec,
    pub values: Values,
    pub channel: String,
    /// The notes as they were when the window opened.
    pub original: Vec<Note>,
    pub ids: Ids,
    pub preset: Option<usize>,
}

impl Studio {
    fn tool_ctx(&self) -> Ctx<'static> {
        Ctx {
            root: self.scale_root,
            scale: self.scale,
            intervals: SCALES[self.scale.min(SCALES.len() - 1)].1,
            steps: self
                .project
                .pattern_steps(&self.project.current_pattern)
                .max(16) as f64,
        }
    }

    /// Opens `tool`'s window on the selected notes (or every note).
    pub(crate) fn open_tool_window(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.open_menu = None;
        let Some(channel) = self.selected_channel() else {
            return;
        };
        let spec = rt::spec(tool);
        let ids = self.roll_targets(&channel);
        if ids.is_empty() && !spec.generates {
            self.status = self.tr("Draw some notes first");
            cx.notify();
            return;
        }
        let values = rt::defaults(&spec, &self.tool_ctx());
        self.tool_window = Some(ToolWindow {
            spec,
            values,
            original: self.project.notes(&channel).to_vec(),
            channel,
            ids,
            preset: None,
        });
        self.preview_tool(cx);
    }

    /// Re-runs the tool on the original notes and shows the result.
    fn preview_tool(&mut self, cx: &mut Context<Self>) {
        let ctx = self.tool_ctx();
        let Some(w) = &self.tool_window else {
            return;
        };
        let next = rt::apply(w.spec.tool, &w.values, &w.original, &w.ids, &ctx);
        let channel = w.channel.clone();
        if w.spec.generates {
            let old: Ids = w.original.iter().map(|n| n.id.clone()).collect();
            self.selection = next
                .iter()
                .filter(|n| !old.contains(&n.id))
                .map(|n| n.id.clone())
                .collect();
        } else {
            self.selection.retain(|id| next.iter().any(|n| &n.id == id));
        }
        self.edit_quiet(cx, |p| p.set_notes(&channel, next));
    }

    pub(crate) fn tool_value(&self, key: &str) -> f64 {
        self.tool_window
            .as_ref()
            .and_then(|w| w.values.get(key).copied())
            .unwrap_or(0.0)
    }

    pub(crate) fn set_tool_value(&mut self, key: &'static str, v: f64, cx: &mut Context<Self>) {
        let Some(w) = &mut self.tool_window else {
            return;
        };
        let Some(p) = w.spec.params.iter().find(|p| p.key == key) else {
            return;
        };
        w.values.insert(key, rt::snap_value(p.kind, v));
        w.preset = None;
        self.preview_tool(cx);
    }

    fn tool_preset(&mut self, step: i32, cx: &mut Context<Self>) {
        let ctx = self.tool_ctx();
        let Some(w) = &mut self.tool_window else {
            return;
        };
        let count = w.spec.presets.len() as i32;
        if count == 0 {
            return;
        }
        let next = match w.preset {
            Some(i) => (i as i32 + step).rem_euclid(count),
            None if step < 0 => count - 1,
            None => 0,
        } as usize;
        w.values = rt::preset(&w.spec, &ctx, next);
        w.preset = Some(next);
        self.preview_tool(cx);
    }

    fn tool_reset(&mut self, cx: &mut Context<Self>) {
        let ctx = self.tool_ctx();
        if let Some(w) = &mut self.tool_window {
            w.values = rt::defaults(&w.spec, &ctx);
            w.preset = None;
        }
        self.preview_tool(cx);
    }

    /// New random seeds for every seed control.
    fn tool_dice(&mut self, cx: &mut Context<Self>) {
        let mut rnd = jitter();
        if let Some(w) = &mut self.tool_window {
            for p in w.spec.params.iter().filter(|p| p.kind == Kind::Seed) {
                w.values.insert(p.key, (1.0 + rnd() * 9998.0).round());
            }
        }
        self.preview_tool(cx);
    }

    /// Keeps the result as one undo step.
    fn tool_accept(&mut self, cx: &mut Context<Self>) {
        let Some(w) = self.tool_window.take() else {
            return;
        };
        let result = self.project.notes(&w.channel).to_vec();
        self.project.set_notes(&w.channel, w.original.clone());
        let channel = w.channel.clone();
        self.edit(None, cx, |p| p.set_notes(&channel, result));
        self.status = self.tr(w.spec.title);
        cx.notify();
    }

    /// Closes the window and puts the notes back.
    pub(crate) fn tool_cancel(&mut self, cx: &mut Context<Self>) {
        let Some(w) = self.tool_window.take() else {
            return;
        };
        let ids: Ids = w.original.iter().map(|n| n.id.clone()).collect();
        self.selection.retain(|id| ids.contains(id));
        self.edit_quiet(cx, |p| p.set_notes(&w.channel, w.original));
    }

    pub(crate) fn render_tool_window(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let Some(w) = &self.tool_window else {
            return div().into_any_element();
        };
        let spec = &w.spec;
        let light_on = |section: &str| {
            spec.params
                .iter()
                .find(|p| p.kind == Kind::Light && p.section == section)
                .map(|p| self.tool_value(p.key) >= 0.5)
        };
        let mut sections: Vec<&'static str> = Vec::new();
        for p in &spec.params {
            if !sections.contains(&p.section) {
                sections.push(p.section);
            }
        }
        let arrow = |id: SharedString, text: &'static str, run: Run| {
            div()
                .id(id)
                .px(px(4.))
                .cursor_pointer()
                .text_color(rgb(tok::DIM()))
                .hover(|d| d.text_color(rgb(tok::TEXT())))
                .child(text)
                .on_click(cx.listener(move |this, _, _, cx| run(this, cx)))
        };
        // ‹ value › picker for options and seeds.
        let stepper =
            |key: &'static str, label: SharedString, text: SharedString, count: Option<usize>| {
                let step = move |d: f64| -> Run {
                    Box::new(move |this: &mut Studio, cx: &mut Context<Studio>| {
                        let v = this.tool_value(key) + d;
                        let v = match count {
                            Some(n) => v.rem_euclid(n as f64),
                            None => v.max(1.0),
                        };
                        this.set_tool_value(key, v, cx)
                    })
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(8.5))
                            .text_color(rgb(tok::DIM()))
                            .child(label.to_uppercase()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(20.))
                            .min_w(px(92.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .bg(alpha(tok::BLACK, 0.25))
                            .child(arrow(format!("tw-{key}-dn").into(), "‹", step(-1.0)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_center()
                                    .text_size(px(10.5))
                                    .whitespace_nowrap()
                                    .child(text),
                            )
                            .child(arrow(format!("tw-{key}-up").into(), "›", step(1.0))),
                    )
            };
        let led = |lit: bool| {
            div()
                .size(px(8.))
                .flex_none()
                .rounded(px(1.))
                .border_1()
                .border_color(rgb(if lit { tok::ACCENT() } else { tok::BORDER() }))
                .bg(if lit {
                    rgb(tok::ACCENT()).into()
                } else {
                    alpha(tok::BLACK, 0.3)
                })
        };

        let mut body = div().flex();
        for (si, section) in sections.iter().enumerate() {
            let enabled = light_on(section).unwrap_or(true);
            let light = spec
                .params
                .iter()
                .find(|p| p.kind == Kind::Light && p.section == *section)
                .map(|p| p.key);
            let mut header = div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(9.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(tok::DIM()));
            if let Some(key) = light {
                header = header.child(
                    div()
                        .id(SharedString::from(format!("tw-light-{key}")))
                        .cursor_pointer()
                        .child(led(enabled))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let v = 1.0 - this.tool_value(key);
                            this.set_tool_value(key, v, cx)
                        })),
                );
            }
            header = header.child(self.tr(section).to_uppercase());
            let mut knobs = div().flex().flex_wrap().gap(px(10.)).items_start();
            let mut pickers = div().flex().flex_col().gap(px(6.));
            let mut switches = div().flex().flex_col().gap(px(5.));
            let (mut nk, mut np, mut ns) = (0, 0, 0);
            for p in spec.params.iter().filter(|p| p.section == *section) {
                let value = self.tool_value(p.key);
                let key = p.key;
                match p.kind {
                    Kind::Knob { min, max, .. } => {
                        nk += 1;
                        let per_px = (max - min) / 150.0;
                        let target = ValueTarget::RollTool(key);
                        let t = target.clone();
                        knobs = knobs.child(
                            style::knob(
                                SharedString::from(format!("tw-k-{key}")),
                                34.,
                                ((value - min) / (max - min)) as f32,
                                Some(self.tr(p.label)),
                                rt::format(p.kind, value).into(),
                            )
                            .on_scroll_wheel(Self::wheel(target, per_px, min, max, cx))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                                    this.start_value_drag(
                                        t.clone(),
                                        f32::from(ev.position.y),
                                        per_px,
                                        min,
                                        max,
                                    )
                                }),
                            ),
                        );
                    }
                    Kind::Choice(options) => {
                        np += 1;
                        let text = rt::format(p.kind, value);
                        let text = if options.len() == 12 {
                            text
                        } else {
                            self.tr_dyn(&text).to_string()
                        };
                        pickers = pickers.child(stepper(
                            key,
                            self.tr(p.label),
                            text.into(),
                            Some(options.len()),
                        ));
                    }
                    Kind::Seed => {
                        np += 1;
                        pickers = pickers.child(stepper(
                            key,
                            self.tr("Seed"),
                            rt::format(p.kind, value).into(),
                            None,
                        ));
                    }
                    Kind::Switch => {
                        ns += 1;
                        let lit = value >= 0.5;
                        switches = switches.child(
                            div()
                                .id(SharedString::from(format!("tw-s-{key}")))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .cursor_pointer()
                                .text_size(px(10.5))
                                .child(led(lit))
                                .child(self.tr(p.label))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let v = 1.0 - this.tool_value(key);
                                    this.set_tool_value(key, v, cx)
                                })),
                        );
                    }
                    Kind::Light => {}
                }
            }
            let mut content = div()
                .flex()
                .gap(px(12.))
                .items_start()
                .when(!enabled, |d| d.opacity(0.4));
            if np > 0 {
                content = content.child(pickers);
            }
            if nk > 0 {
                content = content.child(knobs);
            }
            if ns > 0 {
                content = content.child(switches);
            }
            let mut col = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(12.))
                .py(px(9.))
                .when(si > 0, |d| d.border_l_1().border_color(rgb(tok::BORDER())))
                .child(header)
                .child(content);
            if spec.keyboard && *section == "Keyboard range" {
                col = col.child(self.tool_keyboard(cx));
            }
            body = body.child(col);
        }

        let preset_name: SharedString = match w.preset {
            Some(i) => self.tr(spec.presets[i].0),
            None => self.tr("(custom)"),
        };
        let has_seed = spec.params.iter().any(|p| p.kind == Kind::Seed);
        let title_bar = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(26.))
            .px(px(10.))
            .bg(style::vgrad(tok::PANEL3(), tok::PANEL2()))
            .border_b_1()
            .border_color(rgb(tok::BORDER()))
            .child(style::icon("sliders", 11., tok::ACCENT()))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(self.tr(spec.title)),
            )
            .child(div().flex_1())
            .when(!spec.presets.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(18.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(rgb(tok::BORDER()))
                        .bg(alpha(tok::BLACK, 0.25))
                        .child(arrow(
                            "tw-preset-dn".into(),
                            "‹",
                            Box::new(|t, cx| t.tool_preset(-1, cx)),
                        ))
                        .child(
                            div()
                                .min_w(px(120.))
                                .text_center()
                                .text_size(px(10.))
                                .child(preset_name),
                        )
                        .child(arrow(
                            "tw-preset-up".into(),
                            "›",
                            Box::new(|t, cx| t.tool_preset(1, cx)),
                        )),
                )
            })
            .child(
                div()
                    .id("tw-close")
                    .px(px(4.))
                    .cursor_pointer()
                    .text_color(rgb(tok::DIM()))
                    .hover(|d| d.text_color(rgb(tok::TEXT())))
                    .child("✕")
                    .on_click(cx.listener(|this, _, _, cx| this.tool_cancel(cx))),
            );
        let footer = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(7.))
            .border_t_1()
            .border_color(rgb(tok::BORDER()))
            .bg(alpha(tok::BLACK, 0.12))
            .when(has_seed, |d| {
                d.child(
                    button("tw-dice", self.tr("Throw dice"), false)
                        .child(style::icon("dice", 11., tok::TEXT()))
                        .on_click(cx.listener(|this, _, _, cx| this.tool_dice(cx))),
                )
            })
            .child(div().flex_1())
            .child(
                button("tw-reset", self.tr("Reset"), false)
                    .on_click(cx.listener(|this, _, _, cx| this.tool_reset(cx))),
            )
            .child(
                button("tw-accept", self.tr("Accept"), true)
                    .on_click(cx.listener(|this, _, _, cx| this.tool_accept(cx))),
            );

        // A clear layer over the app: the roll stays visible for the
        // preview but cannot be edited underneath the open tool.
        div()
            .id("tool-window-layer")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(110.))
            .occlude()
            .child(
                div()
                    .id("tool-window")
                    .flex()
                    .flex_col()
                    .max_w(gpui::relative(0.94))
                    .overflow_hidden()
                    .bg(rgb(tok::PANEL()))
                    .border_1()
                    .border_color(rgb(tok::BORDER()))
                    .rounded(px(4.))
                    .shadow(vec![gpui::BoxShadow {
                        color: alpha(tok::BLACK, 0.6),
                        offset: gpui::point(px(0.), px(12.)),
                        blur_radius: px(32.),
                        spread_radius: px(0.),
                    }])
                    .child(title_bar)
                    .child(body)
                    .child(footer),
            )
            .into_any_element()
    }

    /// The keyboard under "Keyboard range": keys outside the range are dark;
    /// a click moves whichever end of the range is nearer.
    fn tool_keyboard(&self, cx: &Context<Self>) -> gpui::AnyElement {
        let (lo, hi) = (
            self.tool_value("low") as i32,
            self.tool_value("high") as i32,
        );
        let root = self.tool_value("key") as i32;
        let mut row = div()
            .flex()
            .h(px(30.))
            .border_1()
            .border_color(rgb(tok::BORDER()));
        for p in 24..=108 {
            let black = matches!(p % 12, 1 | 3 | 6 | 8 | 10);
            let inside = (lo.min(hi)..=hi.max(lo)).contains(&p);
            let base = if black { 0x1a1d24 } else { 0xd8dce4 };
            let mut key = div()
                .id(SharedString::from(format!("tw-key-{p}")))
                .w(px(4.))
                .h_full()
                .bg(rgb(base))
                .when(!inside, |d| d.opacity(0.28))
                .when(p % 12 == 0, |d| {
                    d.border_l_1().border_color(alpha(tok::BLACK, 0.6))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        let (lo, hi) = (this.tool_value("low"), this.tool_value("high"));
                        let key = if (p as f64 - lo).abs() <= (p as f64 - hi).abs() {
                            "low"
                        } else {
                            "high"
                        };
                        this.set_tool_value(key, p as f64, cx)
                    }),
                );
            if inside && (p - root).rem_euclid(12) == 0 {
                key = key.child(div().mt(px(20.)).h(px(6.)).bg(rgb(tok::ACCENT())));
            }
            row = row.child(key);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(row)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(9.))
                    .text_color(rgb(tok::DIM()))
                    .child(rt::note_name(lo.min(hi)))
                    .child(rt::note_name(hi.max(lo))),
            )
            .into_any_element()
    }
}
