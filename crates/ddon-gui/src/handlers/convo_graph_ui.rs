//! Egui 2D pan/zoom node-graph canvas and side detail inspector for `rAIFSM` (`.fsm`),
//! `rScenario` (`.sce`), and `rPawnQuestTalk` (`.pqt`) files.

use super::convo_graph::{
    ConvoGraphState, GraphModel, GraphViewport, NODE_HEIGHT, NODE_WIDTH, rect_edge_point,
};
use crate::content::Selected;
use crate::pick::{self, Choices};
use crate::state::State;
use crate::ux::{ErrorBanner, Severity};
use ddon_export::convo_graph::{DialogueNode, DialogueNodeKind, StateNode, StateNodeKind};
use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, ScrollArea, Sense, Stroke, TextEdit, Ui,
    Vec2, WidgetInfo,
};
use std::collections::{BTreeMap, BTreeSet};

/// Renders the `rAIFSM` / `rScenario` / `rPawnQuestTalk` viewer in `Pane::Inspector`.
pub fn tab(state: &mut State, graph: &mut ConvoGraphState, ui: &mut Ui) {
    let Some(selected) = state.selected.clone() else {
        ui.label("No record selected");
        return;
    };
    let layout = state.client_build().layout();
    graph.ensure(&selected, state.records.as_ref(), &state.tree, layout);

    let model = match &graph.parsed {
        None => return drop(ui.spinner()),
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Graph refused: {why}"));
            return;
        }
        Some(Ok(model)) => model.clone(),
    };

    draw_header(state, graph, &selected, &model, ui);
    draw_toolbar(graph, ui);
    ui.separator();

    let avail = ui.available_size();
    let detail_w = (avail.x * 0.34).clamp(240.0, 360.0);

    egui::Panel::right("convo_graph_detail")
        .resizable(false)
        .default_size(detail_w)
        .min_size(220.0)
        .max_size(380.0)
        .show(ui, |ui| {
            draw_side_inspector(graph, &model, ui);
        });
    let canvas_size = Vec2::new(
        ui.available_width().max(160.0),
        ui.available_height().max(220.0),
    );
    draw_canvas(graph, &model, canvas_size, ui);
}

fn draw_header(
    state: &State,
    graph: &mut ConvoGraphState,
    selected: &Selected,
    model: &GraphModel,
    ui: &mut Ui,
) {
    let mut picked_gmd: Option<Option<usize>> = None;
    ui.horizontal_wrapped(|ui| {
        let heading = match model {
            GraphModel::Fsm(fsm) => {
                if fsm.owner.is_empty() {
                    format!("rAIFSM: {}", selected.entry.name())
                } else {
                    format!("rAIFSM ({}): {}", fsm.owner, selected.entry.name())
                }
            }
            GraphModel::Dialogue(dlg) => {
                format!(
                    "{}: {} ({})",
                    selected.entry.class,
                    dlg.title,
                    selected.entry.name()
                )
            }
        };
        ui.strong(heading);
        ui.separator();
        ui.label(format!("{} nodes", model.node_count()));
        ui.separator();
        ui.label(format!("{} edges", model.edge_count()));
        if matches!(model, GraphModel::Dialogue(_)) {
            ui.separator();
            let mut labels = vec!["None (fallback [msg #N])".to_owned()];
            labels.extend(graph.gmd_candidates.iter().map(|c| c.label.clone()));
            let choices = Choices::new(labels);
            let current = graph
                .active_gmd
                .and_then(|i| graph.gmd_candidates.get(i))
                .map_or("None (fallback [msg #N])", |c| c.label.as_str());
            if let Some(at) = pick::combo(ui, "Messages (.gmd)", current, &choices) {
                picked_gmd = Some(at.checked_sub(1));
            }
            ui.weak(&graph.gmd_status);
        }
    });
    if let Some(next_gmd) = picked_gmd {
        let layout = state.client_build().layout();
        graph.select_gmd(
            next_gmd,
            selected,
            state.records.as_ref(),
            &state.tree,
            layout,
        );
    }
}

fn draw_toolbar(graph: &mut ConvoGraphState, ui: &mut Ui) {
    let matches = graph.matching_nodes();
    let has_search = !graph.search.trim().is_empty();
    ui.horizontal_wrapped(|ui| {
        ui.label("Find node");
        let resp = ui
            .add(TextEdit::singleline(&mut graph.search).desired_width(170.0))
            .accessible_name("Search nodes");
        if resp.changed() {
            graph.search_cursor = 0;
            if let Some(&first) = graph.matching_nodes().first() {
                graph.focus_node(first);
            }
        }
        if !graph.search.is_empty() && ui.small_button("Clear").clicked() {
            graph.search.clear();
            graph.search_cursor = 0;
        }
        if has_search {
            ui.label(format!("{} matches", matches.len()));
            if !matches.is_empty() {
                if ui.small_button("Prev Match").clicked() {
                    graph.focus_prev_match();
                }
                if ui.small_button("Next Match").clicked() {
                    graph.focus_next_match();
                }
            }
        }
        ui.separator();
        if ui
            .add_enabled(
                graph.selected_node.is_some(),
                egui::Button::new("Center Selected"),
            )
            .clicked()
            && let Some(idx) = graph.selected_node
        {
            graph.focus_node(idx);
        }
        if ui.button("Fit").clicked() {
            graph.viewport.fitted = false;
        }
        if ui.button("1:1").clicked() {
            graph.viewport.reset_one_to_one();
        }
        if ui.small_button("-").on_hover_text("Zoom out").clicked() {
            graph.viewport.zoom_by(0.8);
        }
        if ui.small_button("+").on_hover_text("Zoom in").clicked() {
            graph.viewport.zoom_by(1.25);
        }
        ui.label(format!("{:.0}%", graph.viewport.zoom * 100.0));
    });
}

fn draw_canvas(graph: &mut ConvoGraphState, model: &GraphModel, size: Vec2, ui: &mut Ui) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Node Graph Canvas"));

    if !graph.viewport.fitted && rect.width() > 16.0 && rect.height() > 16.0 {
        graph
            .viewport
            .fit_nodes(&model.positions(), [rect.width(), rect.height()]);
    }
    if response.dragged() {
        let delta = response.drag_delta();
        graph.viewport.pan_by_screen([delta.x, delta.y]);
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > f32::EPSILON {
            let factor = (scroll / 200.0).exp();
            let offset = ui
                .input(|i| i.pointer.hover_pos())
                .map_or([0.0, 0.0], |pos| {
                    [pos.x - rect.center().x, pos.y - rect.center().y]
                });
            graph.viewport.zoom_at(factor, offset);
        }
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_gray(20));
    paint_grid(&painter, rect, &graph.viewport);

    let matching: BTreeSet<usize> = graph.matching_nodes().into_iter().collect();
    let search_active = !graph.search.trim().is_empty();
    let node_rects = compute_node_rects(rect, &graph.viewport, model);

    paint_edges(&painter, rect, &graph.viewport, model, graph.selected_node);
    for (idx, node_rect) in node_rects.iter().enumerate() {
        if !rect.intersects(*node_rect) {
            continue;
        }
        let is_selected = graph.selected_node == Some(idx);
        let is_match = matching.contains(&idx);
        let dimmed = search_active && !is_match && !is_selected;
        paint_node(
            &painter,
            *node_rect,
            model,
            idx,
            graph.viewport.zoom,
            is_selected,
            is_match,
            dimmed,
        );
    }

    if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let hit = node_rects.iter().rposition(|r| r.contains(pointer));
        graph.selected_node = hit;
    }
}

fn paint_grid(painter: &Painter, rect: Rect, vp: &GraphViewport) {
    let step_world = 140.0;
    let step_px = step_world * vp.zoom;
    if step_px < 16.0 {
        return;
    }
    let stroke = Stroke::new(1.0, Color32::from_gray(28));
    let top_left = screen_to_world(rect, vp, rect.min);
    let bottom_right = screen_to_world(rect, vp, rect.max);

    #[expect(
        clippy::cast_possible_truncation,
        reason = "grid line indices are small"
    )]
    let x0 = (top_left.x / step_world).floor() as i32;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "grid line indices are small"
    )]
    let x1 = (bottom_right.x / step_world).ceil() as i32;
    for gx in x0..=x1 {
        #[expect(clippy::cast_precision_loss, reason = "small grid index fits in f32")]
        let sx = world_to_screen(rect, vp, Pos2::new((gx as f32) * step_world, 0.0)).x;
        painter.line_segment(
            [Pos2::new(sx, rect.top()), Pos2::new(sx, rect.bottom())],
            stroke,
        );
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "grid line indices are small"
    )]
    let y0 = (top_left.y / step_world).floor() as i32;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "grid line indices are small"
    )]
    let y1 = (bottom_right.y / step_world).ceil() as i32;
    for gy in y0..=y1 {
        #[expect(clippy::cast_precision_loss, reason = "small grid index fits in f32")]
        let sy = world_to_screen(rect, vp, Pos2::new(0.0, (gy as f32) * step_world)).y;
        painter.line_segment(
            [Pos2::new(rect.left(), sy), Pos2::new(rect.right(), sy)],
            stroke,
        );
    }
}

fn compute_node_rects(rect: Rect, vp: &GraphViewport, model: &GraphModel) -> Vec<Rect> {
    let half = Vec2::new(NODE_WIDTH, NODE_HEIGHT) * (0.5 * vp.zoom);
    (0..model.node_count())
        .filter_map(|idx| model.node_pos(idx))
        .map(|(x, y)| {
            let center = world_to_screen(rect, vp, Pos2::new(x, y));
            Rect::from_center_size(center, half * 2.0)
        })
        .collect()
}

struct DrawEdge<'a> {
    from_id: u32,
    to_id: u32,
    label: &'a str,
    is_subcluster: bool,
}

fn paint_edges(
    painter: &Painter,
    rect: Rect,
    vp: &GraphViewport,
    model: &GraphModel,
    selected_node: Option<usize>,
) {
    let mut pos_by_id = BTreeMap::new();
    for idx in 0..model.node_count() {
        if let (Some(id), Some(pos)) = (model.node_id(idx), model.node_pos(idx)) {
            pos_by_id.insert(id, pos);
        }
    }
    let selected_id = selected_node.and_then(|idx| model.node_id(idx));
    let edges: Vec<DrawEdge<'_>> = match model {
        GraphModel::Fsm(fsm) => fsm
            .edges
            .iter()
            .map(|e| DrawEdge {
                from_id: e.from,
                to_id: e.to,
                label: e.condition.as_str(),
                is_subcluster: e.is_subcluster_link,
            })
            .collect(),
        GraphModel::Dialogue(dlg) => dlg
            .edges
            .iter()
            .map(|e| DrawEdge {
                from_id: e.from,
                to_id: e.to,
                label: e.label.as_str(),
                is_subcluster: false,
            })
            .collect(),
    };

    let pair_set: BTreeSet<(u32, u32)> = edges.iter().map(|e| (e.from_id, e.to_id)).collect();
    for edge in &edges {
        let Some(&from_w) = pos_by_id.get(&edge.from_id) else {
            continue;
        };
        let Some(&to_w) = pos_by_id.get(&edge.to_id) else {
            continue;
        };
        let touched = selected_id.is_some_and(|sel| sel == edge.from_id || sel == edge.to_id);
        let bidirectional =
            edge.from_id != edge.to_id && pair_set.contains(&(edge.to_id, edge.from_id));
        paint_single_edge(
            painter,
            rect,
            vp,
            edge,
            from_w,
            to_w,
            touched,
            bidirectional,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "edge drawing needs viewport, endpoints, and highlight flags"
)]
fn paint_single_edge(
    painter: &Painter,
    rect: Rect,
    vp: &GraphViewport,
    edge: &DrawEdge<'_>,
    from_w: (f32, f32),
    to_w: (f32, f32),
    touched: bool,
    bidirectional: bool,
) {
    let color = if touched {
        Color32::from_rgb(255, 205, 95)
    } else if edge.is_subcluster {
        Color32::from_rgb(225, 155, 75)
    } else {
        Color32::from_gray(135)
    };
    let stroke = Stroke::new(if touched { 2.2 } else { 1.4 }, color);

    if edge.from_id == edge.to_id {
        let c = world_to_screen(rect, vp, Pos2::new(from_w.0, from_w.1));
        let r = 18.0 * vp.zoom;
        let loop_center = Pos2::new(c.x + NODE_WIDTH * 0.5 * vp.zoom, c.y);
        painter.circle_stroke(loop_center, r, stroke);
        return;
    }

    let half = [NODE_WIDTH * 0.5, NODE_HEIGHT * 0.5];
    let p0_w = rect_edge_point([from_w.0, from_w.1], half, [to_w.0, to_w.1]);
    let p1_w = rect_edge_point([to_w.0, to_w.1], half, [from_w.0, from_w.1]);
    let mut p0 = world_to_screen(rect, vp, Pos2::new(p0_w[0], p0_w[1]));
    let mut p1 = world_to_screen(rect, vp, Pos2::new(p1_w[0], p1_w[1]));

    let dir = (p1 - p0).normalized();
    if bidirectional {
        let perp = Vec2::new(-dir.y, dir.x) * (6.0 * vp.zoom);
        p0 += perp;
        p1 += perp;
    }
    painter.line_segment([p0, p1], stroke);
    paint_arrowhead(painter, p1, dir, color, (8.0 * vp.zoom).clamp(5.0, 12.0));

    if !edge.label.is_empty() && (vp.zoom >= 0.45 || touched) {
        let mid = Pos2::new(f32::midpoint(p0.x, p1.x), f32::midpoint(p0.y, p1.y));
        let label = truncate_text(edge.label, 22);
        let font = FontId::proportional((10.5 * vp.zoom).clamp(8.5, 13.0));
        let galley = painter.layout_no_wrap(label, font, Color32::from_gray(235));
        let pill = Rect::from_center_size(mid, galley.size() + Vec2::new(8.0, 4.0));
        painter.rect_filled(pill, 3.0, Color32::from_rgba_unmultiplied(18, 20, 26, 215));
        painter.galley(pill.min + Vec2::new(4.0, 2.0), galley, Color32::WHITE);
    }
}

fn paint_arrowhead(painter: &Painter, tip: Pos2, dir: Vec2, color: Color32, size: f32) {
    let perp = Vec2::new(-dir.y, dir.x);
    let left = tip - dir * size + perp * (size * 0.55);
    let right = tip - dir * size - perp * (size * 0.55);
    painter.add(egui::Shape::convex_polygon(
        vec![tip, left, right],
        color,
        Stroke::NONE,
    ));
}

#[expect(
    clippy::too_many_arguments,
    reason = "node card rendering uses layout rect, model index, zoom, and selection state"
)]
fn paint_node(
    painter: &Painter,
    node_rect: Rect,
    model: &GraphModel,
    idx: usize,
    zoom: f32,
    is_selected: bool,
    is_match: bool,
    dimmed: bool,
) {
    let (accent, title, subtitle) = node_card_info(model, idx);
    let alpha = if dimmed { 110 } else { 255 };
    let fill = Color32::from_rgba_unmultiplied(32, 36, 46, alpha);
    let border = if is_selected {
        Stroke::new(2.5, Color32::from_rgb(255, 215, 90))
    } else if is_match {
        Stroke::new(2.2, Color32::from_rgb(95, 225, 255))
    } else {
        Stroke::new(1.2, accent.gamma_multiply(if dimmed { 0.45 } else { 0.85 }))
    };
    painter.rect(node_rect, 6.0, fill, border, egui::StrokeKind::Middle);

    let header_h = (20.0 * zoom).clamp(12.0, 26.0);
    let header_rect = Rect::from_min_max(
        node_rect.min,
        Pos2::new(
            node_rect.max.x,
            (node_rect.min.y + header_h).min(node_rect.max.y),
        ),
    );
    painter.rect_filled(
        header_rect,
        4.0,
        accent.gamma_multiply(if dimmed { 0.25 } else { 0.45 }),
    );

    if zoom >= 0.35 {
        let title_font = FontId::proportional((12.0 * zoom).clamp(9.0, 15.0));
        let title_text = truncate_text(&title, 22);
        painter.text(
            Pos2::new(node_rect.left() + 6.0 * zoom, header_rect.center().y),
            Align2::LEFT_CENTER,
            title_text,
            title_font,
            Color32::from_rgba_unmultiplied(245, 245, 250, alpha),
        );

        let body_font = FontId::proportional((10.5 * zoom).clamp(8.5, 13.0));
        let body_text = truncate_text(&subtitle, 28);
        painter.text(
            Pos2::new(
                node_rect.left() + 6.0 * zoom,
                f32::midpoint(header_rect.bottom(), node_rect.bottom()),
            ),
            Align2::LEFT_CENTER,
            body_text,
            body_font,
            Color32::from_rgba_unmultiplied(205, 212, 225, alpha),
        );
    }
}

fn node_card_info(model: &GraphModel, idx: usize) -> (Color32, String, String) {
    match model {
        GraphModel::Fsm(fsm) => {
            let Some(node) = fsm.nodes.get(idx) else {
                return (Color32::GRAY, String::new(), String::new());
            };
            let accent = fsm_kind_color(node.kind);
            let sub = node
                .actions
                .first()
                .cloned()
                .or_else(|| node.cluster.clone())
                .unwrap_or_else(|| node.category.clone());
            (accent, node.name.clone(), sub)
        }
        GraphModel::Dialogue(dlg) => {
            let Some(node) = dlg.nodes.get(idx) else {
                return (Color32::GRAY, String::new(), String::new());
            };
            let accent = dialogue_kind_color(node.kind);
            let title = match &node.speaker {
                Some(spk) if !spk.is_empty() => format!("{}: {}", spk, node.name),
                _ => node.name.clone(),
            };
            (accent, title, node.summary.clone())
        }
    }
}

fn draw_side_inspector(graph: &mut ConvoGraphState, model: &GraphModel, ui: &mut Ui) {
    ScrollArea::vertical()
        .id_salt("convo_graph_side_inspector")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(idx) = graph.selected_node {
                draw_selected_node_detail(graph, model, idx, ui);
                ui.separator();
            } else {
                ui.strong("Node Details");
                ui.weak("Click a node on the canvas or choose one below.");
                ui.separator();
            }
            draw_node_directory(graph, model, ui);
        });
}

fn draw_selected_node_detail(
    graph: &mut ConvoGraphState,
    model: &GraphModel,
    idx: usize,
    ui: &mut Ui,
) {
    let mut jump_to_id: Option<u32> = None;
    let node_id = match model {
        GraphModel::Fsm(fsm) => {
            let Some(node) = fsm.nodes.get(idx) else {
                return;
            };
            draw_fsm_node_metadata(node, ui);
            node.id
        }
        GraphModel::Dialogue(dlg) => {
            let Some(node) = dlg.nodes.get(idx) else {
                return;
            };
            draw_dialogue_node_metadata(node, ui);
            node.id
        }
    };

    let outgoing = graph.outgoing_edges(node_id);
    ui.strong(format!("Outgoing Transitions ({})", outgoing.len()));
    for (target_id, target_name, label, extra) in &outgoing {
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(format!("-> {target_name} (#{target_id})"))
                .clicked()
            {
                jump_to_id = Some(*target_id);
            }
            if extra.is_empty() {
                ui.weak(label);
            } else {
                ui.weak(format!("{label} ({extra})"));
            }
        });
    }

    let incoming = graph.incoming_edges(node_id);
    if !incoming.is_empty() {
        ui.strong(format!("Incoming Transitions ({})", incoming.len()));
        for (source_id, source_name, label, extra) in &incoming {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button(format!("<- {source_name} (#{source_id})"))
                    .clicked()
                {
                    jump_to_id = Some(*source_id);
                }
                if extra.is_empty() {
                    ui.weak(label);
                } else {
                    ui.weak(format!("{label} ({extra})"));
                }
            });
        }
    }

    if let Some(target) = jump_to_id {
        graph.select_node_by_id(target);
    }
}

fn draw_fsm_node_metadata(node: &StateNode, ui: &mut Ui) {
    ui.strong(format!("State: {}", node.name));
    ui.monospace(format!(
        "id={}  xfs_obj={}  kind={}",
        node.id,
        node.object_id,
        node.kind.as_str()
    ));
    ui.label(format!("Category: {}", node.category));
    if let Some(cluster) = &node.cluster {
        ui.label(format!("Cluster: {cluster}"));
    }
    ui.weak(format!(
        "Layer {}  pos=({:.1}, {:.1})",
        node.layer, node.x, node.y
    ));
    ui.strong(format!("Actions ({})", node.actions.len()));
    if node.actions.is_empty() {
        ui.weak("No actions");
    } else {
        for action in &node.actions {
            ui.monospace(format!("• {action}"));
        }
    }
}

fn draw_dialogue_node_metadata(node: &DialogueNode, ui: &mut Ui) {
    ui.strong(format!("Node: {}", node.name));
    ui.monospace(format!("id={}  kind={:?}", node.id, node.kind));
    if let Some(speaker) = &node.speaker {
        ui.label(format!("Speaker: {speaker}"));
    }
    if let Some(task_type) = &node.task_type {
        ui.label(format!("Task Type: {task_type}"));
    }
    if let Some(cond) = &node.condition {
        ui.label(format!("Condition: {cond}"));
    }
    if let Some(msg_id) = node.message_id {
        ui.label(format!("Message ID: #{msg_id}"));
    }
    ui.weak(format!(
        "Layer {}  pos=({:.1}, {:.1})",
        node.layer, node.x, node.y
    ));
    ui.strong("Dialogue Text");
    egui::Frame::group(ui.style()).show(ui, |ui| {
        if let Some(resolved) = &node.text {
            ui.label(resolved);
        } else {
            ui.weak(&node.summary);
        }
    });
}

fn draw_node_directory(graph: &mut ConvoGraphState, model: &GraphModel, ui: &mut Ui) {
    let query = graph.search.trim();
    let indices: Vec<usize> = (0..model.node_count())
        .filter(|&idx| query.is_empty() || model.node_matches(idx, query))
        .collect();
    ui.strong(format!("Nodes ({})", indices.len()));
    let mut focus = None;
    for idx in indices {
        let name = model.node_name(idx).unwrap_or("Node");
        let id = model.node_id(idx).unwrap_or(0);
        let is_sel = graph.selected_node == Some(idx);
        if ui
            .selectable_label(is_sel, format!("#{id} {name}"))
            .clicked()
        {
            focus = Some(idx);
        }
    }
    if let Some(idx) = focus {
        graph.focus_node(idx);
    }
}

fn world_to_screen(rect: Rect, vp: &GraphViewport, world: Pos2) -> Pos2 {
    rect.center() + Vec2::new(world.x - vp.center[0], world.y - vp.center[1]) * vp.zoom
}

fn screen_to_world(rect: Rect, vp: &GraphViewport, screen: Pos2) -> Pos2 {
    let offset = (screen - rect.center()) / vp.zoom;
    Pos2::new(vp.center[0] + offset.x, vp.center[1] + offset.y)
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}

const fn fsm_kind_color(kind: StateNodeKind) -> Color32 {
    match kind {
        StateNodeKind::Entry => Color32::from_rgb(70, 200, 120),
        StateNodeKind::State => Color32::from_rgb(95, 160, 235),
        StateNodeKind::SubCluster => Color32::from_rgb(240, 175, 65),
        StateNodeKind::Terminal => Color32::from_rgb(230, 100, 100),
    }
}

const fn dialogue_kind_color(kind: DialogueNodeKind) -> Color32 {
    match kind {
        DialogueNodeKind::Root => Color32::from_rgb(70, 200, 120),
        DialogueNodeKind::Task => Color32::from_rgb(100, 165, 235),
        DialogueNodeKind::Dialogue => Color32::from_rgb(80, 205, 210),
        DialogueNodeKind::Choice => Color32::from_rgb(245, 195, 70),
        DialogueNodeKind::Branch => Color32::from_rgb(235, 145, 70),
        DialogueNodeKind::Condition => Color32::from_rgb(185, 120, 235),
        DialogueNodeKind::Terminal => Color32::from_rgb(230, 100, 100),
    }
}
