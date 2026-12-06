//! `BrowserScreen`: the browse window over the core's `BrowserView` (SCRB-01
//! to SCRB-03, Browser AC 1, 2, 16, 25, 26). The toolbar, the content with its
//! sections, the batch strip, the floating selection bar, the status bar and
//! the drag ghost, composed from the application widgets.

use crate::dispatch::{Dispatch, Images};
use crate::widgets::{
    ApplicationStatusBar, ApplicationToolbar, BatchBar, DragGhost, DraggedTile, FolderGrid,
    GroupSection, GroupingCallout, SelectionBar,
};
use gpui_kit::base::ObservedElement;
use gpui_kit::{
    App, AppContext as _, Div, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Point, RenderOnce, ScrollHandle, Stateful, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
};
use stacker_core::api::{self, BatchBarView, BrowserView, GroupId, ItemId, SectionKey, StatusView};
use std::cell::RefCell;
use std::rc::Rc;
use ui_kit::theme::Tokens;
use ui_kit::{Alert, Button, DragAutoScroll, EmptyState, IconName, TileGridState};

/// The margins of the content: 28 px at the sides.
const CONTENT_MARGIN: f32 = 28.0;

/// The callback of a drag over a group: it receives the dragged item, the group and the pointer
/// position.
type HoverHandler = Rc<dyn Fn(ItemId, GroupId, Point<Pixels>, &mut Window, &mut App)>;
/// The callback of a browser action that needs only the window and the app.
type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The drag in progress: the core's preview for the group under the pointer
/// and where the pointer is.
#[derive(Clone, Debug)]
pub struct DragState {
    /// The preview of dragging onto `group`.
    pub preview: api::DragPreview,
    /// The group under the pointer.
    pub group: GroupId,
    /// The pointer, in window coordinates.
    pub position: Point<Pixels>,
}

/// What the screen keeps between frames: the status bar, which holds a slider
/// entity, and the scroll and reflow memory of every grid. The owner holds one
/// and hands it to each render; clones share the memory.
#[derive(Clone)]
pub struct BrowserState {
    status: Entity<ApplicationStatusBar>,
    folders: TileGridState,
    sections: Rc<RefCell<Vec<(SectionKey, TileGridState)>>>,
    /// Scrolls the content while a tile is dragged to its edge; built once, so the clones every
    /// render makes share one frame loop.
    auto_scroll: DragAutoScroll,
}

impl BrowserState {
    /// The state of a screen whose status bar shows `status`.
    pub fn new(status: &StatusView, dispatch: Dispatch, window: &Window, cx: &mut App) -> Self {
        let bar = cx.new(|cx| ApplicationStatusBar::new(status, dispatch, window, cx));
        Self {
            status: bar,
            folders: TileGridState::new(),
            sections: Rc::default(),
            auto_scroll: DragAutoScroll::new(&ScrollHandle::new()),
        }
    }

    /// The status bar view.
    pub fn status(&self) -> &Entity<ApplicationStatusBar> {
        &self.status
    }

    /// The grid state of the section `key`.
    fn grid(&self, key: &SectionKey) -> TileGridState {
        let mut sections = self.sections.borrow_mut();
        if let Some((_, grid)) = sections.iter().find(|(section_key, _)| section_key == key) {
            return grid.clone();
        }
        let grid = TileGridState::new();
        sections.push((key.clone(), grid.clone()));
        grid
    }
}

/// The browse window. IDs: `browser-screen`, the scrolling content
/// `browser-content`, the alert `folder-alert`, the empty state `empty`; the
/// widgets keep their own (`toolbar`, `folders`, `("group", id)`,
/// `selection-bar`, `batch-bar`, `status`, `drag-ghost`).
#[derive(IntoElement)]
pub struct BrowserScreen {
    view: BrowserView,
    state: BrowserState,
    images: Images,
    dispatch: Dispatch,
    batch: Option<BatchBarView>,
    drag: Option<DragState>,
    on_drag_hover: Option<HoverHandler>,
    on_preferences: Option<Handler>,
}

impl BrowserScreen {
    /// A screen over `view`.
    pub fn new(
        view: &BrowserView,
        state: &BrowserState,
        images: Images,
        dispatch: Dispatch,
    ) -> Self {
        Self {
            view: view.clone(),
            state: state.clone(),
            images,
            dispatch,
            batch: None,
            drag: None,
            on_drag_hover: None,
            on_preferences: None,
        }
    }

    /// The strip docked above the status bar while the wizard is minimized.
    pub fn batch_bar(mut self, batch: Option<&BatchBarView>) -> Self {
        self.batch = batch.cloned();
        self
    }

    /// The drag in progress, if any: its ghost follows the pointer.
    pub fn drag(mut self, drag: Option<&DragState>) -> Self {
        self.drag = drag.cloned();
        self
    }

    /// Calls `handler` while a tile is dragged over a group that takes a drop.
    pub fn on_drag_hover(
        mut self,
        handler: impl Fn(ItemId, GroupId, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drag_hover = Some(Rc::new(handler));
        self
    }

    /// Calls `handler` when the user presses Preferences.
    pub fn on_preferences(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_preferences = Some(Rc::new(handler));
        self
    }
}

/// The scrolling content of the browse window.
type Content = ObservedElement<Stateful<Div>>;

/// What the content builders read: the view, the screen's memory and the shared handlers.
struct ContentParts<'a> {
    view: &'a BrowserView,
    state: &'a BrowserState,
    width: Pixels,
    images: &'a Images,
    dispatch: &'a Dispatch,
}

impl ContentParts<'_> {
    /// The scrolling container, with nothing in it yet; it scrolls while a tile is dragged to
    /// its top or bottom edge, so a group that is off screen can be reached.
    fn content_area(auto_scroll: &DragAutoScroll) -> Content {
        let area = div()
            .id("browser-content")
            .test_support()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(28.0))
            .pt(px(20.0))
            .px(px(CONTENT_MARGIN))
            .pb(px(120.0));
        auto_scroll.clone().attach::<DraggedTile, _>(area)
    }

    /// `content` with the alert, the callout, the folders and the empty state.
    fn header_cards(&self, mut content: Content) -> Content {
        let (view, dispatch) = (self.view, self.dispatch);
        if let Some(alert) = &view.alert {
            content = content.child(Alert::new(
                "folder-alert",
                alert.title.clone(),
                alert.message.clone(),
            ));
        }
        if let Some(callout) = &view.callout {
            content = content.child(GroupingCallout::new(callout, dispatch.clone()));
        }
        if !view.folders.is_empty() {
            content = content.child(FolderGrid::new(
                &view.folders,
                &self.state.folders,
                self.width,
                dispatch.clone(),
            ));
        }
        if let Some(empty) = &view.empty {
            let open = dispatch.clone();
            content = content.child(
                EmptyState::new(
                    "empty",
                    IconName::ImageFrame,
                    empty.title.clone(),
                    empty.body.clone(),
                )
                .action(
                    Button::new("empty-open-folder", empty.action_label.clone())
                        .variant(ui_kit::ButtonVariant::Primary)
                        .on_click(move |_, window, cx| {
                            ApplicationToolbar::pick_folder(open.clone(), window, cx)
                        }),
                ),
            );
        }
        content
    }

    /// `content` with one section per group; the group under the pointer shows the drag.
    fn sections(
        &self,
        mut content: Content,
        drag: Option<&DragState>,
        on_drag_hover: Option<&HoverHandler>,
    ) -> Content {
        let hovered = drag.map(|dragged| dragged.group);
        for section in &self.view.sections {
            let group = match section.key {
                SectionKey::Group(group) => Some(group),
                SectionKey::Ungrouped => None,
            };
            let mut screen_section = GroupSection::new(
                section,
                &self.state.grid(&section.key),
                self.width,
                self.view.status.thumbnail_size,
                self.images.clone(),
                self.dispatch.clone(),
            );
            if let Some(drag) = drag.filter(|_| group == hovered) {
                screen_section = screen_section.drag_over(Some(&drag.preview));
            }
            if let Some(handler) = on_drag_hover {
                let handler = handler.clone();
                screen_section =
                    screen_section.on_drag_hover(move |item, group, at, window, cx| {
                        handler(item, group, at, window, cx)
                    });
            }
            content = content.child(screen_section);
        }
        content
    }
}

impl BrowserScreen {
    /// The toolbar, with Preferences wired to `on_preferences`.
    fn toolbar(
        view: &BrowserView,
        dispatch: &Dispatch,
        on_preferences: Option<Handler>,
    ) -> ApplicationToolbar {
        let mut toolbar = ApplicationToolbar::new(&view.toolbar, dispatch.clone());
        if let Some(handler) = on_preferences {
            toolbar = toolbar.on_preferences(move |window, cx| handler(window, cx));
        }
        toolbar
    }
}

impl RenderOnce for BrowserScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let (view, state, dispatch, images) = (self.view, self.state, self.dispatch, self.images);
        let width = window.viewport_size().width - px(2.0 * CONTENT_MARGIN);
        state
            .status
            .update(cx, |bar, cx| bar.set_view(&view.status, window, cx));

        let toolbar = Self::toolbar(&view, &dispatch, self.on_preferences);
        let parts = ContentParts {
            view: &view,
            state: &state,
            width,
            images: &images,
            dispatch: &dispatch,
        };
        let content = parts.sections(
            parts.header_cards(ContentParts::content_area(&state.auto_scroll)),
            self.drag.as_ref(),
            self.on_drag_hover.as_ref(),
        );

        let mut body = div().relative().flex().flex_col().flex_1().min_h_0();
        body = body.child(content);
        if let Some(selection) = &view.selection {
            body = body.child(SelectionBar::new(selection, dispatch.clone()));
        }

        let mut root = div()
            .id("browser-screen")
            .test_support()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.background)
            .text_color(palette.text)
            .child(toolbar)
            .child(body);
        if let Some(batch) = &self.batch {
            root = root.child(BatchBar::new(batch, dispatch.clone()));
        }
        root = root.child(state.status.clone());
        if let Some(drag) = self.drag {
            root = root.child(
                div()
                    .absolute()
                    .left(drag.position.x + px(14.0))
                    .top(drag.position.y + px(14.0))
                    .child(DragGhost::new(&drag.preview, images)),
            );
        }
        root
    }
}
