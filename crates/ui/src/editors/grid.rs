//! The grid the editor groups are laid out in. Follows VS Code 1.150.0's
//! `src/vs/base/browser/ui/grid/gridview.ts`, `grid.ts` and the sizing of
//! `src/vs/base/browser/ui/splitview/splitview.ts`, as `editorPart.ts` uses them
//! (MIT, Copyright (c) Microsoft Corporation).
//!
//! The grid is a tree. Its leaves are groups; each branch lays its children out left to right or
//! top to bottom, the other way from its parent. Each child has a size along its branch, in
//! pixels; a branch keeps the share each child had, and sizes them by it when the area resizes.
//! Groups are at least `editor.ts`'s `DEFAULT_EDITOR_MIN_DIMENSIONS`. Sizes, the sashes between
//! siblings, a group's neighbours, maximizing and what is kept between runs work as in VS Code,
//! rounding included.
//!
//! Not ported: snapping views away at a sash, the Alt key while dragging, layout priorities and
//! maximum sizes (groups have none), views that keep their size, linking the sashes of a 2x2
//! grid into one, and boundary sashes. A sash drag here is one step from the current sizes:
//! VS Code measures a drag from where it started, which a caller gets by cloning the grid at the
//! start and dragging the clone by the whole distance each time. `state::SerializedNode` has no
//! `visible` or `maximized`, so a maximized grid is kept as it is without the maximizing.
//!
//! Tests ported from `src/vs/base/test/browser/ui/grid/grid.test.ts`: 'empty', 'two views
//! vertically', 'two views horizontally', 'simple layout', 'another simple layout with automatic
//! size distribution', '... with split size distribution', '3/2 layout with split', 'sizing
//! should be correct after branch demotion #50564' and '#50675', the five 'getNeighborViews ...',
//! 'hiding splitviews and restoring sizes', 'changing orientation restores maximized visibility
//! before replacing nodes', 'hasMaximizedView', 'Changes to the grid unmaximize the view' and
//! '... sizing unmaximize the view' (without hiding single views), 'serialize empty', 'serialize
//! simple layout', 'deserialize empty', 'deserialize simple layout', '... with scaling',
//! 'deserialize 4 view layout (ben issue #2)', '... 2 view layout (ben issue #3)', 'deserialize
//! simple view layout #50609'; from `gridview.test.ts`: 'flipping orientation should preserve
//! absolute offsets' (offsets from the grid's corner). Not ported: 'getRelativeLocation' and the
//! other `gridview.test.ts` tests, which test locations this API does not show; the tests of
//! hidden views ('branch demotion preserves hidden child visibility', 'maximization preserves
//! hidden view/branch visibility', 'Distribute sibling sizes when revealing a view', 'serialize
//! should store visibility ...'), as groups are only hidden by maximizing; `resizeView`, views
//! with maximum sizes, and the grid descriptors of `createSerializedGrid`, `sanitizeGridNodeDescriptor`
//! and `from`, which the editor area does not use.

use std::collections::HashSet;

pub use settings::SplitSizing;
use state::{GroupState, Orientation, SerializedGrid, SerializedNode};

/// An editor group's id.
pub type GroupId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    fn opposite(self) -> Self {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }

    /// The way a branch lays out the siblings this way of each other.
    pub fn orientation(self) -> Orientation {
        match self {
            Direction::Up | Direction::Down => Orientation::Vertical,
            Direction::Left | Direction::Right => Orientation::Horizontal,
        }
    }

    /// Right and down come after.
    fn is_after(self) -> bool {
        matches!(self, Direction::Right | Direction::Down)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A sash between two siblings: which branch (path of child indexes from the root) and after which
/// child.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SashId {
    pub branch: Vec<usize>,
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sash {
    pub id: SashId,
    /// true: a vertical line between groups side by side
    pub vertical: bool,
    /// The line itself, 0 thick, along the boundary.
    pub rect: Rect,
}

/// How a child added to a branch takes its size (splitview.ts `Sizing`). `Split` and `Auto` name
/// the sibling to take it from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sizing {
    Size(f32),
    Distribute,
    Split(usize),
    Auto(usize),
    /// Hidden, with the size it has when shown.
    Invisible(f32),
}

/// What the branches need to know of the grid as they size their children.
#[derive(Debug, Clone, Copy)]
struct Ctx {
    min_width: f32,
    min_height: f32,
    /// False until the first `layout`: before it, branches do not lay out their children
    /// (gridview.ts `LayoutController`).
    layout_enabled: bool,
}

#[derive(Debug, Clone)]
enum Node {
    Leaf(GroupId),
    Branch(Branch),
}

impl Node {
    /// The least this node can be along `axis` (`Horizontal`: its width).
    fn minimum(&self, axis: Orientation, ctx: Ctx) -> f32 {
        match self {
            Node::Leaf(_) => match axis {
                Orientation::Horizontal => ctx.min_width,
                Orientation::Vertical => ctx.min_height,
            },
            Node::Branch(branch) => {
                let visible = branch
                    .items
                    .iter()
                    .filter(|item| item.visible())
                    .map(|item| item.node.minimum(axis, ctx));
                if branch.orientation == axis {
                    visible.sum()
                } else {
                    visible.fold(0.0, f32::max)
                }
            }
        }
    }
}

/// A child of a branch (splitview.ts `ViewItem`).
#[derive(Debug, Clone)]
struct Item {
    node: Node,
    /// Along the branch; 0 while hidden.
    size: f32,
    /// While hidden, the size to show it at again.
    cached_visible_size: Option<f32>,
}

impl Item {
    fn visible(&self) -> bool {
        self.cached_visible_size.is_none()
    }

    /// What gridview.ts reads as a child node's `size`: a group's size along the branch, a
    /// branch's own length (which is across this branch).
    fn node_size(&self) -> f32 {
        match &self.node {
            Node::Leaf(_) => self.size,
            Node::Branch(branch) => branch.size,
        }
    }
}

/// A row or column of nodes: gridview.ts `BranchNode` with its `SplitView`.
#[derive(Debug, Clone)]
struct Branch {
    orientation: Orientation,
    items: Vec<Item>,
    /// The length the children share.
    size: f32,
    /// The size across, which each child has.
    orthogonal_size: f32,
    /// The sum of the children's sizes at the last layout.
    content_size: f32,
    /// Each visible child's share of `content_size`, kept after each change but not by a resize.
    proportions: Option<Vec<Option<f32>>>,
}

impl Branch {
    fn new(orientation: Orientation, size: f32, orthogonal_size: f32) -> Self {
        Branch {
            orientation,
            items: Vec::new(),
            size,
            orthogonal_size,
            content_size: 0.0,
            proportions: None,
        }
    }

    fn min(&self, index: usize, ctx: Ctx) -> f32 {
        let item = &self.items[index];
        if item.visible() {
            item.node.minimum(self.orientation, ctx)
        } else {
            0.0
        }
    }

    fn max(&self, index: usize) -> f32 {
        if self.items[index].visible() {
            f32::INFINITY
        } else {
            0.0
        }
    }

    fn sizes(&self) -> Vec<f32> {
        self.items.iter().map(|item| item.size).collect()
    }

    /// splitview.ts `layout`.
    fn layout(&mut self, size: f32, orthogonal_size: f32, ctx: Ctx) {
        let previous = self.size.max(self.content_size);
        self.size = size;
        self.orthogonal_size = orthogonal_size;
        match self.proportions.clone() {
            None => {
                if let Some(last) = self.items.len().checked_sub(1) {
                    let delta = size - previous;
                    self.resize(
                        last,
                        delta,
                        None,
                        &[],
                        &[],
                        f32::NEG_INFINITY,
                        f32::INFINITY,
                        ctx,
                    );
                }
            }
            Some(proportions) => {
                let mut total = 0.0;
                let mut size = size;
                for index in 0..self.items.len() {
                    match proportions.get(index).copied().flatten() {
                        Some(proportion) => total += proportion,
                        None => {
                            // A child that keeps its size still keeps within its bounds.
                            let kept = clamp(
                                self.items[index].size,
                                self.min(index, ctx),
                                self.max(index),
                            );
                            self.items[index].size = kept;
                            size -= kept;
                        }
                    }
                }
                for index in 0..self.items.len() {
                    if let Some(proportion) = proportions.get(index).copied().flatten()
                        && total > 0.0
                    {
                        let share = round(proportion * size / total);
                        self.items[index].size =
                            clamp(share, self.min(index, ctx), self.max(index));
                    }
                }
            }
        }
        self.distribute_empty_space(None, ctx);
        self.layout_views(ctx);
    }

    /// splitview.ts `layoutViews`: the branches among the children lay out theirs.
    fn layout_views(&mut self, ctx: Ctx) {
        self.content_size = self.items.iter().map(|item| item.size).sum();
        if !ctx.layout_enabled {
            return;
        }
        let across = self.orthogonal_size;
        for item in &mut self.items {
            if let Node::Branch(branch) = &mut item.node {
                branch.layout(across, item.size, ctx);
            }
        }
    }

    fn save_proportions(&mut self) {
        if self.content_size > 0.0 {
            let content = self.content_size;
            self.proportions = Some(
                self.items
                    .iter()
                    .map(|item| item.visible().then_some(item.size / content))
                    .collect(),
            );
        }
    }

    /// splitview.ts `relayout`: the children fill the length again.
    fn relayout(&mut self, low: &[usize], high: &[usize], ctx: Ctx) {
        let content: f32 = self.items.iter().map(|item| item.size).sum();
        if let Some(last) = self.items.len().checked_sub(1) {
            let delta = self.size - content;
            self.resize(
                last,
                delta,
                None,
                low,
                high,
                f32::NEG_INFINITY,
                f32::INFINITY,
                ctx,
            );
        }
        self.distribute_empty_space(None, ctx);
        self.layout_views(ctx);
        self.save_proportions();
    }

    /// splitview.ts `resize`: the children up to `index` grow by `delta` and those after it shrink
    /// by as much, the nearest first, each within its bounds. High priority children change
    /// first, low priority ones last. Returns the delta used.
    #[allow(clippy::too_many_arguments)]
    fn resize(
        &mut self,
        index: usize,
        delta: f32,
        sizes: Option<&[f32]>,
        low: &[usize],
        high: &[usize],
        overload_min_delta: f32,
        overload_max_delta: f32,
        ctx: Ctx,
    ) -> f32 {
        let count = self.items.len();
        if index >= count {
            return 0.0;
        }
        let sizes = sizes.map_or_else(|| self.sizes(), <[f32]>::to_vec);
        let mut up: Vec<usize> = (0..=index).rev().collect();
        let mut down: Vec<usize> = (index + 1..count).collect();
        for &i in high {
            push_to_start(&mut up, i);
            push_to_start(&mut down, i);
        }
        for &i in low {
            push_to_end(&mut up, i);
            push_to_end(&mut down, i);
        }
        let mins: Vec<f32> = (0..count).map(|i| self.min(i, ctx)).collect();
        let maxs: Vec<f32> = (0..count).map(|i| self.max(i)).collect();

        let min_delta_up: f32 = up.iter().map(|&i| mins[i] - sizes[i]).sum();
        let max_delta_up: f32 = up.iter().map(|&i| maxs[i] - sizes[i]).sum();
        let (max_delta_down, min_delta_down) = if down.is_empty() {
            (f32::INFINITY, f32::NEG_INFINITY)
        } else {
            (
                down.iter().map(|&i| sizes[i] - mins[i]).sum(),
                down.iter().map(|&i| sizes[i] - maxs[i]).sum(),
            )
        };
        let min_delta = min_delta_up.max(min_delta_down).max(overload_min_delta);
        let max_delta = max_delta_down.min(max_delta_up).min(overload_max_delta);
        let delta = clamp(delta, min_delta, max_delta);

        let mut delta_up = delta;
        for &i in &up {
            let size = clamp(sizes[i] + delta_up, mins[i], maxs[i]);
            delta_up -= size - sizes[i];
            self.items[i].size = size;
        }
        let mut delta_down = delta;
        for &i in &down {
            let size = clamp(sizes[i] - delta_down, mins[i], maxs[i]);
            delta_down += size - sizes[i];
            self.items[i].size = size;
        }
        delta
    }

    /// splitview.ts `distributeEmptySpace`: what is left over or missing goes to the last
    /// children first, `low` last.
    fn distribute_empty_space(&mut self, low: Option<usize>, ctx: Ctx) {
        let content: f32 = self.items.iter().map(|item| item.size).sum();
        let mut empty = self.size - content;
        let mut indexes: Vec<usize> = (0..self.items.len()).rev().collect();
        if let Some(low) = low {
            push_to_end(&mut indexes, low);
        }
        for index in indexes {
            if empty == 0.0 {
                break;
            }
            let old = self.items[index].size;
            let size = clamp(old + empty, self.min(index, ctx), self.max(index));
            empty -= size - old;
            self.items[index].size = size;
        }
    }

    /// splitview.ts `areViewsDistributed`: no two children differ by more than 2 pixels.
    fn are_views_distributed(&self) -> bool {
        let sizes = self.sizes();
        let min = sizes.iter().copied().fold(f32::INFINITY, f32::min);
        let max = sizes.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        sizes.is_empty() || max - min <= 2.0
    }

    /// splitview.ts `addView`.
    fn add_view(&mut self, node: Node, sizing: Sizing, index: usize, ctx: Ctx) {
        let index = index.min(self.items.len());
        let sizing = match sizing {
            Sizing::Auto(_) if self.are_views_distributed() => Sizing::Distribute,
            Sizing::Auto(reference) => Sizing::Split(reference),
            sizing => sizing,
        };
        let (size, cached_visible_size) = match sizing {
            Sizing::Size(size) => (size, None),
            Sizing::Split(reference) => (
                self.items.get(reference).map_or(0.0, |item| item.size) / 2.0,
                None,
            ),
            Sizing::Invisible(cached) => (0.0, Some(cached)),
            Sizing::Distribute | Sizing::Auto(_) => (node.minimum(self.orientation, ctx), None),
        };
        self.items.insert(
            index,
            Item {
                node,
                size,
                cached_visible_size,
            },
        );
        // As VS Code, the sibling split keeps its index from before the insertion.
        let high: Vec<usize> = match sizing {
            Sizing::Split(reference) => vec![reference],
            _ => Vec::new(),
        };
        self.relayout(&[index], &high, ctx);
        if sizing == Sizing::Distribute {
            self.distribute_view_sizes(ctx);
        }
    }

    /// splitview.ts `removeView`: with `Split`, the sibling named gets the space; with
    /// `Distribute`, all share it; otherwise the last children take it.
    fn remove_view(&mut self, index: usize, sizing: Option<Sizing>, ctx: Ctx) -> Item {
        let sizing = match sizing {
            Some(Sizing::Auto(_)) if self.are_views_distributed() => Some(Sizing::Distribute),
            Some(Sizing::Auto(reference)) => Some(Sizing::Split(reference)),
            sizing => sizing,
        };
        let reference = match sizing {
            Some(Sizing::Split(reference))
                if reference != index && reference < self.items.len() =>
            {
                Some(if reference > index {
                    reference - 1
                } else {
                    reference
                })
            }
            _ => None,
        };
        let removed = self.items.remove(index);
        if let Some(reference) = reference {
            self.items[reference].size += removed.size;
        }
        self.relayout(&[], &[], ctx);
        if sizing == Some(Sizing::Distribute) {
            self.distribute_view_sizes(ctx);
        }
        removed
    }

    /// splitview.ts `moveView`.
    fn move_view(&mut self, from: usize, to: usize, ctx: Ctx) {
        let item = &self.items[from];
        let sizing = item
            .cached_visible_size
            .map_or(Sizing::Size(item.size), Sizing::Invisible);
        let removed = self.remove_view(from, None, ctx);
        self.add_view(removed.node, sizing, to, ctx);
    }

    /// splitview.ts `distributeViewSizes`: the children that can change size share the length
    /// evenly, rounded down, the last taking what is left.
    fn distribute_view_sizes(&mut self, ctx: Ctx) {
        let flexible: Vec<usize> = (0..self.items.len())
            .filter(|&i| self.max(i) - self.min(i, ctx) > 0.0)
            .collect();
        if !flexible.is_empty() {
            let total: f32 = flexible.iter().map(|&i| self.items[i].size).sum();
            let size = (total / flexible.len() as f32).floor();
            for &i in &flexible {
                self.items[i].size = clamp(size, self.min(i, ctx), self.max(i));
            }
        }
        self.relayout(&[], &[], ctx);
    }

    /// gridview.ts `BranchNode.distributeViewSizes(true)`.
    fn distribute_recursively(&mut self, ctx: Ctx) {
        self.distribute_view_sizes(ctx);
        for item in &mut self.items {
            if let Node::Branch(branch) = &mut item.node {
                branch.distribute_recursively(ctx);
            }
        }
    }

    /// splitview.ts `resizeView`.
    fn resize_view(&mut self, index: usize, size: f32, ctx: Ctx) {
        if index >= self.items.len() {
            return;
        }
        let size = clamp(
            round(size),
            self.min(index, ctx),
            self.max(index).min(self.size),
        );
        self.items[index].size = size;
        self.relayout(&[index], &[], ctx);
    }

    /// splitview.ts `onViewChange`: a child's minimum changed; it keeps within it.
    fn on_view_change(&mut self, index: usize, ctx: Ctx) {
        if index >= self.items.len() {
            return;
        }
        let size = clamp(
            self.items[index].size,
            self.min(index, ctx),
            self.max(index),
        );
        self.items[index].size = size;
        self.relayout(&[index], &[], ctx);
    }

    /// splitview.ts `setViewVisible`.
    fn set_view_visible(&mut self, index: usize, visible: bool, ctx: Ctx) {
        let item = &mut self.items[index];
        if visible != item.visible() {
            if visible {
                let min = item.node.minimum(self.orientation, ctx);
                item.size = item.cached_visible_size.take().unwrap_or(0.0).max(min);
            } else {
                item.cached_visible_size = Some(item.size);
                item.size = 0.0;
            }
        }
        self.distribute_empty_space(Some(index), ctx);
        self.layout_views(ctx);
        self.save_proportions();
    }

    /// splitview.ts `isViewExpanded`: the others are at their minimum.
    fn is_view_expanded(&self, index: usize, ctx: Ctx) -> bool {
        (0..self.items.len()).all(|i| i == index || self.items[i].size <= self.min(i, ctx))
    }

    /// splitview.ts `updateSashEnablement`, without snapping: whether the sash after `index` can
    /// move at all.
    fn is_sash_enabled(&self, index: usize, ctx: Ctx) -> bool {
        let count = self.items.len();
        let collapses = |i: usize| self.items[i].size - self.min(i, ctx) > 0.0;
        let expands = |i: usize| self.max(i) - self.items[i].size > 0.0;
        let collapses_down = (0..=index).any(collapses);
        let expands_down = (0..=index).any(expands);
        let collapses_up = (index + 1..count).any(collapses);
        let expands_up = (index + 1..count).any(expands);
        let at_min = !(collapses_down && expands_up);
        let at_max = !(expands_down && collapses_up);
        !(at_min && at_max)
    }

    /// splitview.ts `onSashStart`, `onSashChange` and `onSashEnd` for one move, without Alt.
    fn drag_sash(&mut self, index: usize, delta: f32, ctx: Ctx) {
        let sizes = self.sizes();
        let min_delta: f32 = (0..=index).map(|i| self.min(i, ctx) - sizes[i]).sum();
        let max_delta: f32 = (index + 1..self.items.len())
            .map(|i| sizes[i] - self.min(i, ctx))
            .sum();
        self.resize(
            index,
            delta,
            Some(&sizes),
            &[],
            &[],
            min_delta,
            max_delta,
            ctx,
        );
        self.distribute_empty_space(None, ctx);
        self.layout_views(ctx);
        self.save_proportions();
    }

    /// The groups in it, left to right and top to bottom, with their bounds.
    fn collect_bounds(&self, rect: Rect, out: &mut Vec<(GroupId, Rect)>) {
        let mut offset = 0.0;
        for item in &self.items {
            let child = self.child_rect(rect, offset, item.size);
            offset += item.size;
            match &item.node {
                Node::Leaf(group) => out.push((*group, child)),
                Node::Branch(branch) => branch.collect_bounds(child, out),
            }
        }
    }

    fn child_rect(&self, rect: Rect, offset: f32, size: f32) -> Rect {
        match self.orientation {
            Orientation::Horizontal => Rect {
                x: rect.x + offset,
                width: size,
                ..rect
            },
            Orientation::Vertical => Rect {
                y: rect.y + offset,
                height: size,
                ..rect
            },
        }
    }

    fn collect_sashes(&self, rect: Rect, path: &mut Vec<usize>, ctx: Ctx, out: &mut Vec<Sash>) {
        let mut offset = 0.0;
        for index in 0..self.items.len().saturating_sub(1) {
            offset += self.items[index].size;
            if !self.is_sash_enabled(index, ctx) {
                continue;
            }
            let (vertical, rect) = match self.orientation {
                Orientation::Horizontal => (
                    true,
                    Rect {
                        x: rect.x + offset,
                        width: 0.0,
                        ..rect
                    },
                ),
                Orientation::Vertical => (
                    false,
                    Rect {
                        y: rect.y + offset,
                        height: 0.0,
                        ..rect
                    },
                ),
            };
            out.push(Sash {
                id: SashId {
                    branch: path.clone(),
                    index,
                },
                vertical,
                rect,
            });
        }
        let mut offset = 0.0;
        for (index, item) in self.items.iter().enumerate() {
            let child = self.child_rect(rect, offset, item.size);
            offset += item.size;
            if let Node::Branch(branch) = &item.node {
                path.push(index);
                branch.collect_sashes(child, path, ctx, out);
                path.pop();
            }
        }
    }

    fn collect_groups(&self, out: &mut Vec<GroupId>) {
        for item in &self.items {
            match &item.node {
                Node::Leaf(group) => out.push(*group),
                Node::Branch(branch) => branch.collect_groups(out),
            }
        }
    }

    /// The path to `group` below this branch.
    fn find(&self, group: GroupId, path: &mut Vec<usize>) -> bool {
        for (index, item) in self.items.iter().enumerate() {
            path.push(index);
            let found = match &item.node {
                Node::Leaf(leaf) => *leaf == group,
                Node::Branch(branch) => branch.find(group, path),
            };
            if found {
                return true;
            }
            path.pop();
        }
        false
    }

    /// The paths of the visible children, at any depth.
    fn collect_visible(&self, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        for (index, item) in self.items.iter().enumerate() {
            path.push(index);
            if item.visible() {
                out.push(path.clone());
            }
            if let Node::Branch(branch) = &item.node {
                branch.collect_visible(path, out);
            }
            path.pop();
        }
    }

    fn to_state(&self, group: &dyn Fn(GroupId) -> GroupState) -> Vec<SerializedNode> {
        self.items
            .iter()
            .map(|item| {
                // A hidden child is kept at the size it comes back at.
                let size = item.cached_visible_size.unwrap_or(item.size);
                match &item.node {
                    Node::Leaf(id) => SerializedNode::Leaf {
                        size,
                        group: group(*id),
                    },
                    Node::Branch(branch) => SerializedNode::Branch {
                        size,
                        children: branch.to_state(group),
                    },
                }
            })
            .collect()
    }

    /// gridview.ts `_deserializeNode` of a branch: its children at their kept sizes, their shares
    /// kept for the first layout. A group seen before and a branch without groups are left out.
    fn from_state(
        children: &[SerializedNode],
        orientation: Orientation,
        orthogonal_size: f32,
        seen: &mut HashSet<GroupId>,
    ) -> Self {
        let items: Vec<Item> = children
            .iter()
            .filter_map(|child| {
                let (node, size) = match child {
                    SerializedNode::Leaf { size, group } => (
                        seen.insert(group.id).then_some(Node::Leaf(group.id))?,
                        *size,
                    ),
                    SerializedNode::Branch { size, children } => {
                        let branch =
                            Branch::from_state(children, orientation.flip(), pixels(*size), seen);
                        (
                            (!branch.items.is_empty()).then_some(Node::Branch(branch))?,
                            *size,
                        )
                    }
                };
                Some(Item {
                    node,
                    size: pixels(size),
                    cached_visible_size: None,
                })
            })
            .collect();
        let mut branch = Branch::new(orientation, orthogonal_size, orthogonal_size);
        branch.content_size = items.iter().map(|item| item.size).sum();
        branch.items = items;
        branch.save_proportions();
        branch
    }
}

/// gridview.ts `flipNode`: the same tree with each branch turned the other way, the children's
/// sizes scaled to the new length.
fn flip(node: Branch, size: f32, orthogonal_size: f32) -> Branch {
    let mut result = Branch::new(node.orientation.flip(), size, orthogonal_size);
    let mut total = 0.0;
    for (index, item) in node.items.into_iter().enumerate().rev() {
        let child_size = match &item.node {
            Node::Branch(branch) => branch.orthogonal_size,
            Node::Leaf(_) => item.size,
        };
        let mut new_size = if node.size == 0.0 {
            0.0
        } else {
            round(size * child_size / node.size)
        };
        total += new_size;
        // The first child takes the rounding errors.
        if index == 0 {
            new_size += size - total;
        }
        let child = match item.node {
            Node::Branch(branch) => Node::Branch(flip(branch, orthogonal_size, new_size)),
            leaf => leaf,
        };
        result.items.insert(
            0,
            Item {
                node: child,
                size: new_size,
                cached_visible_size: None,
            },
        );
    }
    result
}

/// What maximizing hid, to show again.
#[derive(Debug, Clone)]
struct Maximized {
    group: GroupId,
    /// The paths of the children that were visible.
    visible: Vec<Vec<usize>>,
}

/// The editor groups' grid: gridview.ts `GridView` with grid.ts `Grid` and `SerializableGrid`.
#[derive(Debug, Clone)]
pub struct Grid {
    root: Branch,
    min_width: f32,
    min_height: f32,
    layout_enabled: bool,
    maximized: Option<Maximized>,
}

impl Grid {
    /// `DEFAULT_EDITOR_MIN_DIMENSIONS` (editor.ts).
    pub const MIN_WIDTH: f32 = 220.0;
    pub const MIN_HEIGHT: f32 = 70.0;

    /// One group, as the editor part starts: grid.ts `new Grid(view)`.
    pub fn new(first: GroupId) -> Self {
        Self::with_min_size(first, Self::MIN_WIDTH, Self::MIN_HEIGHT)
    }

    /// One group, groups being at least `min_width` by `min_height`.
    pub fn with_min_size(first: GroupId, min_width: f32, min_height: f32) -> Self {
        let mut grid = Grid {
            root: Branch::new(Orientation::Vertical, 0.0, 0.0),
            min_width,
            min_height,
            layout_enabled: false,
            maximized: None,
        };
        grid.add_child(&[], Node::Leaf(first), Sizing::Size(0.0), 0);
        grid
    }

    fn ctx(&self) -> Ctx {
        Ctx {
            min_width: self.min_width,
            min_height: self.min_height,
            layout_enabled: self.layout_enabled,
        }
    }

    /// Whether the root lays its children out left to right or top to bottom.
    pub fn orientation(&self) -> Orientation {
        self.root.orientation
    }

    /// Groups side by side: `hasMoreThanOneColumn` of `centerMainEditorLayout`, from
    /// `getLayout`.
    pub fn has_more_than_one_column(&self) -> bool {
        match self.root.orientation {
            Orientation::Horizontal => self.root.items.len() > 1,
            Orientation::Vertical => self.root.items.iter().any(|item| match &item.node {
                Node::Branch(branch) => branch.items.len() > 1,
                Node::Leaf(_) => false,
            }),
        }
    }

    /// The least width the groups can have.
    pub fn minimum_width(&self) -> f32 {
        Node::Branch(self.root.clone()).minimum(Orientation::Horizontal, self.ctx())
    }

    /// Turns every row into a column and back: `toggleEditorGroupLayout` (gridview.ts
    /// `set orientation`).
    pub fn set_orientation(&mut self, orientation: Orientation) {
        if self.root.orientation == orientation {
            return;
        }
        self.unmaximize();
        let (size, orthogonal_size) = (self.root.size, self.root.orthogonal_size);
        let root = std::mem::replace(&mut self.root, Branch::new(orientation, 0.0, 0.0));
        self.root = flip(root, orthogonal_size, size);
        let ctx = self.ctx();
        if ctx.layout_enabled {
            self.root.layout(orthogonal_size, size, ctx);
        }
    }

    /// The groups left to right and top to bottom (`GroupsOrder.GRID_APPEARANCE`).
    pub fn groups(&self) -> Vec<GroupId> {
        let mut groups = Vec::new();
        self.root.collect_groups(&mut groups);
        groups
    }

    pub fn count(&self) -> usize {
        self.groups().len()
    }

    pub fn contains(&self, group: GroupId) -> bool {
        self.location(group).is_some()
    }

    /// Lays the grid out at this size, each row and column keeping its children's shares.
    pub fn layout(&mut self, width: f32, height: f32) {
        self.layout_enabled = true;
        let (size, orthogonal_size) = match self.root.orientation {
            Orientation::Horizontal => (width, height),
            Orientation::Vertical => (height, width),
        };
        let ctx = self.ctx();
        self.root.layout(size, orthogonal_size, ctx);
    }

    /// Width and height.
    pub fn size(&self) -> (f32, f32) {
        match self.root.orientation {
            Orientation::Horizontal => (self.root.size, self.root.orthogonal_size),
            Orientation::Vertical => (self.root.orthogonal_size, self.root.size),
        }
    }

    fn rects(&self) -> Vec<(GroupId, Rect)> {
        let (width, height) = self.size();
        let mut rects = Vec::new();
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        self.root.collect_bounds(area, &mut rects);
        rects
    }

    /// Where the group is, relative to the grid's top left. A group hidden by maximizing has
    /// no width or height, or neither.
    pub fn bounds(&self, group: GroupId) -> Option<Rect> {
        self.rects()
            .into_iter()
            .find(|(id, _)| *id == group)
            .map(|(_, rect)| rect)
    }

    /// The sashes that can move, each row's and column's before those of the rows and columns in
    /// it.
    pub fn sashes(&self) -> Vec<Sash> {
        let (width, height) = self.size();
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        let mut sashes = Vec::new();
        self.root
            .collect_sashes(area, &mut Vec::new(), self.ctx(), &mut sashes);
        sashes
    }

    /// Moves the sash right or down by `delta` pixels: the groups before it grow, those after
    /// it shrink, the nearest first, none below its minimum, the total the same.
    pub fn drag_sash(&mut self, sash: &SashId, delta: f32) {
        let ctx = self.ctx();
        if let Some(branch) = self.branch_mut(&sash.branch)
            && sash.index + 1 < branch.items.len()
        {
            branch.drag_sash(sash.index, delta, ctx);
        }
    }

    /// Adds `new` beside `reference`, sized by `workbench.editor.splitSizing`: grid.ts `addView`
    /// as `editorPart.addGroup` calls it. Does nothing if `new` is there already or `reference`
    /// is not.
    pub fn add(
        &mut self,
        new: GroupId,
        reference: GroupId,
        direction: Direction,
        sizing: SplitSizing,
    ) {
        self.add_with(new, reference, direction, |index| match sizing {
            SplitSizing::Auto => Sizing::Auto(index),
            SplitSizing::Distribute => Sizing::Distribute,
            SplitSizing::Split => Sizing::Split(index),
        });
    }

    /// Adds `new` beside `reference`, `size` pixels wide or high.
    pub fn add_sized(&mut self, new: GroupId, reference: GroupId, direction: Direction, size: f32) {
        self.add_with(new, reference, direction, |_| Sizing::Size(size));
    }

    fn add_with(
        &mut self,
        new: GroupId,
        reference: GroupId,
        direction: Direction,
        sizing: impl FnOnce(usize) -> Sizing,
    ) {
        if self.contains(new) || !self.contains(reference) {
            return;
        }
        // A single group turns the root the way of the split.
        let orientation = direction.orientation();
        if self.count() == 1 && self.root.orientation != orientation {
            self.set_orientation(orientation);
        }
        let Some(reference_location) = self.location(reference) else {
            return;
        };
        let location = relative_location(self.root.orientation, &reference_location, direction);
        let index = reference_location.last().copied().unwrap_or(0);
        self.add_at(new, sizing(index), &location);
    }

    /// gridview.ts `addView`. A group's place splits into a branch the other way, holding it and
    /// the new one.
    fn add_at(&mut self, group: GroupId, sizing: Sizing, location: &[usize]) {
        self.unmaximize();
        let Some((&index, parent)) = location.split_last() else {
            return;
        };
        if self.branch(parent).is_some() {
            self.add_child(parent, Node::Leaf(group), sizing, index);
            return;
        }
        let Some((&parent_index, grand_parent)) = parent.split_last() else {
            return;
        };
        let Some(grand) = self.branch(grand_parent) else {
            return;
        };
        let sibling_sizing = grand.items[parent_index]
            .cached_visible_size
            .map_or(Sizing::Size(0.0), Sizing::Invisible);
        let orientation = grand.orientation.flip();
        let orthogonal_size = grand.orthogonal_size;

        let old = self.remove_child(grand_parent, parent_index, None);
        let Node::Leaf(sibling) = old.node else {
            return;
        };
        let new_parent = Branch::new(orientation, old.size, orthogonal_size);
        self.add_child(
            grand_parent,
            Node::Branch(new_parent),
            Sizing::Size(old.size),
            parent_index,
        );
        self.add_child(parent, Node::Leaf(sibling), sibling_sizing, 0);
        let sizing = match sizing {
            Sizing::Split(_) => Sizing::Split(0),
            sizing => sizing,
        };
        self.add_child(parent, Node::Leaf(group), sizing, index);
    }

    /// Removes the group; the last children of its row or column take its space, and a row or
    /// column left with one child is merged into its parent. Does nothing to the last group.
    pub fn remove(&mut self, group: GroupId) {
        self.remove_at(group, |_| None);
    }

    /// Removes the group as `editorPart.removeGroup` does, its space given out by
    /// `workbench.editor.splitSizing`: `Split` as `remove`, `Distribute` evenly, `Auto` evenly if
    /// the sizes were even, or else to the group before it (after it, for the first).
    pub fn remove_with(&mut self, group: GroupId, sizing: SplitSizing) {
        self.remove_at(group, |index| match sizing {
            SplitSizing::Split => None,
            SplitSizing::Distribute => Some(Sizing::Distribute),
            SplitSizing::Auto => Some(Sizing::Auto(if index == 0 { 1 } else { index - 1 })),
        });
    }

    /// gridview.ts `removeView`.
    fn remove_at(&mut self, group: GroupId, sizing: impl FnOnce(usize) -> Option<Sizing>) {
        if self.count() < 2 {
            return;
        }
        let Some(location) = self.location(group) else {
            return;
        };
        let Some((&index, parent)) = location.split_last() else {
            return;
        };
        let sizing = sizing(index);
        self.unmaximize();
        self.remove_child(parent, index, sizing);

        let ctx = self.ctx();
        let Some(parent_branch) = self.branch(parent) else {
            return;
        };
        if parent_branch.items.len() > 1 {
            return;
        }
        let Some((&parent_index, grand_parent)) = parent.split_last() else {
            // The root is left with one child: a group stays in it, a branch becomes the root.
            if matches!(self.root.items[0].node, Node::Branch(_)) {
                let item = self.root.remove_view(0, None, ctx);
                if let Node::Branch(branch) = item.node {
                    self.root = branch;
                }
            }
            return;
        };
        let sibling_visible = parent_branch.items[0].visible();
        let parent_orthogonal_size = parent_branch.orthogonal_size;
        let sibling = self.remove_child(parent, 0, None);
        let Some(grand) = self.branch(grand_parent) else {
            return;
        };
        let mut sizes = grand.sizes();
        self.remove_child(grand_parent, parent_index, sizing);

        match sibling.node {
            Node::Branch(sibling) => {
                // As VS Code, a branch among the children brings its own length.
                let child_sizes: Vec<f32> = sibling.items.iter().map(Item::node_size).collect();
                sizes.splice(parent_index..=parent_index, child_sizes);
                for (i, item) in sibling.items.into_iter().enumerate() {
                    let sizing = item
                        .cached_visible_size
                        .map_or(Sizing::Size(item.node_size()), Sizing::Invisible);
                    self.add_child(grand_parent, item.node, sizing, parent_index + i);
                }
            }
            Node::Leaf(leaf) => {
                let sizing = if sibling_visible {
                    Sizing::Size(parent_orthogonal_size)
                } else {
                    Sizing::Invisible(parent_orthogonal_size)
                };
                self.add_child(grand_parent, Node::Leaf(leaf), sizing, parent_index);
            }
        }
        for (i, size) in sizes.into_iter().enumerate() {
            if let Some(grand) = self.branch_mut(grand_parent) {
                grand.resize_view(i, size, ctx);
            }
        }
    }

    /// Moves `group` beside `reference`: grid.ts `moveView` with `workbench.editor.splitSizing`'s
    /// default.
    pub fn move_group(&mut self, group: GroupId, reference: GroupId, direction: Direction) {
        self.move_group_with(group, reference, direction, SplitSizing::default());
    }

    /// Moves `group` beside `reference`, as `editorPart.moveGroup`: within its row or column it
    /// keeps its size; elsewhere it is removed and added again with `sizing`.
    pub fn move_group_with(
        &mut self,
        group: GroupId,
        reference: GroupId,
        direction: Direction,
        sizing: SplitSizing,
    ) {
        if group == reference {
            return;
        }
        let (Some(source), Some(reference_location)) =
            (self.location(group), self.location(reference))
        else {
            return;
        };
        let target = relative_location(self.root.orientation, &reference_location, direction);
        let (Some((&from, source_parent)), Some((&to, target_parent))) =
            (source.split_last(), target.split_last())
        else {
            return;
        };
        if source_parent == target_parent {
            self.unmaximize();
            // gridview.ts `BranchNode.moveChild`.
            let ctx = self.ctx();
            if let Some(branch) = self.branch_mut(source_parent) {
                let to = to.min(branch.items.len());
                if from == to {
                    return;
                }
                let to = if from < to { to - 1 } else { to };
                branch.move_view(from, to, ctx);
            }
            self.changed(source_parent);
        } else {
            self.remove_with(group, sizing);
            self.add(group, reference, direction, sizing);
        }
    }

    /// The groups beside this one in that direction, left to right and top to bottom: grid.ts
    /// `getNeighborViews`. Empty before the first `layout`.
    pub fn neighbors(&self, group: GroupId, direction: Direction) -> Vec<GroupId> {
        self.neighbors_of(group, direction, false)
    }

    /// As `neighbors`, but at the edge of the grid those at the other edge.
    pub fn neighbors_wrapped(&self, group: GroupId, direction: Direction) -> Vec<GroupId> {
        self.neighbors_of(group, direction, true)
    }

    /// The first of `neighbors`: `editorPart.findGroup({ direction })`, which first sorts them by
    /// when they were last active.
    pub fn neighbor(&self, group: GroupId, direction: Direction) -> Option<GroupId> {
        self.neighbors(group, direction).first().copied()
    }

    fn neighbors_of(&self, group: GroupId, direction: Direction, wrap: bool) -> Vec<GroupId> {
        if !self.layout_enabled {
            return Vec::new();
        }
        let rects = self.rects();
        let Some(&(_, rect)) = rects.iter().find(|(id, _)| *id == group) else {
            return Vec::new();
        };
        let (width, height) = self.size();
        let mut boundary = Boundary::of(rect, direction);
        if wrap {
            match direction {
                Direction::Up if rect.y == 0.0 => boundary.offset = height,
                Direction::Right if rect.x + rect.width == width => boundary.offset = 0.0,
                Direction::Down if rect.y + rect.height == height => boundary.offset = 0.0,
                Direction::Left if rect.x == 0.0 => boundary.offset = width,
                _ => {}
            }
        }
        rects
            .into_iter()
            .filter(|(_, rect)| {
                let other = Boundary::of(*rect, direction.opposite());
                other.offset == boundary.offset && other.intersects(&boundary)
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// Every row and column shares its space evenly: `GroupsArrangement.EVEN`.
    pub fn arrange_even(&mut self) {
        self.unmaximize();
        let ctx = self.ctx();
        self.root.distribute_recursively(ctx);
    }

    /// The group as large as it gets, the others at their minimum: `GroupsArrangement.EXPAND`.
    pub fn expand(&mut self, group: GroupId) {
        let Some(location) = self.location(group) else {
            return;
        };
        self.unmaximize();
        let ctx = self.ctx();
        for depth in 0..location.len() {
            if let Some(branch) = self.branch_mut(&location[..depth]) {
                branch.resize_view(location[depth], f32::INFINITY, ctx);
            }
        }
    }

    /// Whether the other groups are at their minimum (`isGroupExpanded`); never while a group is
    /// maximized.
    pub fn is_expanded(&self, group: GroupId) -> bool {
        if self.maximized.is_some() {
            return false;
        }
        let Some(location) = self.location(group) else {
            return false;
        };
        let ctx = self.ctx();
        (0..location.len()).all(|depth| {
            self.branch(&location[..depth])
                .is_some_and(|branch| branch.is_view_expanded(location[depth], ctx))
        })
    }

    /// Hides every other group, and the rows and columns left empty: `toggleMaximizeGroup`
    /// (gridview.ts `maximizeView`). Needs two groups.
    pub fn maximize(&mut self, group: GroupId) {
        if self.count() < 2 || !self.contains(group) || self.maximized() == Some(group) {
            return;
        }
        self.unmaximize();
        let mut visible = Vec::new();
        self.root.collect_visible(&mut Vec::new(), &mut visible);
        self.hide_all_but(&mut Vec::new(), group);
        self.maximized = Some(Maximized { group, visible });
    }

    fn hide_all_but(&mut self, path: &mut Vec<usize>, group: GroupId) {
        let count = self.branch(path).map_or(0, |branch| branch.items.len());
        for index in 0..count {
            let leaf = match self.branch(path).map(|branch| &branch.items[index].node) {
                Some(Node::Leaf(leaf)) => Some(*leaf),
                Some(Node::Branch(_)) => None,
                None => return,
            };
            match leaf {
                Some(leaf) if leaf != group => self.set_child_visible(path, index, false),
                Some(_) => {}
                None => {
                    path.push(index);
                    self.hide_all_but(path, group);
                    path.pop();
                }
            }
        }
    }

    /// Shows what maximizing hid, at the sizes it had (gridview.ts `exitMaximizedView`).
    pub fn unmaximize(&mut self) {
        if let Some(maximized) = self.maximized.take() {
            self.restore(&mut Vec::new(), &maximized.visible);
        }
    }

    /// Restoring in reverse order also restores the sizes.
    fn restore(&mut self, path: &mut Vec<usize>, visible: &[Vec<usize>]) {
        let count = self.branch(path).map_or(0, |branch| branch.items.len());
        for index in (0..count).rev() {
            path.push(index);
            if self.branch(path).is_some() {
                self.restore(path, visible);
            }
            let shown = visible.contains(path);
            path.pop();
            self.set_child_visible(path, index, shown);
        }
    }

    pub fn maximized(&self) -> Option<GroupId> {
        self.maximized.as_ref().map(|maximized| maximized.group)
    }

    /// Whether the group is shown: false for those maximizing hid.
    pub fn is_visible(&self, group: GroupId) -> bool {
        let Some(location) = self.location(group) else {
            return false;
        };
        (0..location.len()).all(|depth| {
            self.branch(&location[..depth])
                .is_some_and(|branch| branch.items[location[depth]].visible())
        })
    }

    /// The grid to keep, with each group's state from `group`: grid.ts `serialize`. A maximized
    /// grid is kept as it is without the maximizing.
    pub fn to_state(&self, group: impl Fn(GroupId) -> GroupState) -> SerializedGrid {
        if self.maximized.is_some() {
            let mut grid = self.clone();
            grid.unmaximize();
            return grid.to_state(group);
        }
        let (width, height) = self.size();
        let size = match self.root.orientation {
            Orientation::Horizontal => height,
            Orientation::Vertical => width,
        };
        SerializedGrid {
            orientation: self.root.orientation,
            width,
            height,
            root: SerializedNode::Branch {
                size,
                children: self.root.to_state(&group),
            },
        }
    }

    /// The grid of a kept state, laid out at the kept size; None when it has no groups.
    pub fn from_state(grid: &SerializedGrid) -> Option<Grid> {
        Self::from_state_with_min_size(grid, Self::MIN_WIDTH, Self::MIN_HEIGHT)
    }

    /// As `from_state`, groups being at least `min_width` by `min_height`.
    pub fn from_state_with_min_size(
        grid: &SerializedGrid,
        min_width: f32,
        min_height: f32,
    ) -> Option<Grid> {
        let mut seen = HashSet::new();
        let children = match &grid.root {
            SerializedNode::Branch { children, .. } => children.as_slice(),
            leaf => std::slice::from_ref(leaf),
        };
        // As VS Code, the root starts out as long as the kept height; the layout corrects it.
        let root = Branch::from_state(children, grid.orientation, pixels(grid.height), &mut seen);
        if root.items.is_empty() {
            return None;
        }
        let mut result = Grid {
            root,
            min_width,
            min_height,
            layout_enabled: false,
            maximized: None,
        };
        let (width, height) = (pixels(grid.width), pixels(grid.height));
        if width > 0.0 && height > 0.0 {
            result.layout(width, height);
        }
        Some(result)
    }

    fn location(&self, group: GroupId) -> Option<Vec<usize>> {
        let mut path = Vec::new();
        self.root.find(group, &mut path).then_some(path)
    }

    /// The branch at `path`, None if it is a group or not there.
    fn branch(&self, path: &[usize]) -> Option<&Branch> {
        let mut branch = &self.root;
        for &index in path {
            match &branch.items.get(index)?.node {
                Node::Branch(child) => branch = child,
                Node::Leaf(_) => return None,
            }
        }
        Some(branch)
    }

    fn branch_mut(&mut self, path: &[usize]) -> Option<&mut Branch> {
        let mut branch = &mut self.root;
        for &index in path {
            match &mut branch.items.get_mut(index)?.node {
                Node::Branch(child) => branch = child,
                Node::Leaf(_) => return None,
            }
        }
        Some(branch)
    }

    /// The children of the branch at `path` changed, and so may its minimum: each branch above it
    /// keeps it within it, the nearest first (gridview.ts `onDidChange`).
    fn changed(&mut self, path: &[usize]) {
        let ctx = self.ctx();
        for depth in (1..=path.len()).rev() {
            if let Some(parent) = self.branch_mut(&path[..depth - 1]) {
                parent.on_view_change(path[depth - 1], ctx);
            }
        }
    }

    /// gridview.ts `BranchNode.addChild`.
    fn add_child(&mut self, path: &[usize], node: Node, sizing: Sizing, index: usize) {
        let ctx = self.ctx();
        if let Some(branch) = self.branch_mut(path) {
            branch.add_view(node, sizing, index, ctx);
            self.changed(path);
        }
    }

    /// gridview.ts `BranchNode.removeChild`. `path` and `index` name a child that is there.
    fn remove_child(&mut self, path: &[usize], index: usize, sizing: Option<Sizing>) -> Item {
        let ctx = self.ctx();
        let branch = self
            .branch_mut(path)
            .expect("the parent of a child that is there is a branch");
        let item = branch.remove_view(index, sizing, ctx);
        self.changed(path);
        item
    }

    /// gridview.ts `BranchNode.setChildVisible`: a row or column whose children are all hidden
    /// is hidden in its parent, and shown again with the first of them.
    fn set_child_visible(&mut self, path: &[usize], index: usize, visible: bool) {
        let ctx = self.ctx();
        let Some(branch) = self.branch_mut(path) else {
            return;
        };
        if index >= branch.items.len() || branch.items[index].visible() == visible {
            return;
        }
        let were_all_hidden = branch.content_size == 0.0;
        branch.set_view_visible(index, visible, ctx);
        let are_all_hidden = branch.content_size == 0.0;
        if ((visible && were_all_hidden) || (!visible && are_all_hidden))
            && let Some((&last, parent)) = path.split_last()
        {
            self.set_child_visible(parent, last, visible);
        }
    }
}

/// The side of a group's bounds in a direction: grid.ts `Boundary`.
struct Boundary {
    offset: f32,
    start: f32,
    end: f32,
}

impl Boundary {
    fn of(rect: Rect, direction: Direction) -> Self {
        let offset = match direction {
            Direction::Up => rect.y,
            Direction::Right => rect.x + rect.width,
            Direction::Down => rect.y + rect.height,
            Direction::Left => rect.x,
        };
        let (start, end) = match direction.orientation() {
            Orientation::Horizontal => (rect.y, rect.y + rect.height),
            Orientation::Vertical => (rect.x, rect.x + rect.width),
        };
        Boundary { offset, start, end }
    }

    fn intersects(&self, other: &Boundary) -> bool {
        !(self.start >= other.end || other.start >= self.end)
    }
}

/// grid.ts `getRelativeLocation`: where a group goes to be beside the one at `location`.
fn relative_location(root: Orientation, location: &[usize], direction: Direction) -> Vec<usize> {
    // The orientation of the branch the location is in.
    let orientation = if location.len().is_multiple_of(2) {
        root.flip()
    } else {
        root
    };
    if orientation == direction.orientation() {
        let mut location = location.to_vec();
        if let Some(index) = location.last_mut()
            && direction.is_after()
        {
            *index += 1;
        }
        location
    } else {
        let mut location = location.to_vec();
        location.push(usize::from(direction.is_after()));
        location
    }
}

/// VS Code's `clamp`: the maximum wins over the minimum.
fn clamp(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max)
}

/// JavaScript's `Math.round`: halves round up.
fn round(value: f32) -> f32 {
    (value + 0.5).floor()
}

/// A kept size, never negative or not a number.
fn pixels(size: f32) -> f32 {
    if size.is_finite() { size.max(0.0) } else { 0.0 }
}

/// arrays.ts `pushToStart`.
fn push_to_start(indexes: &mut Vec<usize>, value: usize) {
    if let Some(position) = indexes.iter().position(|&i| i == value) {
        indexes.remove(position);
        indexes.insert(0, value);
    }
}

/// arrays.ts `pushToEnd`.
fn push_to_end(indexes: &mut Vec<usize>, value: usize) {
    if let Some(position) = indexes.iter().position(|&i| i == value) {
        indexes.remove(position);
        indexes.push(value);
    }
}

#[cfg(test)]
mod tests {
    use state::{GroupState, Orientation, SerializedGrid, SerializedNode};

    use super::*;

    /// A grid of 800 by 600 whose groups are at least 50 by 50, as VS Code's tests' views.
    fn grid() -> Grid {
        let mut grid = Grid::with_min_size(1, 50.0, 50.0);
        grid.layout(800.0, 600.0);
        grid
    }

    /// No neighbours.
    const NONE: [GroupId; 0] = [];

    fn size(grid: &Grid, group: GroupId) -> [f32; 2] {
        let rect = grid.bounds(group).unwrap();
        [rect.width, rect.height]
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn group(id: GroupId) -> GroupState {
        GroupState {
            id,
            editors: Vec::new(),
            mru: Vec::new(),
            preview: None,
            sticky: 0,
        }
    }

    fn leaf(id: GroupId, size: f32) -> SerializedNode {
        SerializedNode::Leaf {
            size,
            group: group(id),
        }
    }

    fn branch(size: f32, children: Vec<SerializedNode>) -> SerializedNode {
        SerializedNode::Branch { size, children }
    }

    fn sash(branch: &[usize], index: usize) -> SashId {
        SashId {
            branch: branch.to_vec(),
            index,
        }
    }

    // Ported from grid.test.ts.

    #[test]
    fn empty() {
        let mut grid = Grid::with_min_size(1, 100.0, 100.0);
        grid.layout(800.0, 600.0);
        assert_eq!(size(&grid, 1), [800.0, 600.0]);
    }

    #[test]
    fn two_views_vertically() {
        let mut grid = grid();
        assert_eq!(size(&grid, 1), [800.0, 600.0]);
        grid.add_sized(2, 1, Direction::Up, 200.0);
        assert_eq!(size(&grid, 1), [800.0, 400.0]);
        assert_eq!(size(&grid, 2), [800.0, 200.0]);
    }

    #[test]
    fn two_views_horizontally() {
        let mut grid = grid();
        grid.add_sized(2, 1, Direction::Right, 300.0);
        assert_eq!(size(&grid, 1), [500.0, 600.0]);
        assert_eq!(size(&grid, 2), [300.0, 600.0]);
    }

    /// Five groups added with sizes of their own; the layout `serialize_simple_layout` keeps.
    fn simple_layout() -> Grid {
        let mut grid = grid();
        grid.add_sized(2, 1, Direction::Up, 200.0);
        grid.add_sized(3, 1, Direction::Right, 200.0);
        grid.add_sized(4, 2, Direction::Left, 200.0);
        grid.add_sized(5, 1, Direction::Down, 100.0);
        grid
    }

    #[test]
    fn simple_layout_sizes() {
        let mut grid = grid();
        grid.add_sized(2, 1, Direction::Up, 200.0);
        assert_eq!(size(&grid, 1), [800.0, 400.0]);
        assert_eq!(size(&grid, 2), [800.0, 200.0]);

        grid.add_sized(3, 1, Direction::Right, 200.0);
        assert_eq!(size(&grid, 1), [600.0, 400.0]);
        assert_eq!(size(&grid, 2), [800.0, 200.0]);
        assert_eq!(size(&grid, 3), [200.0, 400.0]);

        grid.add_sized(4, 2, Direction::Left, 200.0);
        assert_eq!(size(&grid, 1), [600.0, 400.0]);
        assert_eq!(size(&grid, 2), [600.0, 200.0]);
        assert_eq!(size(&grid, 3), [200.0, 400.0]);
        assert_eq!(size(&grid, 4), [200.0, 200.0]);

        grid.add_sized(5, 1, Direction::Down, 100.0);
        assert_eq!(size(&grid, 1), [600.0, 300.0]);
        assert_eq!(size(&grid, 2), [600.0, 200.0]);
        assert_eq!(size(&grid, 3), [200.0, 400.0]);
        assert_eq!(size(&grid, 4), [200.0, 200.0]);
        assert_eq!(size(&grid, 5), [600.0, 100.0]);

        assert_eq!(grid.bounds(4), Some(rect(0.0, 0.0, 200.0, 200.0)));
        assert_eq!(grid.bounds(2), Some(rect(200.0, 0.0, 600.0, 200.0)));
        assert_eq!(grid.bounds(1), Some(rect(0.0, 200.0, 600.0, 300.0)));
        assert_eq!(grid.bounds(5), Some(rect(0.0, 500.0, 600.0, 100.0)));
        assert_eq!(grid.bounds(3), Some(rect(600.0, 200.0, 200.0, 400.0)));
        assert_eq!(grid.groups(), [4, 2, 1, 5, 3]);
        assert_eq!(grid.count(), 5);
        assert!(grid.contains(5) && !grid.contains(6));
    }

    #[test]
    fn another_simple_layout_with_automatic_size_distribution() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Left, SplitSizing::Distribute);
        assert_eq!(size(&grid, 1), [400.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 600.0]);

        grid.add(3, 1, Direction::Right, SplitSizing::Distribute);
        assert_eq!(size(&grid, 1), [266.0, 600.0]);
        assert_eq!(size(&grid, 2), [266.0, 600.0]);
        assert_eq!(size(&grid, 3), [268.0, 600.0]);

        grid.add(4, 2, Direction::Down, SplitSizing::Distribute);
        assert_eq!(size(&grid, 1), [266.0, 600.0]);
        assert_eq!(size(&grid, 2), [266.0, 300.0]);
        assert_eq!(size(&grid, 3), [268.0, 600.0]);
        assert_eq!(size(&grid, 4), [266.0, 300.0]);

        grid.add(5, 3, Direction::Up, SplitSizing::Distribute);
        assert_eq!(size(&grid, 1), [266.0, 600.0]);
        assert_eq!(size(&grid, 2), [266.0, 300.0]);
        assert_eq!(size(&grid, 3), [268.0, 300.0]);
        assert_eq!(size(&grid, 4), [266.0, 300.0]);
        assert_eq!(size(&grid, 5), [268.0, 300.0]);

        grid.add(6, 3, Direction::Down, SplitSizing::Distribute);
        assert_eq!(size(&grid, 1), [266.0, 600.0]);
        assert_eq!(size(&grid, 2), [266.0, 300.0]);
        assert_eq!(size(&grid, 3), [268.0, 200.0]);
        assert_eq!(size(&grid, 4), [266.0, 300.0]);
        assert_eq!(size(&grid, 5), [268.0, 200.0]);
        assert_eq!(size(&grid, 6), [268.0, 200.0]);
    }

    #[test]
    fn another_simple_layout_with_split_size_distribution() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Left, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [400.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 600.0]);

        grid.add(3, 1, Direction::Right, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [200.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 600.0]);
        assert_eq!(size(&grid, 3), [200.0, 600.0]);

        grid.add(4, 2, Direction::Down, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [200.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 300.0]);
        assert_eq!(size(&grid, 3), [200.0, 600.0]);
        assert_eq!(size(&grid, 4), [400.0, 300.0]);

        grid.add(5, 3, Direction::Up, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [200.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 300.0]);
        assert_eq!(size(&grid, 3), [200.0, 300.0]);
        assert_eq!(size(&grid, 4), [400.0, 300.0]);
        assert_eq!(size(&grid, 5), [200.0, 300.0]);

        grid.add(6, 3, Direction::Down, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [200.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 300.0]);
        assert_eq!(size(&grid, 3), [200.0, 150.0]);
        assert_eq!(size(&grid, 4), [400.0, 300.0]);
        assert_eq!(size(&grid, 5), [200.0, 300.0]);
        assert_eq!(size(&grid, 6), [200.0, 150.0]);
    }

    #[test]
    fn three_two_layout_with_split() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Down, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [800.0, 300.0]);
        assert_eq!(size(&grid, 2), [800.0, 300.0]);

        grid.add(3, 2, Direction::Right, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [800.0, 300.0]);
        assert_eq!(size(&grid, 2), [400.0, 300.0]);
        assert_eq!(size(&grid, 3), [400.0, 300.0]);

        grid.add(4, 1, Direction::Right, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [400.0, 300.0]);
        assert_eq!(size(&grid, 2), [400.0, 300.0]);
        assert_eq!(size(&grid, 3), [400.0, 300.0]);
        assert_eq!(size(&grid, 4), [400.0, 300.0]);

        grid.add(5, 1, Direction::Right, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [200.0, 300.0]);
        assert_eq!(size(&grid, 2), [400.0, 300.0]);
        assert_eq!(size(&grid, 3), [400.0, 300.0]);
        assert_eq!(size(&grid, 4), [400.0, 300.0]);
        assert_eq!(size(&grid, 5), [200.0, 300.0]);
    }

    #[test]
    fn sizing_should_be_correct_after_branch_demotion_50564() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        grid.add(3, 2, Direction::Down, SplitSizing::Split);
        grid.add(4, 2, Direction::Right, SplitSizing::Split);
        assert_eq!(size(&grid, 1), [400.0, 600.0]);
        assert_eq!(size(&grid, 2), [200.0, 300.0]);
        assert_eq!(size(&grid, 3), [400.0, 300.0]);
        assert_eq!(size(&grid, 4), [200.0, 300.0]);

        grid.remove(3);
        assert_eq!(size(&grid, 1), [400.0, 600.0]);
        assert_eq!(size(&grid, 2), [200.0, 600.0]);
        assert_eq!(size(&grid, 4), [200.0, 600.0]);
        assert!(!grid.contains(3));
    }

    #[test]
    fn sizing_should_be_correct_after_branch_demotion_50675() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Down, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
        grid.add(4, 3, Direction::Right, SplitSizing::Distribute);
        assert_eq!(size(&grid, 1), [800.0, 200.0]);
        assert_eq!(size(&grid, 2), [800.0, 200.0]);
        assert_eq!(size(&grid, 3), [400.0, 200.0]);
        assert_eq!(size(&grid, 4), [400.0, 200.0]);

        grid.remove_with(3, SplitSizing::Distribute);
        assert_eq!(size(&grid, 1), [800.0, 200.0]);
        assert_eq!(size(&grid, 2), [800.0, 200.0]);
        assert_eq!(size(&grid, 4), [800.0, 200.0]);
    }

    #[test]
    fn get_neighbor_views_should_work_on_single_view_layout() {
        let grid = grid();
        for direction in [
            Direction::Up,
            Direction::Right,
            Direction::Down,
            Direction::Left,
        ] {
            assert_eq!(grid.neighbors(1, direction), NONE);
            assert_eq!(grid.neighbor(1, direction), None);
            assert_eq!(grid.neighbors_wrapped(1, direction), [1]);
        }
    }

    #[test]
    fn get_neighbor_views_should_work_on_simple_layout() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Down, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
        use Direction::*;

        assert_eq!(grid.neighbors(1, Up), NONE);
        assert_eq!(grid.neighbors(1, Right), NONE);
        assert_eq!(grid.neighbors(1, Down), [2]);
        assert_eq!(grid.neighbors(1, Left), NONE);
        assert_eq!(grid.neighbors_wrapped(1, Up), [3]);
        assert_eq!(grid.neighbors_wrapped(1, Right), [1]);
        assert_eq!(grid.neighbors_wrapped(1, Down), [2]);
        assert_eq!(grid.neighbors_wrapped(1, Left), [1]);

        assert_eq!(grid.neighbors(2, Up), [1]);
        assert_eq!(grid.neighbors(2, Right), NONE);
        assert_eq!(grid.neighbors(2, Down), [3]);
        assert_eq!(grid.neighbors(2, Left), NONE);
        assert_eq!(grid.neighbors_wrapped(2, Up), [1]);
        assert_eq!(grid.neighbors_wrapped(2, Right), [2]);
        assert_eq!(grid.neighbors_wrapped(2, Down), [3]);
        assert_eq!(grid.neighbors_wrapped(2, Left), [2]);

        assert_eq!(grid.neighbors(3, Up), [2]);
        assert_eq!(grid.neighbors(3, Right), NONE);
        assert_eq!(grid.neighbors(3, Down), NONE);
        assert_eq!(grid.neighbors(3, Left), NONE);
        assert_eq!(grid.neighbors_wrapped(3, Up), [2]);
        assert_eq!(grid.neighbors_wrapped(3, Right), [3]);
        assert_eq!(grid.neighbors_wrapped(3, Down), [1]);
        assert_eq!(grid.neighbors_wrapped(3, Left), [3]);
    }

    #[test]
    fn get_neighbor_views_should_work_on_a_complex_layout() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Down, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
        grid.add(5, 4, Direction::Down, SplitSizing::Distribute);
        use Direction::*;

        assert_eq!(grid.neighbors(1, Up), NONE);
        assert_eq!(grid.neighbors(1, Right), NONE);
        assert_eq!(grid.neighbors(1, Down), [2, 4]);
        assert_eq!(grid.neighbors(1, Left), NONE);
        assert_eq!(grid.neighbors(2, Up), [1]);
        assert_eq!(grid.neighbors(2, Right), [4, 5]);
        assert_eq!(grid.neighbors(2, Down), [3]);
        assert_eq!(grid.neighbors(2, Left), NONE);
        assert_eq!(grid.neighbors(4, Up), [1]);
        assert_eq!(grid.neighbors(4, Right), NONE);
        assert_eq!(grid.neighbors(4, Down), [5]);
        assert_eq!(grid.neighbors(4, Left), [2]);
        assert_eq!(grid.neighbors(5, Up), [4]);
        assert_eq!(grid.neighbors(5, Right), NONE);
        assert_eq!(grid.neighbors(5, Down), [3]);
        assert_eq!(grid.neighbors(5, Left), [2]);
        assert_eq!(grid.neighbors(3, Up), [2, 5]);
        assert_eq!(grid.neighbors(3, Right), NONE);
        assert_eq!(grid.neighbors(3, Down), NONE);
        assert_eq!(grid.neighbors(3, Left), NONE);
        // findGroup({ direction }) takes the first.
        assert_eq!(grid.neighbor(3, Up), Some(2));
    }

    #[test]
    fn get_neighbor_views_should_work_on_another_simple_layout() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
        assert_eq!(grid.neighbors(4, Direction::Up), NONE);
        assert_eq!(grid.neighbors(4, Direction::Right), NONE);
        assert_eq!(grid.neighbors(4, Direction::Down), [3]);
        assert_eq!(grid.neighbors(4, Direction::Left), [2]);
    }

    #[test]
    fn get_neighbor_views_should_only_return_immediate_neighbors() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
        assert_eq!(grid.neighbors(1, Direction::Right), [2, 3]);
    }

    /// 1 on the left; on the right 2 and 4 side by side above 3.
    fn four_groups() -> Grid {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
        grid
    }

    #[test]
    fn hiding_splitviews_and_restoring_sizes() {
        let mut grid = four_groups();
        let sizes: Vec<[f32; 2]> = [1, 2, 3, 4].map(|g| size(&grid, g)).to_vec();

        grid.maximize(1);
        // 2, 3 and 4 are hidden, and so are the rows and columns they are in.
        assert_eq!(size(&grid, 1), [800.0, 600.0]);
        assert_eq!(size(&grid, 2), [0.0, 0.0]);
        assert_eq!(size(&grid, 3), [0.0, 0.0]);
        assert_eq!(size(&grid, 4), [0.0, 0.0]);

        grid.unmaximize();
        assert_eq!([1, 2, 3, 4].map(|g| size(&grid, g)).to_vec(), sizes);

        // 1, 3 and 4 are hidden; the column and row of 2 are not, only their other size is 0.
        grid.maximize(2);
        assert_eq!(size(&grid, 1), [0.0, 600.0]);
        assert_eq!(size(&grid, 2), [800.0, 600.0]);
        assert_eq!(size(&grid, 3), [800.0, 0.0]);
        assert_eq!(size(&grid, 4), [0.0, 600.0]);

        grid.unmaximize();
        assert_eq!([1, 2, 3, 4].map(|g| size(&grid, g)).to_vec(), sizes);
    }

    #[test]
    fn changing_orientation_restores_maximized_visibility() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
        grid.maximize(1);
        grid.set_orientation(grid.orientation().flip());
        grid.unmaximize();
        assert_eq!(grid.maximized(), None);
        assert!([1, 2, 3].iter().all(|&g| grid.is_visible(g)));
    }

    #[test]
    fn has_maximized_view() {
        let mut grid = four_groups();
        for group in [1, 2, 3, 4] {
            grid.maximize(group);
            assert_eq!(grid.maximized(), Some(group));
            // While a group is maximized, none is expanded, not even that one.
            assert!([1, 2, 3, 4].iter().all(|&g| !grid.is_expanded(g)));
            grid.unmaximize();
            assert_eq!(grid.maximized(), None);
        }
    }

    #[test]
    fn changes_to_the_grid_unmaximize_the_view() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);

        // Adding a group unmaximizes.
        grid.maximize(1);
        assert_eq!(grid.maximized(), Some(1));
        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
        assert_eq!(grid.maximized(), None);
        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));

        // Removing one too.
        grid.maximize(1);
        grid.remove(4);
        assert_eq!(grid.maximized(), None);
        assert!([1, 2, 3].iter().all(|&g| grid.is_visible(g)));
    }

    #[test]
    fn changes_to_the_grid_sizing_unmaximize_the_view() {
        let mut grid = four_groups();

        // Maximizing another group unmaximizes the first and maximizes the other.
        grid.maximize(1);
        grid.maximize(2);
        assert_eq!(grid.maximized(), Some(2));
        assert!(!grid.is_visible(1));
        assert!(grid.is_visible(2));
        assert!(!grid.is_visible(3));
        assert!(!grid.is_visible(4));

        // Distributing the sizes unmaximizes.
        grid.maximize(1);
        grid.arrange_even();
        assert_eq!(grid.maximized(), None);
        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));

        // Expanding another group unmaximizes.
        grid.maximize(1);
        grid.expand(2);
        assert_eq!(grid.maximized(), None);
        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));

        // Expanding the maximized group too.
        grid.maximize(1);
        grid.expand(1);
        assert_eq!(grid.maximized(), None);
        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));
    }

    #[test]
    fn serialize_empty() {
        let grid = grid();
        assert_eq!(
            grid.to_state(group),
            SerializedGrid {
                orientation: Orientation::Vertical,
                width: 800.0,
                height: 600.0,
                root: branch(800.0, vec![leaf(1, 600.0)]),
            }
        );
    }

    fn simple_layout_state() -> SerializedGrid {
        SerializedGrid {
            orientation: Orientation::Vertical,
            width: 800.0,
            height: 600.0,
            root: branch(
                800.0,
                vec![
                    branch(200.0, vec![leaf(4, 200.0), leaf(2, 600.0)]),
                    branch(
                        400.0,
                        vec![
                            branch(600.0, vec![leaf(1, 300.0), leaf(5, 100.0)]),
                            leaf(3, 200.0),
                        ],
                    ),
                ],
            ),
        }
    }

    #[test]
    fn serialize_simple_layout() {
        assert_eq!(simple_layout().to_state(group), simple_layout_state());
    }

    #[test]
    fn deserialize_empty() {
        let state = grid().to_state(group);
        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
        grid.layout(800.0, 600.0);
        assert_eq!(grid.groups(), [1]);
    }

    #[test]
    fn deserialize_simple_layout() {
        let state = simple_layout().to_state(group);
        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
        assert_eq!(grid.groups(), [4, 2, 1, 5, 3]);
        grid.layout(800.0, 600.0);
        assert_eq!(size(&grid, 1), [600.0, 300.0]);
        assert_eq!(size(&grid, 2), [600.0, 200.0]);
        assert_eq!(size(&grid, 3), [200.0, 400.0]);
        assert_eq!(size(&grid, 4), [200.0, 200.0]);
        assert_eq!(size(&grid, 5), [600.0, 100.0]);
    }

    #[test]
    fn deserialize_simple_layout_with_scaling() {
        let state = simple_layout().to_state(group);
        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
        grid.layout(400.0, 800.0);
        assert_eq!(size(&grid, 1), [300.0, 400.0]);
        assert_eq!(size(&grid, 2), [300.0, 267.0]);
        assert_eq!(size(&grid, 3), [100.0, 533.0]);
        assert_eq!(size(&grid, 4), [100.0, 267.0]);
        assert_eq!(size(&grid, 5), [300.0, 133.0]);
    }

    #[test]
    fn deserialize_4_view_layout_ben_issue_2() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Down, SplitSizing::Split);
        grid.add(3, 2, Direction::Down, SplitSizing::Split);
        grid.add(4, 3, Direction::Right, SplitSizing::Split);
        let state = grid.to_state(group);

        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
        grid.layout(800.0, 600.0);
        assert_eq!(size(&grid, 1), [800.0, 300.0]);
        assert_eq!(size(&grid, 2), [800.0, 150.0]);
        assert_eq!(size(&grid, 3), [400.0, 150.0]);
        assert_eq!(size(&grid, 4), [400.0, 150.0]);
    }

    #[test]
    fn deserialize_2_view_layout_ben_issue_3() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        let state = grid.to_state(group);

        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
        grid.layout(800.0, 600.0);
        assert_eq!(size(&grid, 1), [400.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 600.0]);
    }

    #[test]
    fn deserialize_simple_view_layout_50609() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        grid.add(3, 2, Direction::Down, SplitSizing::Split);
        grid.remove_with(1, SplitSizing::Split);
        let state = grid.to_state(group);

        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
        grid.layout(800.0, 600.0);
        assert_eq!(size(&grid, 2), [800.0, 300.0]);
        assert_eq!(size(&grid, 3), [800.0, 300.0]);
    }

    // Ported from gridview.test.ts.

    #[test]
    fn flipping_orientation_should_preserve_offsets() {
        let mut grid = grid();
        grid.add(2, 1, Direction::Down, SplitSizing::Split);
        assert_eq!(grid.bounds(2), Some(rect(0.0, 300.0, 800.0, 300.0)));

        grid.set_orientation(Orientation::Horizontal);
        assert_eq!(grid.orientation(), Orientation::Horizontal);
        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 400.0, 600.0)));
        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 600.0)));
    }

    // Of our own.

    #[test]
    fn groups_are_at_least_vs_codes_editor_minimum() {
        assert_eq!((Grid::MIN_WIDTH, Grid::MIN_HEIGHT), (220.0, 70.0));
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        grid.drag_sash(&sash(&[], 0), 1000.0);
        assert_eq!(size(&grid, 2), [220.0, 600.0]);
    }

    #[test]
    fn a_new_grid_lays_out_one_group_top_to_bottom() {
        let mut grid = Grid::new(7);
        assert_eq!(grid.orientation(), Orientation::Vertical);
        grid.layout(1000.0, 500.0);
        assert_eq!(grid.size(), (1000.0, 500.0));
        assert_eq!(grid.bounds(7), Some(rect(0.0, 0.0, 1000.0, 500.0)));
        assert_eq!(grid.bounds(8), None);
        assert!(grid.sashes().is_empty());
    }

    #[test]
    fn layout_is_proportional() {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        grid.drag_sash(&sash(&[], 0), -100.0);
        assert_eq!(size(&grid, 1), [300.0, 600.0]);
        grid.layout(1600.0, 300.0);
        assert_eq!(size(&grid, 1), [600.0, 300.0]);
        assert_eq!(size(&grid, 2), [1000.0, 300.0]);
    }

    #[test]
    fn auto_sizing_distributes_even_groups_and_halves_the_reference_otherwise() {
        let mut grid = Grid::new(1);
        grid.layout(1200.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Auto);
        assert_eq!(size(&grid, 1), [600.0, 600.0]);
        grid.add(3, 2, Direction::Right, SplitSizing::Auto);
        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [400.0, 400.0, 400.0]);

        grid.drag_sash(&sash(&[], 0), 100.0);
        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [500.0, 300.0, 400.0]);
        grid.add(4, 1, Direction::Right, SplitSizing::Auto);
        assert_eq!(grid.groups(), [1, 4, 2, 3]);
        assert_eq!(
            [1, 4, 2, 3].map(|g| size(&grid, g)[0]),
            [250.0, 250.0, 300.0, 400.0]
        );
    }

    #[test]
    fn drag_sash_keeps_minimum_sizes_and_the_total() {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        assert_eq!(
            grid.sashes(),
            [Sash {
                id: sash(&[], 0),
                vertical: true,
                rect: rect(400.0, 0.0, 0.0, 600.0),
            }]
        );

        grid.drag_sash(&sash(&[], 0), 100.0);
        assert_eq!(size(&grid, 1), [500.0, 600.0]);
        assert_eq!(size(&grid, 2), [300.0, 600.0]);
        grid.drag_sash(&sash(&[], 0), 1000.0);
        assert_eq!(size(&grid, 1), [580.0, 600.0]);
        assert_eq!(size(&grid, 2), [220.0, 600.0]);
        grid.drag_sash(&sash(&[], 0), -1000.0);
        assert_eq!(size(&grid, 1), [220.0, 600.0]);
        assert_eq!(size(&grid, 2), [580.0, 600.0]);
        assert_eq!(grid.bounds(2), Some(rect(220.0, 0.0, 580.0, 600.0)));
    }

    #[test]
    fn drag_sash_pushes_past_a_neighbour_at_its_minimum() {
        let mut grid = Grid::new(1);
        grid.layout(1200.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Right, SplitSizing::Distribute);
        grid.drag_sash(&sash(&[], 0), 500.0);
        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [760.0, 220.0, 220.0]);
        // A sash that does not exist does nothing.
        grid.drag_sash(&sash(&[], 5), 10.0);
        grid.drag_sash(&sash(&[0], 0), 10.0);
        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [760.0, 220.0, 220.0]);
    }

    /// 1 on the left, 2 above 3 on the right.
    fn nested() -> Grid {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        grid.add(3, 2, Direction::Down, SplitSizing::Split);
        grid
    }

    #[test]
    fn sashes_of_nested_groups() {
        let mut grid = nested();
        assert_eq!(
            grid.sashes(),
            [
                Sash {
                    id: sash(&[], 0),
                    vertical: true,
                    rect: rect(400.0, 0.0, 0.0, 600.0),
                },
                Sash {
                    id: sash(&[1], 0),
                    vertical: false,
                    rect: rect(400.0, 300.0, 400.0, 0.0),
                },
            ]
        );
        grid.drag_sash(&sash(&[1], 0), -100.0);
        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 200.0)));
        assert_eq!(grid.bounds(3), Some(rect(400.0, 200.0, 400.0, 400.0)));
    }

    #[test]
    fn arrange_even_distributes_every_row_and_column() {
        let mut grid = nested();
        grid.drag_sash(&sash(&[], 0), 100.0);
        grid.drag_sash(&sash(&[1], 0), -100.0);
        assert_eq!(size(&grid, 1), [500.0, 600.0]);
        assert_eq!(size(&grid, 2), [300.0, 200.0]);
        grid.arrange_even();
        assert_eq!(size(&grid, 1), [400.0, 600.0]);
        assert_eq!(size(&grid, 2), [400.0, 300.0]);
        assert_eq!(size(&grid, 3), [400.0, 300.0]);
    }

    #[test]
    fn expand_leaves_the_other_groups_at_their_minimum() {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        grid.expand(1);
        assert_eq!(size(&grid, 1), [580.0, 600.0]);
        assert_eq!(size(&grid, 2), [220.0, 600.0]);
        assert!(grid.is_expanded(1));
        assert!(!grid.is_expanded(2));

        let mut grid = nested();
        grid.expand(2);
        assert_eq!(size(&grid, 1), [220.0, 600.0]);
        assert_eq!(size(&grid, 2), [580.0, 530.0]);
        assert_eq!(size(&grid, 3), [580.0, 70.0]);
        assert!(grid.is_expanded(2));
    }

    #[test]
    fn maximize_hides_the_other_groups() {
        let mut grid = nested();
        // One group can't be maximized.
        let mut single = Grid::new(1);
        single.layout(800.0, 600.0);
        single.maximize(1);
        assert_eq!(single.maximized(), None);

        grid.maximize(3);
        assert_eq!(grid.maximized(), Some(3));
        assert_eq!(grid.bounds(3), Some(rect(0.0, 0.0, 800.0, 600.0)));
        assert!(!grid.is_visible(1) && !grid.is_visible(2));
        assert!(grid.sashes().is_empty());
        // What is kept is the grid without the maximized group.
        let kept = grid.to_state(group);
        grid.unmaximize();
        assert_eq!(kept, grid.to_state(group));
        assert_eq!(size(&grid, 1), [400.0, 600.0]);
        assert_eq!(size(&grid, 3), [400.0, 300.0]);
    }

    #[test]
    fn move_group_within_its_row_and_to_another() {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
        grid.add(3, 2, Direction::Right, SplitSizing::Distribute);
        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [266.0, 266.0, 268.0]);

        grid.move_group(3, 1, Direction::Left);
        assert_eq!(grid.groups(), [3, 1, 2]);
        assert_eq!([3, 1, 2].map(|g| size(&grid, g)[0]), [268.0, 266.0, 266.0]);

        grid.move_group(3, 1, Direction::Down);
        assert_eq!(grid.groups(), [1, 3, 2]);
        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 400.0, 300.0)));
        assert_eq!(grid.bounds(3), Some(rect(0.0, 300.0, 400.0, 300.0)));
        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 600.0)));

        // Onto itself, or next to a group that is not there, nothing moves.
        grid.move_group(3, 3, Direction::Up);
        grid.move_group(3, 9, Direction::Up);
        assert_eq!(grid.groups(), [1, 3, 2]);
    }

    #[test]
    fn set_orientation_turns_rows_into_columns() {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Right, SplitSizing::Split);
        assert_eq!(grid.orientation(), Orientation::Horizontal);

        grid.set_orientation(Orientation::Vertical);
        assert_eq!(grid.orientation(), Orientation::Vertical);
        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 800.0, 300.0)));
        assert_eq!(grid.bounds(2), Some(rect(0.0, 300.0, 800.0, 300.0)));
        assert_eq!(grid.neighbors(1, Direction::Down), [2]);

        grid.set_orientation(Orientation::Horizontal);
        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 400.0, 600.0)));
        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 600.0)));
    }

    #[test]
    fn the_first_split_turns_the_root_its_way() {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.add(2, 1, Direction::Left, SplitSizing::Split);
        assert_eq!(grid.orientation(), Orientation::Horizontal);
        assert_eq!(grid.groups(), [2, 1]);
    }

    #[test]
    fn the_last_group_and_a_group_twice_are_refused() {
        let mut grid = Grid::new(1);
        grid.layout(800.0, 600.0);
        grid.remove(1);
        assert_eq!(grid.groups(), [1]);
        grid.add(1, 1, Direction::Right, SplitSizing::Split);
        grid.add(2, 9, Direction::Right, SplitSizing::Split);
        assert_eq!(grid.groups(), [1]);
    }

    #[test]
    fn removing_a_group_promotes_its_column_to_the_root() {
        let mut grid = nested();
        grid.remove(1);
        assert_eq!(grid.orientation(), Orientation::Vertical);
        assert_eq!(grid.bounds(2), Some(rect(0.0, 0.0, 800.0, 300.0)));
        assert_eq!(grid.bounds(3), Some(rect(0.0, 300.0, 800.0, 300.0)));
    }

    #[test]
    fn a_kept_grid_comes_back_at_its_size_and_scales() {
        let state = SerializedGrid {
            orientation: Orientation::Horizontal,
            width: 1000.0,
            height: 600.0,
            root: branch(600.0, vec![leaf(0, 400.0), leaf(3, 600.0)]),
        };
        let mut grid = Grid::from_state(&state).unwrap();
        assert_eq!(grid.size(), (1000.0, 600.0));
        assert_eq!(grid.bounds(0), Some(rect(0.0, 0.0, 400.0, 600.0)));
        assert_eq!(grid.bounds(3), Some(rect(400.0, 0.0, 600.0, 600.0)));
        assert_eq!(grid.to_state(group), state);
        grid.layout(1500.0, 300.0);
        assert_eq!(grid.bounds(3), Some(rect(600.0, 0.0, 900.0, 300.0)));
    }

    #[test]
    fn a_kept_grid_without_groups_is_none() {
        let state = SerializedGrid {
            orientation: Orientation::Horizontal,
            width: 1000.0,
            height: 600.0,
            root: branch(600.0, vec![branch(1000.0, Vec::new())]),
        };
        assert!(Grid::from_state(&state).is_none());
    }

    #[test]
    fn a_kept_grid_of_one_group_at_no_size_fills_the_area() {
        // What `EditorsState::single` keeps.
        let state = SerializedGrid {
            orientation: Orientation::Horizontal,
            width: 0.0,
            height: 0.0,
            root: branch(0.0, vec![leaf(0, 0.0)]),
        };
        let mut grid = Grid::from_state(&state).unwrap();
        grid.layout(900.0, 700.0);
        assert_eq!(grid.bounds(0), Some(rect(0.0, 0.0, 900.0, 700.0)));
    }
}
