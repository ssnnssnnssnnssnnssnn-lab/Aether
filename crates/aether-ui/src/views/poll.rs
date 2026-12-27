//! Polls: message poll card (official default layout), voting/results state,
//! and the "Create a Poll" modal (ported from Discord web modules `306417` /
//! `119591` / `951727` / `180662` / `7ffc1daf05c8fc1b.js`).

use chrono::{DateTime, Duration, Utc};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

use aether_models::{Message, Poll, PollAnswer, PollEmoji, PollMedia, ReactionEmoji};
use aether_net::events::PollDraftAnswer;

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::theme;

// ── Palette (theme-darker poll tokens from 952007.c35e970d024cff5f.css) ────
#[allow(non_snake_case)]
fn POLL_CARD_BG() -> Color32 {
    theme::palette().background_base_lower
}
#[allow(non_snake_case)]
fn POLL_ANSWER_BG() -> Color32 {
    theme::palette().background_base_low
}
#[allow(non_snake_case)]
fn POLL_TEXT() -> Color32 {
    theme::palette().text_strong
}
#[allow(non_snake_case)]
fn POLL_MUTED() -> Color32 {
    theme::palette().text_muted
}
const POLL_BORDER: Color32 = Color32::from_rgba_premultiplied(14, 14, 14, 14);
#[allow(non_snake_case)]
fn POLL_BRAND_FG() -> Color32 {
    theme::palette().text_brand
}
#[allow(non_snake_case)]
fn POLL_INPUT_BG() -> Color32 {
    theme::palette().background_base_lowest
}
const POLL_VOTED_FILL: Color32 = Color32::from_rgba_premultiplied(18, 20, 48, 51); // brand-500 @ 20%
const POLL_RESULTS_FILL: Color32 = Color32::from_rgba_premultiplied(24, 24, 26, 41); // opacity-16
const POLL_VICTOR_FILL: Color32 = Color32::from_rgba_premultiplied(7, 33, 18, 51); // green-360 @ 20%
const POLL_VICTOR_BORDER: Color32 = theme::raw(0x23a55a);

const DURATIONS: [(u32, &str); 7] = [
    (1, "1 hour"),
    (4, "4 hours"),
    (8, "8 hours"),
    (24, "24 hours"),
    (72, "3 days"),
    (168, "1 week"),
    (336, "2 weeks"),
];

// ── Poll media helpers ──────────────────────────────────────────────────────

#[derive(Clone)]
enum MediaDraw {
    None,
    Texture(eframe::egui::TextureId),
    Glyph(String),
    Placeholder,
}

fn emoji_texture(
    textures: &mut crate::textures::TextureStore,
    emoji: &PollEmoji,
) -> (Option<eframe::egui::TextureId>, String) {
    if let Some(id) = emoji.id {
        let url = crate::assets::custom_emoji_url(
            &id.to_string(),
            emoji.animated,
        );
        textures.request(&url);
        let glyph = emoji
            .name
            .clone()
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!(":{id}:"));
        if let Some(tex) = textures.get(&url) {
            return (Some(tex.id()), glyph);
        }
        return (None, glyph);
    }
    let name = emoji.name.clone().unwrap_or_default();
    if let Some(entry) = crate::assets::emoji_for_unicode(&name) {
        let url = crate::assets::emoji_url(&entry.file);
        textures.request(&url);
        if let Some(tex) = textures.get(&url) {
            return (Some(tex.id()), name);
        }
    }
    (None, name)
}

fn unicode_emoji_texture(
    textures: &mut crate::textures::TextureStore,
    unicode: &str,
) -> Option<eframe::egui::TextureId> {
    let entry = crate::assets::emoji_for_unicode(unicode)?;
    let url = crate::assets::emoji_url(&entry.file);
    textures.request(&url);
    textures.get(&url).map(|t| t.id())
}

fn media_draw(
    textures: &mut crate::textures::TextureStore,
    m: &Message,
    media: &PollMedia,
) -> MediaDraw {
    if let Some(att_id) = media.attachment_ids.first() {
        if let Some(att) = m
            .attachments
            .iter()
            .find(|a| a.id.to_string() == *att_id || a.filename == *att_id)
        {
            let url = att
                .proxy_url
                .clone()
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| att.url.clone());
            textures.request(&url);
            if let Some(tex) = textures.get(&url) {
                return MediaDraw::Texture(tex.id());
            }
            return MediaDraw::Placeholder;
        }
    }
    if let Some(emoji) = &media.emoji {
        let (tex, glyph) = emoji_texture(textures, emoji);
        return match tex {
            Some(id) => MediaDraw::Texture(id),
            None if !glyph.is_empty() => MediaDraw::Glyph(glyph),
            None => MediaDraw::None,
        };
    }
    MediaDraw::None
}

fn draw_media(p: &egui::Painter, rect: Rect, media: &MediaDraw) {
    match media {
        MediaDraw::Texture(id) => {
            p.image(
                *id,
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        MediaDraw::Glyph(glyph) => {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                glyph,
                FontId::proportional(rect.height().min(22.0)),
                POLL_TEXT(),
            );
        }
        MediaDraw::Placeholder => {
            theme::round_rect(p, rect, 4.0, POLL_INPUT_BG());
        }
        MediaDraw::None => {}
    }
}

// ── Poll state helpers ──────────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
pub struct AnswerStats {
    pub votes: u32,
    pub did_vote: bool,
}

pub fn answer_stats(m: &Message, poll: &Poll, answer_id: u32) -> AnswerStats {
    if let Some(r) = m
        .reactions
        .iter()
        .find(|r| r.emoji.id == Some(answer_id as u64))
    {
        return AnswerStats {
            votes: r.vote_count(),
            did_vote: r.did_vote(),
        };
    }
    if let Some(results) = &poll.results {
        if let Some(c) = results
            .answer_counts
            .iter()
            .find(|c| c.id == answer_id)
        {
            return AnswerStats {
                votes: c.count,
                did_vote: c.me_voted,
            };
        }
    }
    AnswerStats::default()
}

pub fn voted_answer_ids(m: &Message, poll: &Poll) -> Vec<u32> {
    poll.answers
        .iter()
        .filter_map(|a| {
            let s = answer_stats(m, poll, a.answer_id);
            s.did_vote.then_some(a.answer_id)
        })
        .collect()
}

/// Poll votes are delivered through the reaction endpoints using an emoji id
/// equal to the poll answer id. Those synthetic reaction rows belong to the
/// poll card and must not be rendered as normal emoji reaction pills.
pub fn is_poll_vote_reaction(m: &Message, emoji: &ReactionEmoji) -> bool {
    let Some(poll) = m.poll.as_ref() else {
        return false;
    };
    emoji
        .id
        .is_some_and(|id| poll.answers.iter().any(|a| a.answer_id as u64 == id))
}

fn expiry_label(expiry: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Option<String> {
    let expiry = expiry?;
    if expiry <= now {
        return None;
    }
    let delta = expiry - now;
    let days = delta.num_days();
    if days > 1 {
        return Some(format!("{days}d left"));
    }
    let hours = delta.num_hours();
    if hours > 1 {
        return Some(format!("{hours}h left"));
    }
    let minutes = delta.num_minutes();
    if minutes <= 0 {
        Some("< 1m left".into())
    } else {
        Some(format!("{minutes}m left"))
    }
}


// ── Poll message card ───────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum PollAction {
    Select(u32),
    Submit,
    Remove,
    ToggleShowResults,
}

struct AnswerLayout {
    answer_id: u32,
    height: f32,
    label: std::sync::Arc<eframe::epaint::text::Galley>,
    media: MediaDraw,
    stats: AnswerStats,
    votes_label: String,
    percentage: u32,
    control_w: f32,
    did_vote: bool,
    is_victor: bool,
}

/// Render a message poll card inside the chat content column.
pub fn show_message(
    app: &mut AetherApp,
    ui: &mut egui::Ui,
    m: &Message,
    poll: &Poll,
    max_width: f32,
) {
    let width = max_width.min(472.0);
    if width < 120.0 {
        return;
    }
    let now = Utc::now();
    let expired = poll.is_expired(now)
        || poll.results.as_ref().is_some_and(|r| r.is_finalized);
    let mut state = app
        .store
        .poll_states
        .get(&m.id)
        .cloned()
        .unwrap_or_default();
    let has_voted = !voted_answer_ids(m, poll).is_empty();
    let show_results = has_voted || expired || state.show_results;
    let selectable = !expired && !has_voted && !state.show_results;
    let allow_multi = poll.allow_multiselect;

    let stats: Vec<AnswerStats> = poll
        .answers
        .iter()
        .map(|a| answer_stats(m, poll, a.answer_id))
        .collect();
    let total_votes: u32 = stats.iter().map(|s| s.votes).sum();
    let max_votes: u32 = stats.iter().map(|s| s.votes).max().unwrap_or(0);

    let painter = ui.painter().clone();
    let pad = 16.0;
    let inner_w = width - pad * 2.0;

    let question = painter.layout(
        poll.question_text().to_string(),
        FontId::proportional(16.0),
        POLL_TEXT(),
        inner_w,
    );
    let prompt_text = if !expired {
        Some(if allow_multi {
            "Select one or more answers"
        } else {
            "Select one answer"
        })
    } else {
        None
    };
    let prompt = prompt_text.map(|t| {
        painter.layout(
            t.to_string(),
            FontId::proportional(14.0),
            POLL_MUTED(),
            inner_w,
        )
    });

    // Measure answer rows (labels wrap to the width left after media / votes /
    // selection control).
    let mut layouts: Vec<AnswerLayout> = Vec::with_capacity(poll.answers.len());
    for (idx, answer) in poll.answers.iter().enumerate() {
        let st = stats[idx];
        let did_vote = st.did_vote;
        let is_victor = expired && st.votes >= max_votes && st.votes != 0;
        let percentage = if total_votes == 0 {
            0
        } else {
            ((st.votes as f32 / total_votes as f32) * 100.0).round() as u32
        };
        let votes_label = format!(
            "{} {}",
            st.votes,
            if st.votes == 1 { "vote" } else { "votes" }
        );
        let votes_label_w = if show_results {
            theme::measure(&painter, &votes_label, FontId::proportional(12.0)).x
        } else {
            0.0
        };
        let percentage_w = if show_results {
            theme::measure(
                &painter,
                &format!("{percentage}%"),
                FontId::proportional(16.0),
            )
            .x
        } else {
            0.0
        };
        let control_w = if selectable {
            if allow_multi {
                20.0
            } else {
                24.0
            }
        } else if did_vote {
            24.0
        } else {
            0.0
        };
        let media = media_draw(&mut app.textures, m, &answer.poll_media);
        let has_media = !matches!(media, MediaDraw::None);
        let left_media_w = if has_media { 24.0 + 8.0 } else { 0.0 };
        let mut right_w = 0.0;
        if show_results {
            right_w += votes_label_w + 8.0 + percentage_w;
        }
        if control_w > 0.0 {
            if right_w > 0.0 || show_results {
                right_w += 8.0;
            } else {
                // reserve gap between label and control only
            }
            right_w += control_w;
        }
        let label_gap = if right_w > 0.0 || left_media_w > 0.0 {
            8.0
        } else {
            0.0
        };
        let label_w = (inner_w - 32.0 - left_media_w - right_w - label_gap).max(32.0);
        let label_text = answer.poll_media.text.clone().unwrap_or_default();
        let label = painter.layout(
            label_text,
            FontId::proportional(14.0),
            POLL_TEXT(),
            label_w,
        );
        let row_h = (label.size().y + 16.0).max(50.0);
        layouts.push(AnswerLayout {
            answer_id: answer.answer_id,
            height: row_h,
            label,
            media,
            stats: st,
            votes_label,
            percentage,
            control_w,
            did_vote,
            is_victor,
        });
    }

    // Footer content/actions.
    let expiry_text = if expired {
        "Poll closed".to_string()
    } else {
        expiry_label(poll.expiry, now).unwrap_or_default()
    };
    let votes_total_label = format!(
        "{} {}",
        total_votes,
        if total_votes == 1 { "vote" } else { "votes" }
    );
    let footer_text = if expiry_text.is_empty() {
        votes_total_label.clone()
    } else {
        format!("{votes_total_label} ∙ {expiry_text}")
    };

    #[derive(PartialEq, Eq)]
    enum FooterAction {
        None,
        Submit,
        Remove,
        ToggleResults(&'static str),
    }
    let selected_any = !state.selected.is_empty();
    let can_submit = selected_any && !has_voted && !expired && !state.submitting;
    let footer_action = if expired {
        FooterAction::None
    } else if has_voted {
        if state.submitting {
            FooterAction::None
        } else {
            FooterAction::Remove
        }
    } else if state.show_results {
        FooterAction::ToggleResults("Go back to vote")
    } else if state.submitting {
        FooterAction::None
    } else {
        FooterAction::Submit
    };
    let show_results_link = !expired
        && !has_voted
        && !state.show_results
        && !state.submitting;
    let primary_label = match footer_action {
        FooterAction::Submit => "Vote",
        FooterAction::Remove => "Remove Vote",
        FooterAction::ToggleResults(l) => l,
        FooterAction::None => "",
    };
    let primary_is_primary = matches!(footer_action, FooterAction::Submit);
    let primary_enabled = match footer_action {
        FooterAction::Submit => can_submit,
        FooterAction::Remove => true,
        FooterAction::ToggleResults(_) => true,
        FooterAction::None => false,
    };
    let primary_w = if primary_label.is_empty() {
        0.0
    } else {
        (theme::measure(&painter, primary_label, FontId::proportional(14.0)).x + 32.0).max(60.0)
    };
    let link_label = "Show results";
    let link_w = if show_results_link {
        theme::measure(&painter, link_label, FontId::proportional(14.0)).x
    } else {
        0.0
    };

    // Measure total card height.
    let prompt_gap = if prompt.is_some() { 4.0 } else { 0.0 };
    let prompt_h = prompt.as_ref().map(|g| g.size().y).unwrap_or(0.0);
    let mut answers_h = 0.0;
    for (i, l) in layouts.iter().enumerate() {
        if i > 0 {
            answers_h += 8.0;
        }
        answers_h += l.height;
    }
    let footer_h = 32.0;
    let footer_top_gap = 16.0;
    let total_h = pad
        + question.size().y
        + prompt_gap
        + prompt_h
        + 8.0
        + answers_h
        + footer_top_gap
        + footer_h
        + pad;

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::hover());

    // Card background + subtle border.
    theme::round_rect(&painter, rect, 8.0, POLL_CARD_BG());
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0_f32, POLL_BORDER),
        StrokeKind::Inside,
    );

    let mut y = rect.top() + pad;
    let x = rect.left() + pad;
    let question_h = question.size().y;
    painter.galley(Pos2::new(x, y), question, POLL_TEXT());
    y += question_h + prompt_gap;
    if let Some(prompt) = prompt {
        painter.galley(Pos2::new(x, y), prompt, POLL_MUTED());
        y += prompt_h;
    }
    y += 8.0;

    // Answer rows.
    let mut action: Option<PollAction> = None;
    for l in &layouts {
        let row = Rect::from_min_size(Pos2::new(x, y), Vec2::new(inner_w, l.height));
        y += l.height + 8.0;
        let selected = state.selected.contains(&l.answer_id);
        let answer_interact_id = Id::new("poll-answer").with(m.id).with(l.answer_id);
        let resp = ui.interact(row, answer_interact_id, Sense::click());
        let outline_anim_id = answer_interact_id.with("outline");
        let hovered = resp.hovered();
        if selectable {
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                action = Some(PollAction::Select(l.answer_id));
            }
        }
        // Answer background (mod-muted over the card).
        theme::round_rect(&painter, row, 8.0, POLL_ANSWER_BG());

        // Percentage bar behind the content (z-order: fill first, then text).
        if show_results && total_votes > 0 && l.stats.votes > 0 {
            let fill_w = (row.width() * l.stats.votes as f32 / total_votes as f32)
                .clamp(0.0, row.width());
            let fill_col = if expired {
                if l.is_victor {
                    POLL_VICTOR_FILL
                } else {
                    POLL_RESULTS_FILL
                }
            } else if l.did_vote {
                POLL_VOTED_FILL
            } else {
                POLL_RESULTS_FILL
            };
            let fill_rect =
                Rect::from_min_size(row.min, Vec2::new(fill_w, row.height()));
            let radius = if fill_w >= row.width() - 0.5 {
                CornerRadius::same(8)
            } else {
                CornerRadius {
                    nw: 8,
                    sw: 8,
                    ne: 0,
                    se: 0,
                }
            };
            painter.add(egui::epaint::RectShape::filled(fill_rect, radius, fill_col));
        }

        // Outline priority: expired winner (green) > voted/selected brand >
        // hovered selectable strong border.
        let outline_target: Option<Color32> = if expired && l.is_victor {
            Some(POLL_VICTOR_BORDER)
        } else if !expired && l.did_vote {
            Some(POLL_BRAND_FG())
        } else if selectable && selected {
            Some(POLL_BRAND_FG())
        } else if selectable && hovered {
            Some(theme::rgba(0xffffff, 92))
        } else {
            None
        };
        let c = theme::animate_color(
            ui.ctx(),
            outline_anim_id,
            outline_target.unwrap_or(Color32::TRANSPARENT),
            100.0,
            theme::Easing::Ease,
        );
        if c.a() > 0 {
            painter.rect_stroke(
                row,
                8.0,
                Stroke::new(1.0_f32, c),
                StrokeKind::Inside,
            );
        }

        // Leading media (emoji / attachment image).
        let mut cx = row.left() + 16.0;
        let cy = row.center().y;
        let has_media = !matches!(l.media, MediaDraw::None);
        if has_media {
            draw_media(
                &painter,
                Rect::from_center_size(Pos2::new(cx + 12.0, cy), Vec2::splat(24.0)),
                &l.media,
            );
            cx += 24.0 + 8.0;
        }

        // Label (vertically centred).
        let label_pos = Pos2::new(cx, cy - l.label.size().y / 2.0);
        painter.galley(label_pos, l.label.clone(), POLL_TEXT());

        // Right side: votes + percentage + selection/check control.
        let mut right = row.right() - 16.0;
        let control_rect = if l.control_w > 0.0 {
            let r = Rect::from_center_size(
                Pos2::new(right - l.control_w / 2.0, cy),
                Vec2::new(l.control_w, l.control_w),
            );
            right -= l.control_w;
            Some(r)
        } else {
            None
        };
        if show_results {
            if control_rect.is_some() {
                right -= 8.0;
            }
            let pct_rect = painter.text(
                Pos2::new(right, cy),
                Align2::RIGHT_CENTER,
                format!("{}%", l.percentage),
                FontId::proportional(16.0),
                POLL_TEXT(),
            );
            right = pct_rect.left() - 8.0;
            painter.text(
                Pos2::new(right, cy),
                Align2::RIGHT_CENTER,
                &l.votes_label,
                FontId::proportional(12.0),
                POLL_TEXT(),
            );
        }
        if let Some(cr) = control_rect {
            if selectable {
                if allow_multi {
                    let box_rect = Rect::from_center_size(cr.center(), Vec2::splat(20.0));
                    if selected {
                        theme::round_rect(&painter, box_rect, 4.0, theme::BLURPLE);
                        let c = box_rect.center();
                        painter.line_segment(
                            [
                                Pos2::new(c.x - 4.5, c.y),
                                Pos2::new(c.x - 1.0, c.y + 3.5),
                            ],
                            Stroke::new(2.0_f32, Color32::WHITE),
                        );
                        painter.line_segment(
                            [
                                Pos2::new(c.x - 1.0, c.y + 3.5),
                                Pos2::new(c.x + 5.0, c.y - 3.5),
                            ],
                            Stroke::new(2.0_f32, Color32::WHITE),
                        );
                    } else {
                        painter.rect_stroke(
                            box_rect,
                            4.0,
                            Stroke::new(2.0_f32, theme::c(0xb5bac1)),
                            StrokeKind::Inside,
                        );
                    }
                } else {
                    // Radio button: 24px area, 2px ring + selected centre dot.
                    painter.circle_stroke(
                        cr.center(),
                        9.0,
                        Stroke::new(2.0_f32, theme::c(0xb5bac1)),
                    );
                    if selected {
                        painter.circle_filled(cr.center(), 4.5, theme::BLURPLE);
                    }
                }
            } else if l.did_vote {
                // CircleCheckIcon: filled circle + check mark.
                let circle_col = if expired {
                    if l.is_victor {
                        POLL_VICTOR_BORDER
                    } else {
                        theme::c(0x80848e)
                    }
                } else {
                    theme::BLURPLE
                };
                painter.circle_filled(cr.center(), 10.5, circle_col);
                let c = cr.center();
                painter.line_segment(
                    [
                        Pos2::new(c.x - 4.2, c.y),
                        Pos2::new(c.x - 1.0, c.y + 3.2),
                    ],
                    Stroke::new(2.0_f32, Color32::WHITE),
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x - 1.0, c.y + 3.2),
                        Pos2::new(c.x + 4.5, c.y - 3.2),
                    ],
                    Stroke::new(2.0_f32, Color32::WHITE),
                );
            }
        }
    }
    // Remove trailing gap after last answer if no footer.
    if footer_h > 0.0 {
        y += footer_top_gap - 8.0;
        let footer_y = y;
        let cy = footer_y + 16.0;
        let left_rect = painter.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            &footer_text,
            FontId::proportional(14.0),
            POLL_MUTED(),
        );
        let _ = left_rect;

        let mut primary_rect: Option<Rect> = None;
        if !primary_label.is_empty() {
            let pr = Rect::from_min_size(
                Pos2::new(rect.right() - pad - primary_w, footer_y),
                Vec2::new(primary_w, 32.0),
            );
            primary_rect = Some(pr);
            let resp = ui.interact(
                pr,
                Id::new("poll-primary").with(m.id),
                Sense::click(),
            );
            let resp = if primary_enabled {
                resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            } else {
                resp
            };
            let bg_target = if primary_is_primary {
                if !primary_enabled {
                    theme::c(0x4e5058)
                } else if resp.hovered() {
                    theme::BLURPLE_HOVER
                } else {
                    theme::BLURPLE
                }
            } else if resp.hovered() {
                theme::c(0x5d6069)
            } else {
                theme::c(0x4e5058)
            };
            let bg = theme::animate_color(
                ui.ctx(),
                resp.id.with("primary-bg"),
                bg_target,
                150.0,
                theme::Easing::EaseOut,
            );
            let fg = if primary_is_primary && !primary_enabled {
                theme::c(0xb5bac1)
            } else {
                Color32::WHITE
            };
            theme::round_rect(&painter, pr, 4.0, bg);
            painter.text(
                pr.center(),
                Align2::CENTER_CENTER,
                primary_label,
                FontId::proportional(14.0),
                fg,
            );
            if primary_enabled && resp.clicked() {
                action = Some(match footer_action {
                    FooterAction::Submit => PollAction::Submit,
                    FooterAction::Remove => PollAction::Remove,
                    FooterAction::ToggleResults(_) => PollAction::ToggleShowResults,
                    FooterAction::None => PollAction::ToggleShowResults,
                });
            }
        }
        if show_results_link {
            let right_edge = primary_rect
                .map(|r| r.left() - 16.0)
                .unwrap_or(rect.right() - pad);
            let link_rect = Rect::from_min_size(
                Pos2::new(right_edge - link_w, cy - 12.0),
                Vec2::new(link_w, 24.0),
            );
            let resp = ui
                .interact(
                    link_rect,
                    Id::new("poll-show-results").with(m.id),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let link_color = theme::animate_color(
                ui.ctx(),
                resp.id.with("label"),
                if resp.hovered() {
                    POLL_TEXT()
                } else {
                    POLL_MUTED()
                },
                150.0,
                theme::Easing::EaseOut,
            );
            painter.text(
                Pos2::new(right_edge, cy),
                Align2::RIGHT_CENTER,
                link_label,
                FontId::proportional(14.0),
                link_color,
            );
            if resp.clicked() {
                action = Some(PollAction::ToggleShowResults);
            }
        }
    }

    if let Some(action) = action {
        match action {
            PollAction::Select(answer_id) => {
                state.error = None;
                if let Some(pos) = state.selected.iter().position(|a| *a == answer_id) {
                    state.selected.remove(pos);
                } else {
                    if !allow_multi {
                        state.selected.clear();
                    }
                    state.selected.push(answer_id);
                }
                app.store.poll_states.insert(m.id, state);
            }
            PollAction::ToggleShowResults => {
                state.show_results = !state.show_results;
                state.selected.clear();
                state.error = None;
                app.store.poll_states.insert(m.id, state);
            }
            PollAction::Submit => {
                let answer_ids = state.selected.clone();
                if !answer_ids.is_empty() {
                    app.store.poll_states.insert(m.id, state);
                    submit_vote(app, m.channel_id, m.id, answer_ids);
                }
            }
            PollAction::Remove => {
                app.store.poll_states.insert(m.id, state);
                remove_vote(app, m.channel_id, m.id);
            }
        }
    }
}

// ── Voting actions (optimistic + REST rollback) ─────────────────────────────

fn poll_reaction_emoji(answer_id: u32) -> ReactionEmoji {
    ReactionEmoji {
        id: Some(answer_id as u64),
        name: Some(String::new()),
        animated: false,
    }
}

fn store_message(app: &AetherApp, channel_id: u64, message_id: u64) -> Option<Message> {
    app.store
        .messages
        .get(&channel_id)
        .and_then(|l| l.iter().find(|m| m.id == message_id))
        .cloned()
}

/// Optimistically move our vote from `old` to `new` by dispatching the same
/// local reaction add/remove events the official client synthesizes.
fn apply_vote_diff(
    app: &mut AetherApp,
    channel_id: u64,
    message_id: u64,
    old: &[u32],
    new: &[u32],
) {
    let me = app.store.me.as_ref().map(|u| u.id);
    for id in old.iter().filter(|id| !new.contains(id)) {
        app.store.apply_reaction_event(
            channel_id,
            message_id,
            &poll_reaction_emoji(*id),
            me,
            aether_net::events::ReactionAction::Remove,
        );
    }
    for id in new.iter().filter(|id| !old.contains(id)) {
        app.store.apply_reaction_event(
            channel_id,
            message_id,
            &poll_reaction_emoji(*id),
            me,
            aether_net::events::ReactionAction::Add,
        );
    }
}

pub fn submit_vote(app: &mut AetherApp, channel_id: u64, message_id: u64, answer_ids: Vec<u32>) {
    let Some(m) = store_message(app, channel_id, message_id) else {
        return;
    };
    let Some(poll) = m.poll.as_ref() else {
        return;
    };
    if poll.is_expired(Utc::now()) || answer_ids.is_empty() {
        return;
    }
    let old = voted_answer_ids(&m, poll);
    let state = app.store.poll_states.entry(message_id).or_default();
    if state.submitting {
        return;
    }
    state.previous_vote = Some(old.clone());
    state.submitting = true;
    state.error = None;
    apply_vote_diff(app, channel_id, message_id, &old, &answer_ids);
    if app.store.demo {
        if let Some(state) = app.store.poll_states.get_mut(&message_id) {
            state.submitting = false;
            state.previous_vote = None;
            state.selected.clear();
            state.editing = false;
            state.show_results = false;
        }
        app.store
            .push_toast(aether_net::ToastKind::Success, "You have voted");
    } else {
        app.command(aether_net::Command::VotePoll {
            channel_id,
            message_id,
            answer_ids,
        });
    }
}

pub fn remove_vote(app: &mut AetherApp, channel_id: u64, message_id: u64) {
    let Some(m) = store_message(app, channel_id, message_id) else {
        return;
    };
    let Some(poll) = m.poll.as_ref() else {
        return;
    };
    let old = voted_answer_ids(&m, poll);
    if old.is_empty() {
        return;
    }
    let state = app.store.poll_states.entry(message_id).or_default();
    if state.submitting {
        return;
    }
    state.previous_vote = Some(old.clone());
    state.submitting = true;
    state.selected.clear();
    state.error = None;
    apply_vote_diff(app, channel_id, message_id, &old, &[]);
    if app.store.demo {
        if let Some(state) = app.store.poll_states.get_mut(&message_id) {
            state.submitting = false;
            state.previous_vote = None;
        }
        app.store.push_toast(
            aether_net::ToastKind::Info,
            "You have removed your vote",
        );
    } else {
        app.command(aether_net::Command::VotePoll {
            channel_id,
            message_id,
            answer_ids: Vec::new(),
        });
    }
}

pub fn on_vote_result(
    app: &mut AetherApp,
    channel_id: u64,
    message_id: u64,
    result: Result<(), String>,
) {
    let previous = app
        .store
        .poll_states
        .get(&message_id)
        .and_then(|s| s.previous_vote.clone());
    match result {
        Ok(()) => {
            if let Some(state) = app.store.poll_states.get_mut(&message_id) {
                state.submitting = false;
                state.previous_vote = None;
                state.selected.clear();
                state.editing = false;
                state.show_results = false;
                state.error = None;
            }
            // Keep the local optimistic reaction state authoritative until the
            // gateway echoes arrive; clear stale vote selections for answers
            // that are no longer ours.
            if let Some(m) = store_message(app, channel_id, message_id) {
                if let Some(poll) = m.poll.as_ref() {
                    let current = voted_answer_ids(&m, poll);
                    let _ = current;
                }
            }
        }
        Err(e) => {
            if let Some(m) = store_message(app, channel_id, message_id) {
                if let Some(poll) = m.poll.as_ref() {
                    let current = voted_answer_ids(&m, poll);
                    let prev = previous.unwrap_or_default();
                    apply_vote_diff(app, channel_id, message_id, &current, &prev);
                }
            }
            if let Some(state) = app.store.poll_states.get_mut(&message_id) {
                state.submitting = false;
                state.previous_vote = None;
                state.error = Some(e.clone());
            }
            app.store
                .push_toast(aether_net::ToastKind::Error, format!("Poll vote failed: {e}"));
        }
    }
}

// ── "Create a Poll" modal ───────────────────────────────────────────────────

#[derive(Clone)]
pub struct PollDraftRow {
    pub text: String,
    pub emoji: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct PollComposer {
    pub channel_id: u64,
    pub question: String,
    pub answers: Vec<PollDraftRow>,
    pub allow_multiselect: bool,
    pub duration: u32,
    pub submitting: bool,
    pub error: Option<String>,
    pub question_error: Option<String>,
    pub dirty: bool,
    pub confirm_close: bool,
    pub duration_open: bool,
    pub emoji_picker: Option<usize>,
    pub emoji_anchor: Pos2,
    pub emoji_tab: usize,
    pub emoji_query: String,
}

impl PollComposer {
    pub fn new(channel_id: u64) -> Self {
        Self {
            channel_id,
            question: String::new(),
            answers: vec![
                PollDraftRow {
                    text: String::new(),
                    emoji: None,
                    error: None,
                },
                PollDraftRow {
                    text: String::new(),
                    emoji: None,
                    error: None,
                },
            ],
            allow_multiselect: false,
            duration: 24,
            submitting: false,
            error: None,
            question_error: None,
            dirty: false,
            confirm_close: false,
            duration_open: false,
            emoji_picker: None,
            emoji_anchor: Pos2::ZERO,
            emoji_tab: 0,
            emoji_query: String::new(),
        }
    }

    pub fn validate(&mut self) -> bool {
        self.question_error = None;
        for a in &mut self.answers {
            a.error = None;
        }
        let mut ok = true;
        if self.question.trim().is_empty() {
            self.question_error =
                Some("Oops, you forgot something. Please add a question.".into());
            ok = false;
        }
        let filled = self.answers.iter().filter(|a| !a.text.trim().is_empty()).count();
        if filled == 0 {
            if let Some(first) = self.answers.first_mut() {
                first.error =
                    Some("Oops, you forgot something. Please add at least one answer.".into());
            }
            ok = false;
        }
        ok
    }

    pub fn draft_answers(&self) -> Vec<PollDraftAnswer> {
        self.answers
            .iter()
            .filter(|a| !a.text.trim().is_empty())
            .map(|a| PollDraftAnswer {
                text: a.text.trim().to_string(),
                emoji: a.emoji.clone(),
            })
            .collect()
    }
}

pub fn open_composer(app: &mut AetherApp, channel_id: u64) {
    app.store.popout = None;
    app.store.poll_composer = Some(PollComposer::new(channel_id));
}

pub fn submit_composer(app: &mut AetherApp, comp: &mut PollComposer) -> bool {
    if comp.submitting {
        return false;
    }
    comp.error = None;
    if !comp.validate() {
        return false;
    }
    let question = comp.question.trim().to_string();
    let answers = comp.draft_answers();
    if answers.is_empty() {
        return false;
    }
    if app.store.demo {
        let me = app.store.me.clone().unwrap_or_default();
        let now = Utc::now();
        let poll_answers: Vec<PollAnswer> = answers
            .iter()
            .enumerate()
            .map(|(i, a)| PollAnswer {
                answer_id: (i + 1) as u32,
                poll_media: PollMedia {
                    text: Some(a.text.clone()),
                    emoji: a.emoji.as_ref().map(|u| PollEmoji {
                        id: None,
                        name: Some(u.clone()),
                        animated: false,
                    }),
                    ..Default::default()
                },
            })
            .collect();
        let poll = Poll {
            question: PollMedia {
                text: Some(question),
                ..Default::default()
            },
            answers: poll_answers,
            expiry: Some(now + Duration::hours(comp.duration as i64)),
            allow_multiselect: comp.allow_multiselect,
            layout_type: Poll::LAYOUT_DEFAULT,
            results: None,
        };
        let msg = Message {
            id: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1),
            channel_id: comp.channel_id,
            author: me,
            content: String::new(),
            timestamp: now,
            poll: Some(poll),
            ..Default::default()
        };
        let mid = msg.id;
        let cid = comp.channel_id;
        app.store.messages.entry(cid).or_default().push(msg);
        app.store.set_last_message(cid, mid);
        app.store.poll_composer = None;
        app.store
            .push_toast(aether_net::ToastKind::Success, "Poll created!");
        return true;
    } else {
        comp.submitting = true;
        app.command(aether_net::Command::SendPoll {
            channel_id: comp.channel_id,
            question,
            answers,
            allow_multiselect: comp.allow_multiselect,
            duration: comp.duration,
        });
    }
    false
}

pub fn on_poll_send_result(app: &mut AetherApp, result: Result<(), String>) {
    match result {
        Ok(()) => {
            app.store.poll_composer = None;
        }
        Err(e) => {
            if let Some(comp) = app.store.poll_composer.as_mut() {
                comp.submitting = false;
                comp.error = Some(e);
            }
        }
    }
}

fn composer_card_height(comp: &PollComposer) -> f32 {
    let mut h = 24.0 + 28.0 + 12.0; // header + gap
    h += 18.0 + 6.0 + 48.0 + 18.0; // question label + field + counter
    if comp.question_error.is_some() {
        h += 18.0;
    }
    h += 16.0;
    h += 20.0; // Answers label
    for (i, row) in comp.answers.iter().enumerate() {
        if i > 0 {
            h += 8.0;
        }
        h += 44.0;
        if row.error.is_some() {
            h += 18.0;
        }
    }
    h += 8.0 + 32.0; // add answer button
    h += 16.0;
    h += 18.0 + 6.0 + 40.0; // duration label + select
    h += 24.0;
    h += 36.0; // footer
    h += 20.0;
    if comp.error.is_some() {
        h += 40.0;
    }
    h
}

pub fn show_composer(app: &mut AetherApp, ctx: &egui::Context) {
    let Some(mut comp) = app.store.poll_composer.take() else {
        return;
    };
    let screen = ctx.screen_rect();
    let w = 500.0_f32.min((screen.width() - 32.0).max(320.0));
    let h = composer_card_height(&comp);

    let mut close_requested = false;
    let mut submit_requested = false;
    let mut open_emoji: Option<(usize, Pos2)> = None;
    let mut duration_clicked = false;
    let mut emoji_remove: Option<usize> = None;

    egui::Area::new(Id::new("poll-composer-modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let shield = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, theme::rgba(0x000000, 150));

            let card = Rect::from_center_size(screen.center(), Vec2::new(w, h));
            let _card_hit = ui.interact(card, Id::new("poll-composer-card"), Sense::click());
            if shield.clicked() && !comp.submitting {
                close_requested = true;
            }
            // Shift the card up if the duration menu is open.
            let card = if comp.duration_open {
                card.translate(Vec2::new(0.0, -40.0))
            } else {
                card
            };

            theme::round_rect(ui.painter(), card, 8.0, theme::c(0x313338));
            let p = ui.painter().clone();
            let x = card.left() + 24.0;
            let inner_w = card.width() - 48.0;
            let mut y = card.top() + 24.0;

            p.text(
                Pos2::new(x, y + 12.0),
                Align2::LEFT_CENTER,
                "Create a Poll",
                FontId::proportional(20.0),
                POLL_TEXT(),
            );
            let close_rect = Rect::from_center_size(
                Pos2::new(card.right() - 26.0, y + 12.0),
                Vec2::splat(28.0),
            );
            let close_resp = ui
                .interact(close_rect, Id::new("poll-close"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if close_resp.hovered() {
                theme::round_rect(&p, close_rect, 4.0, theme::c(0x3a3c42));
            }
            draw(
                &p,
                Icon::Close,
                close_rect.shrink(6.0),
                POLL_MUTED(),
                1.8,
            );
            if close_resp.clicked() && !comp.submitting {
                close_requested = true;
            }
            y += 28.0 + 12.0;

            if let Some(err) = &comp.error {
                let err_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(inner_w, 32.0));
                theme::round_rect(&p, err_rect, 4.0, theme::rgba(0xf23f43, 48));
                theme::text_fit(
                    &p,
                    Pos2::new(err_rect.left() + 10.0, err_rect.center().y),
                    Align2::LEFT_CENTER,
                    err,
                    12.5,
                    theme::c(0xffb3b5),
                    err_rect.width() - 20.0,
                );
                y += 40.0;
            }

            // Question label + field + counter.
            p.text(
                Pos2::new(x, y + 8.0),
                Align2::LEFT_CENTER,
                "Question",
                FontId::proportional(12.0),
                POLL_MUTED(),
            );
            y += 18.0 + 6.0;
            let q_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(inner_w, 48.0));
            theme::round_rect(&p, q_rect, 4.0, POLL_INPUT_BG());
            if comp.question_error.is_some() {
                p.rect_stroke(
                    q_rect,
                    4.0,
                    Stroke::new(1.0_f32, theme::RED),
                    StrokeKind::Inside,
                );
            }
            let q_edit = q_rect.shrink2(Vec2::new(12.0, 8.0));
            let q_resp = ui.put(
                q_edit,
                egui::TextEdit::singleline(&mut comp.question)
                    .id(Id::new("poll-question-input"))
                    .hint_text(
                        egui::RichText::new("What question do you want to ask?")
                            .color(theme::TEXT_FAINT()),
                    )
                    .font(FontId::proportional(14.0))
                    .text_color(POLL_TEXT())
                    .frame(false)
                    .char_limit(300)
                    .interactive(!comp.submitting),
            );
            if q_resp.changed() {
                comp.dirty = true;
                comp.question_error = None;
            }
            p.text(
                Pos2::new(q_rect.right() - 8.0, q_rect.bottom() + 10.0),
                Align2::RIGHT_CENTER,
                format!("{}/300", comp.question.chars().count()),
                FontId::proportional(11.0),
                POLL_MUTED(),
            );
            y += 48.0 + 18.0;
            if let Some(err) = &comp.question_error {
                p.text(
                    Pos2::new(x, y + 6.0),
                    Align2::LEFT_CENTER,
                    err,
                    FontId::proportional(12.0),
                    theme::RED,
                );
                y += 18.0;
            }
            y += 16.0;

            // Answers group.
            p.text(
                Pos2::new(x, y + 6.0),
                Align2::LEFT_CENTER,
                "Answers",
                FontId::proportional(12.0),
                POLL_MUTED(),
            );
            y += 20.0;
            let mut remove_answer: Option<usize> = None;
            for i in 0..comp.answers.len() {
                if i > 0 {
                    y += 8.0;
                }
                let row_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(inner_w, 44.0));
                theme::round_rect(&p, row_rect, 4.0, POLL_INPUT_BG());
                if comp.answers[i].error.is_some() {
                    p.rect_stroke(
                        row_rect,
                        4.0,
                        Stroke::new(1.0_f32, theme::RED),
                        StrokeKind::Inside,
                    );
                }
                // Leading emoji / media picker button.
                let emoji_btn = Rect::from_center_size(
                    Pos2::new(row_rect.left() + 22.0, row_rect.center().y),
                    Vec2::splat(28.0),
                );
                let eresp = ui
                    .interact(
                        emoji_btn,
                        Id::new("poll-answer-emoji").with(i),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if eresp.hovered() {
                    theme::round_rect(&p, emoji_btn, 4.0, theme::c(0x35373c));
                }
                if let Some(unicode) = comp.answers[i].emoji.clone() {
                    if let Some(tex) = unicode_emoji_texture(&mut app.textures, &unicode) {
                        p.image(
                            tex,
                            Rect::from_center_size(emoji_btn.center(), Vec2::splat(20.0)),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        p.text(
                            emoji_btn.center(),
                            Align2::CENTER_CENTER,
                            &unicode,
                            FontId::proportional(18.0),
                            POLL_TEXT(),
                        );
                    }
                    // Small x popup target via hover: right-click clears emoji.
                    if eresp.secondary_clicked() {
                        emoji_remove = Some(i);
                    }
                } else {
                    draw(
                        &p,
                        Icon::Emoji,
                        emoji_btn.shrink(6.0),
                        if eresp.hovered() {
                            POLL_TEXT()
                        } else {
                            POLL_MUTED()
                        },
                        1.6,
                    );
                }
                if eresp.clicked() {
                    open_emoji = Some((i, emoji_btn.left_bottom() + Vec2::new(0.0, 2.0)));
                }

                let text_left = row_rect.left() + 42.0;
                let trash_w = if comp.answers.len() > 1 { 34.0 } else { 0.0 };
                let edit_rect = Rect::from_min_max(
                    Pos2::new(text_left, row_rect.top() + 2.0),
                    Pos2::new(row_rect.right() - 6.0 - trash_w, row_rect.bottom() - 2.0),
                );
                let tresp = ui.put(
                    edit_rect,
                    egui::TextEdit::singleline(&mut comp.answers[i].text)
                        .id(Id::new("poll-answer-input").with(i))
                        .hint_text(egui::RichText::new("Type your answer").color(theme::TEXT_FAINT()))
                        .font(FontId::proportional(14.0))
                        .text_color(POLL_TEXT())
                        .frame(false)
                        .char_limit(55)
                        .margin(Vec2::new(0.0, 10.0))
                        .interactive(!comp.submitting),
                );
                if tresp.changed() {
                    comp.dirty = true;
                    comp.answers[i].error = None;
                }
                if comp.answers.len() > 1 {
                    let trash = Rect::from_center_size(
                        Pos2::new(row_rect.right() - 22.0, row_rect.center().y),
                        Vec2::splat(26.0),
                    );
                    let tr = ui
                        .interact(
                            trash,
                            Id::new("poll-answer-remove").with(i),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if tr.hovered() {
                        theme::round_rect(&p, trash, 4.0, theme::c(0x3a3c42));
                    }
                    draw(
                        &p,
                        Icon::Trash,
                        trash.shrink(5.0),
                        if tr.hovered() { POLL_TEXT() } else { POLL_MUTED() },
                        1.6,
                    );
                    if tr.clicked() {
                        remove_answer = Some(i);
                    }
                }
                y += 44.0;
                if let Some(err) = &comp.answers[i].error {
                    p.text(
                        Pos2::new(row_rect.left() + 4.0, y + 8.0),
                        Align2::LEFT_CENTER,
                        err,
                        FontId::proportional(12.0),
                        theme::RED,
                    );
                    y += 18.0;
                }
            }
            if let Some(idx) = remove_answer {
                if comp.answers.len() > 1 {
                    comp.answers.remove(idx);
                    comp.dirty = true;
                    if comp.emoji_picker == Some(idx) {
                        comp.emoji_picker = None;
                    } else if let Some(sel) = comp.emoji_picker {
                        if sel > idx {
                            comp.emoji_picker = Some(sel - 1);
                        }
                    }
                }
            }
            y += 8.0;
            if comp.answers.len() < 10 {
                let add_rect = Rect::from_min_size(
                    Pos2::new(x, y),
                    Vec2::new(
                        (theme::measure(&p, "Add another answer", FontId::proportional(14.0)).x
                            + 62.0)
                            .max(180.0),
                        32.0,
                    ),
                );
                let ar = ui
                    .interact(add_rect, Id::new("poll-add-answer"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let bg = if ar.hovered() {
                    theme::c(0x5d6069)
                } else {
                    theme::c(0x4e5058)
                };
                theme::round_rect(&p, add_rect, 4.0, bg);
                draw(
                    &p,
                    Icon::Plus,
                    Rect::from_center_size(
                        Pos2::new(add_rect.left() + 20.0, add_rect.center().y),
                        Vec2::splat(14.0),
                    ),
                    Color32::WHITE,
                    1.8,
                );
                p.text(
                    Pos2::new(add_rect.left() + 34.0, add_rect.center().y),
                    Align2::LEFT_CENTER,
                    "Add another answer",
                    FontId::proportional(14.0),
                    Color32::WHITE,
                );
                if ar.clicked() {
                    comp.answers.push(PollDraftRow {
                        text: String::new(),
                        emoji: None,
                        error: None,
                    });
                    comp.dirty = true;
                }
            }
            y += 32.0 + 16.0;

            // Duration select.
            p.text(
                Pos2::new(x, y + 8.0),
                Align2::LEFT_CENTER,
                "Duration",
                FontId::proportional(12.0),
                POLL_MUTED(),
            );
            y += 18.0 + 6.0;
            let dur_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(inner_w, 40.0));
            theme::round_rect(&p, dur_rect, 4.0, POLL_INPUT_BG());
            let dur_resp = ui
                .interact(dur_rect, Id::new("poll-duration"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if dur_resp.hovered() {
                p.rect_stroke(
                    dur_rect,
                    4.0,
                    Stroke::new(1.0_f32, theme::rgba(0xffffff, 40)),
                    StrokeKind::Inside,
                );
            }
            let dur_label = DURATIONS
                .iter()
                .find(|(v, _)| *v == comp.duration)
                .map(|(_, l)| *l)
                .unwrap_or("24 hours");
            p.text(
                Pos2::new(dur_rect.left() + 12.0, dur_rect.center().y),
                Align2::LEFT_CENTER,
                dur_label,
                FontId::proportional(14.0),
                POLL_TEXT(),
            );
            draw(
                &p,
                if comp.duration_open {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                },
                Rect::from_center_size(
                    Pos2::new(dur_rect.right() - 18.0, dur_rect.center().y),
                    Vec2::splat(14.0),
                ),
                POLL_MUTED(),
                1.8,
            );
            if dur_resp.clicked() && !comp.submitting {
                comp.duration_open = !comp.duration_open;
                duration_clicked = true;
            }
            y += 40.0 + 24.0;

            // Footer: checkbox left, Post right.
            let footer_y = y;
            let cy = footer_y + 18.0;
            let cb = Rect::from_center_size(Pos2::new(x + 10.0, cy), Vec2::splat(20.0));
            let cbr = ui
                .interact(cb, Id::new("poll-multi-checkbox"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if comp.allow_multiselect {
                theme::round_rect(&p, cb, 4.0, theme::BLURPLE);
                let c = cb.center();
                p.line_segment(
                    [Pos2::new(c.x - 4.5, c.y), Pos2::new(c.x - 1.0, c.y + 3.5)],
                    Stroke::new(2.0_f32, Color32::WHITE),
                );
                p.line_segment(
                    [
                        Pos2::new(c.x - 1.0, c.y + 3.5),
                        Pos2::new(c.x + 5.0, c.y - 3.5),
                    ],
                    Stroke::new(2.0_f32, Color32::WHITE),
                );
            } else {
                p.rect_stroke(
                    cb,
                    4.0,
                    Stroke::new(2.0_f32, if cbr.hovered() { POLL_TEXT() } else { theme::c(0xb5bac1) }),
                    StrokeKind::Inside,
                );
            }
            p.text(
                Pos2::new(cb.right() + 10.0, cy),
                Align2::LEFT_CENTER,
                "Allow Multiple Answers",
                FontId::proportional(14.0),
                POLL_TEXT(),
            );
            if cbr.clicked() && !comp.submitting {
                comp.allow_multiselect = !comp.allow_multiselect;
            }

            let post_w = 78.0;
            let post = Rect::from_min_size(
                Pos2::new(card.right() - 24.0 - post_w, footer_y),
                Vec2::new(post_w, 36.0),
            );
            let pr = ui
                .interact(post, Id::new("poll-post"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let bg = if comp.submitting {
                theme::c(0x4752c4)
            } else if pr.hovered() {
                theme::BLURPLE_HOVER
            } else {
                theme::BLURPLE
            };
            theme::round_rect(&p, post, 4.0, bg);
            p.text(
                post.center(),
                Align2::CENTER_CENTER,
                if comp.submitting { "Posting" } else { "Post" },
                FontId::proportional(14.0),
                Color32::WHITE,
            );
            if pr.clicked() && !comp.submitting {
                submit_requested = true;
            }
        });

    // Duration dropdown popup (Order::Tooltip so it sits above the card).
    if comp.duration_open {
        let screen_rect = ctx.screen_rect();
        let card_center = screen_rect.center();
        let card_top = card_center.y - h / 2.0 - 40.0;
        // Recompute trigger position from layout (same formulas as above).
        let mut y = card_top + 24.0 + 28.0 + 12.0;
        if comp.error.is_some() {
            y += 40.0;
        }
        y += 18.0 + 6.0 + 48.0 + 18.0;
        if comp.question_error.is_some() {
            y += 18.0;
        }
        y += 16.0 + 20.0;
        for (i, row) in comp.answers.iter().enumerate() {
            if i > 0 {
                y += 8.0;
            }
            y += 44.0;
            if row.error.is_some() {
                y += 18.0;
            }
        }
        y += 8.0 + 32.0 + 16.0 + 18.0 + 6.0;
        let left = card_center.x - w / 2.0 + 24.0;
        let menu_w = w - 48.0;
        let menu_pos = Pos2::new(left, y + 40.0 + 2.0);
        let menu_h = DURATIONS.len() as f32 * 32.0 + 12.0;
        let mut picked: Option<u32> = None;
        let mut close_dur = false;
        egui::Area::new(Id::new("poll-duration-menu"))
            .order(egui::Order::Tooltip)
            .fixed_pos(menu_pos)
            .show(ctx, |ui| {
                let panel =
                    Rect::from_min_size(menu_pos, Vec2::new(menu_w, menu_h));
                // Dim click-away shield.
                let full = ui.ctx().screen_rect();
                let shield = ui.interact(
                    full,
                    Id::new("poll-duration-shield"),
                    Sense::click(),
                );
                if shield.clicked() {
                    close_dur = true;
                }
                let _hit = ui.interact(
                    panel,
                    Id::new("poll-duration-panel"),
                    Sense::click(),
                );
                theme::round_rect(ui.painter(), panel, 8.0, theme::c(0x2b2d31));
                ui.painter().rect_stroke(
                    panel,
                    8.0,
                    Stroke::new(1.0_f32, theme::c(0x1e1f22)),
                    StrokeKind::Inside,
                );
                for (i, (val, label)) in DURATIONS.iter().enumerate() {
                    let row = Rect::from_min_size(
                        Pos2::new(panel.left() + 6.0, panel.top() + 6.0 + i as f32 * 32.0),
                        Vec2::new(menu_w - 12.0, 30.0),
                    );
                    let rr = ui
                        .interact(
                            row,
                            Id::new("poll-duration-option").with(i),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if rr.hovered() {
                        theme::round_rect(ui.painter(), row, 4.0, theme::c(0x404249));
                    }
                    ui.painter().text(
                        Pos2::new(row.left() + 10.0, row.center().y),
                        Align2::LEFT_CENTER,
                        *label,
                        FontId::proportional(14.0),
                        POLL_TEXT(),
                    );
                    if comp.duration == *val {
                        ui.painter().circle_filled(
                            Pos2::new(row.right() - 12.0, row.center().y),
                            4.0,
                            theme::BLURPLE,
                        );
                    }
                    if rr.clicked() {
                        picked = Some(*val);
                    }
                }
            });
        if let Some(v) = picked {
            comp.duration = v;
            comp.duration_open = false;
        } else if close_dur && !duration_clicked {
            comp.duration_open = false;
        }
        if comp.duration_open {
            // Clicking the trigger itself closes the menu handled above via
            // duration_clicked; keep the frame responsive.
            ctx.request_repaint();
        }
    }

    // Emoji picker popup for an answer row.
    if let Some(idx) = comp.emoji_picker {
        if idx < comp.answers.len() {
            let anchor = comp.emoji_anchor;
            let mut pick: Option<String> = None;
            let mut close_picker = false;
            let panel_w = 320.0;
            let panel_h = 286.0;
            let panel_pos = Pos2::new(
                anchor
                    .x
                    .min(ctx.screen_rect().right() - panel_w - 8.0)
                    .max(8.0),
                (anchor.y)
                    .min(ctx.screen_rect().bottom() - panel_h - 8.0)
                    .max(8.0),
            );
            egui::Area::new(Id::new("poll-answer-emoji-picker"))
                .order(egui::Order::Tooltip)
                .fixed_pos(panel_pos)
                .show(ctx, |ui| {
                    let panel = Rect::from_min_size(panel_pos, Vec2::new(panel_w, panel_h));
                    if ui
                        .interact(
                            ctx.screen_rect(),
                            Id::new("poll-emoji-shield"),
                            Sense::click(),
                        )
                        .clicked()
                    {
                        close_picker = true;
                    }
                    let _ = ui.interact(panel, Id::new("poll-emoji-panel"), Sense::click());
                    theme::round_rect(ui.painter(), panel, 8.0, theme::c(0x2b2d31));
                    ui.painter().rect_stroke(
                        panel,
                        8.0,
                        Stroke::new(1.0_f32, theme::c(0x1e1f22)),
                        StrokeKind::Inside,
                    );
                    let search = Rect::from_min_size(
                        Pos2::new(panel.left() + 10.0, panel.top() + 10.0),
                        Vec2::new(panel_w - 20.0, 32.0),
                    );
                    theme::round_rect(ui.painter(), search, 4.0, POLL_INPUT_BG());
                    ui.put(
                        search.shrink2(Vec2::new(10.0, 4.0)),
                        egui::TextEdit::singleline(&mut comp.emoji_query)
                            .id(Id::new("poll-emoji-search"))
                            .hint_text(
                                egui::RichText::new("Search emoji").color(theme::TEXT_FAINT()),
                            )
                            .font(FontId::proportional(13.0))
                            .text_color(POLL_TEXT())
                            .frame(false),
                    );
                    let cats = crate::assets::emoji_categories();
                    let mut entries: Vec<&crate::assets::EmojiEntry> = Vec::new();
                    if !comp.emoji_query.trim().is_empty() {
                        entries = crate::assets::search_emojis(&comp.emoji_query, 64);
                    } else if !cats.is_empty() {
                        if comp.emoji_tab >= cats.len() {
                            comp.emoji_tab = 0;
                        }
                        // Category tabs using the same official icons as the
                        // composer emoji picker.
                        let tab_w = (panel_w - 20.0) / cats.len() as f32;
                        for (i, cat) in cats.iter().enumerate() {
                            let tab = Rect::from_min_size(
                                Pos2::new(panel.left() + 10.0 + i as f32 * tab_w, panel.top() + 48.0),
                                Vec2::new(tab_w, 26.0),
                            );
                            let tr = ui
                                .interact(
                                    tab,
                                    Id::new("poll-emoji-tab").with(i),
                                    Sense::click(),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            let active = i == comp.emoji_tab;
                            if active || tr.hovered() {
                                theme::round_rect(
                                    ui.painter(),
                                    tab.shrink2(Vec2::new(2.0, 2.0)),
                                    4.0,
                                    theme::c(if active { 0x404249 } else { 0x35373c }),
                                );
                            }
                            let icon_name = match cat.id.as_str() {
                                "people" => "reaction",
                                "nature" => "nature",
                                "food" => "food",
                                "activity" => "game_controller",
                                "travel" => "bicycle",
                                "objects" => "object",
                                "symbols" => "heart",
                                "flags" => "flag",
                                _ => "reaction",
                            };
                            crate::official_icons::draw_named(
                                ui.painter(),
                                icon_name,
                                Rect::from_center_size(tab.center(), Vec2::splat(16.0)),
                                if active { POLL_TEXT() } else { theme::c(0x9b9fa8) },
                            );
                            if tr.clicked() {
                                comp.emoji_tab = i;
                            }
                        }
                        entries = cats[comp.emoji_tab].emojis.iter().take(48).collect();
                    }
                    let grid_top = panel.top() + 82.0;
                    let cell = 32.0;
                    let cols = 8usize;
                    for (i, e) in entries.iter().take(48).enumerate() {
                        let col = i % cols;
                        let row = i / cols;
                        let cell_rect = Rect::from_min_size(
                            Pos2::new(
                                panel.left() + 12.0 + col as f32 * cell,
                                grid_top + row as f32 * cell,
                            ),
                            Vec2::splat(cell - 2.0),
                        );
                        let cr = ui
                            .interact(
                                cell_rect,
                                Id::new("poll-emoji-cell").with(i),
                                Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if cr.hovered() {
                            theme::round_rect(ui.painter(), cell_rect, 4.0, theme::c(0x404249));
                        }
                        let url = crate::assets::emoji_url(&e.file);
                        app.textures.request(&url);
                        if let Some(tex) = app.textures.get(&url) {
                            ui.painter().image(
                                tex.id(),
                                cell_rect.shrink(4.0),
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().text(
                                cell_rect.center(),
                                Align2::CENTER_CENTER,
                                &e.unicode,
                                FontId::proportional(18.0),
                                POLL_TEXT(),
                            );
                        }
                        if cr.clicked() {
                            pick = Some(e.unicode.clone());
                        }
                    }
                });
            if let Some(unicode) = pick {
                comp.answers[idx].emoji = Some(unicode);
                comp.emoji_picker = None;
                comp.dirty = true;
            } else if close_picker {
                comp.emoji_picker = None;
            }
        } else {
            comp.emoji_picker = None;
        }
    }

    if let Some((idx, pos)) = open_emoji {
        comp.emoji_picker = if comp.emoji_picker == Some(idx) {
            None
        } else {
            Some(idx)
        };
        comp.emoji_anchor = pos;
        comp.emoji_query.clear();
    }
    if let Some(idx) = emoji_remove {
        if idx < comp.answers.len() {
            comp.answers[idx].emoji = None;
            comp.dirty = true;
        }
    }

    // Keyboard: Esc closes (with confirm if dirty), Ctrl/Cmd+Enter posts.
    let (esc, ctrl_enter) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            i.modifiers.command && i.key_pressed(egui::Key::Enter),
        )
    });
    if esc && !comp.submitting {
        if comp.emoji_picker.is_some() {
            comp.emoji_picker = None;
        } else if comp.duration_open {
            comp.duration_open = false;
        } else {
            close_requested = true;
        }
    }
    if ctrl_enter && !comp.submitting {
        submit_requested = true;
    }

    if submit_requested {
        if submit_composer(app, &mut comp) {
            return;
        }
    }

    if close_requested {
        let has_draft = !comp.question.trim().is_empty()
            || comp.answers.iter().any(|a| !a.text.trim().is_empty() || a.emoji.is_some());
        if has_draft && !comp.confirm_close {
            comp.confirm_close = true;
        } else {
            // Confirmed or nothing to lose.
            comp.confirm_close = false;
            app.store.poll_composer = None;
            return;
        }
    }

    if comp.confirm_close {
        // Small confirm dialog over the composer.
        let mut keep_editing = false;
        let mut exit = false;
        egui::Area::new(Id::new("poll-confirm-close"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                ui.allocate_rect(screen, Sense::hover());
                ui.painter()
                    .rect_filled(screen, 0.0, theme::rgba(0x000000, 120));
                let cw = 360.0;
                let ch = 170.0;
                let card = Rect::from_center_size(screen.center(), Vec2::new(cw, ch));
                let _ = ui.interact(card, Id::new("poll-confirm-card"), Sense::click());
                theme::round_rect(ui.painter(), card, 8.0, theme::c(0x313338));
                ui.painter().text(
                    Pos2::new(card.left() + 24.0, card.top() + 28.0),
                    Align2::LEFT_CENTER,
                    "Are you sure?",
                    FontId::proportional(20.0),
                    POLL_TEXT(),
                );
                ui.painter().text(
                    Pos2::new(card.left() + 24.0, card.top() + 66.0),
                    Align2::LEFT_TOP,
                    "Are you sure you want to exit? Any changes made will be lost if you exit now.",
                    FontId::proportional(14.0),
                    POLL_MUTED(),
                );
                let exit_btn = Rect::from_min_size(
                    Pos2::new(card.right() - 24.0 - 104.0, card.bottom() - 24.0 - 36.0),
                    Vec2::new(104.0, 36.0),
                );
                if theme::button(
                    ui,
                    exit_btn,
                    "Exit",
                    theme::c(0xda3e44),
                    Color32::WHITE,
                    4.0,
                    14.0,
                ) {
                    exit = true;
                }
                let back_btn = Rect::from_min_size(
                    Pos2::new(exit_btn.left() - 12.0 - 132.0, exit_btn.top()),
                    Vec2::new(132.0, 36.0),
                );
                if theme::button(
                    ui,
                    back_btn,
                    "Back to editing",
                    theme::c(0x4e5058),
                    Color32::WHITE,
                    4.0,
                    14.0,
                ) {
                    keep_editing = true;
                }
            });
        if exit {
            app.store.poll_composer = None;
            return;
        }
        if keep_editing {
            comp.confirm_close = false;
        }
    }

    app.store.poll_composer = Some(comp);
}


#[cfg(test)]
mod tests {
    use super::*;
    use aether_models::PollResults;

    #[test]
    fn composer_validation_and_draft_answers_match_official_rules() {
        let mut comp = PollComposer::new(123);
        assert_eq!(comp.answers.len(), 2);
        assert_eq!(comp.duration, 24);
        assert!(comp.answers.iter().all(|a| a.error.is_none() && a.text.is_empty()));
        // Empty form: both question and first answer get field errors.
        assert!(!comp.validate());
        assert!(comp
            .question_error
            .as_deref()
            .is_some_and(|e| e.contains("add a question")));
        assert!(comp.answers[0]
            .error
            .as_deref()
            .is_some_and(|e| e.contains("add at least one answer")));
        // One filled answer is enough; empty extra rows are ignored but the
        // emoji picked for an answer is kept.
        comp.question = "  Next feature?  ".into();
        comp.answers[0].text = "  Polls  ".into();
        comp.answers[0].emoji = Some("📊".into());
        assert!(comp.validate());
        let drafts = comp.draft_answers();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].text, "Polls");
        assert_eq!(drafts[0].emoji.as_deref(), Some("📊"));
        // A question with no filled answers still fails.
        comp.answers[0].text.clear();
        assert!(!comp.validate());
    }

    #[test]
    fn poll_answer_stats_fall_back_to_results_and_vote_ids() {
        let poll = Poll {
            question: PollMedia {
                text: Some("Q".into()),
                ..Default::default()
            },
            answers: vec![
                PollAnswer {
                    answer_id: 1,
                    poll_media: PollMedia {
                        text: Some("A".into()),
                        ..Default::default()
                    },
                },
                PollAnswer {
                    answer_id: 2,
                    poll_media: PollMedia {
                        text: Some("B".into()),
                        ..Default::default()
                    },
                },
            ],
            results: Some(PollResults {
                is_finalized: true,
                answer_counts: vec![
                    aether_models::PollAnswerCount {
                        id: 1,
                        count: 4,
                        me_voted: true,
                    },
                    aether_models::PollAnswerCount {
                        id: 2,
                        count: 1,
                        me_voted: false,
                    },
                ],
            }),
            ..Default::default()
        };
        let m = Message::default();
        let s1 = answer_stats(&m, &poll, 1);
        assert_eq!(s1.votes, 4);
        assert!(s1.did_vote);
        let s2 = answer_stats(&m, &poll, 2);
        assert_eq!(s2.votes, 1);
        assert!(!s2.did_vote);
        assert_eq!(voted_answer_ids(&m, &poll), vec![1]);
    }

    #[test]
    fn poll_vote_reactions_are_filtered_from_normal_reaction_pills() {
        let poll = Poll {
            question: PollMedia {
                text: Some("Q".into()),
                ..Default::default()
            },
            answers: vec![PollAnswer {
                answer_id: 1,
                poll_media: PollMedia {
                    text: Some("A".into()),
                    ..Default::default()
                },
            }],
            ..Default::default()
        };
        let mut m = Message {
            poll: Some(poll),
            ..Default::default()
        };
        let answer_vote = ReactionEmoji {
            id: Some(1),
            name: Some(String::new()),
            animated: false,
        };
        let unicode = ReactionEmoji {
            id: None,
            name: Some("🔥".into()),
            animated: false,
        };
        let custom = ReactionEmoji {
            id: Some(1_234_567_890_123_456_789),
            name: Some("party".into()),
            animated: false,
        };
        assert!(is_poll_vote_reaction(&m, &answer_vote));
        assert!(!is_poll_vote_reaction(&m, &unicode));
        assert!(!is_poll_vote_reaction(&m, &custom));
        m.poll = None;
        assert!(!is_poll_vote_reaction(&m, &answer_vote));
    }

    #[test]
    fn expiry_labels_match_official_formatter() {
        let now = Utc::now();
        assert_eq!(expiry_label(Some(now - Duration::minutes(1)), now), None);
        assert_eq!(
            expiry_label(Some(now + Duration::minutes(45)), now).as_deref(),
            Some("45m left")
        );
        assert_eq!(
            expiry_label(Some(now + Duration::hours(5)), now).as_deref(),
            Some("5h left")
        );
        assert_eq!(
            expiry_label(Some(now + Duration::hours(54)), now).as_deref(),
            Some("2d left")
        );
    }
}
