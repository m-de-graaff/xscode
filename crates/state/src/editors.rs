//! The editor groups and their tabs, as they are kept between runs. Follows VS Code 1.150.0's
//! `ISerializedEditorGroupModel` (`src/vs/workbench/common/editor/editorGroupModel.ts`) and
//! `ISerializedGrid` (`src/vs/base/browser/ui/grid/grid.ts`): a tree of groups, each with its
//! editors in tab order, the order they were last used in, the preview and how many are pinned
//! (sticky) at the start. Resources are kept as VS Code's URIs.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

pub use crate::backup::Resource;

/// Whether the root of the grid lays its children out left to right or top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    /// Children side by side.
    #[default]
    Horizontal,
    /// Children one above the other.
    Vertical,
}

impl Orientation {
    pub fn flip(self) -> Self {
        match self {
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Horizontal,
        }
    }
}

/// The grid of groups, with the size it was laid out at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SerializedGrid {
    pub orientation: Orientation,
    pub width: f32,
    pub height: f32,
    pub root: SerializedNode,
}

/// A group, or a row or column of nodes, each with its size along its parent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SerializedNode {
    Branch {
        size: f32,
        children: Vec<SerializedNode>,
    },
    Leaf {
        size: f32,
        group: GroupState,
    },
}

impl SerializedNode {
    /// The groups in it, left to right and top to bottom.
    pub fn groups(&self) -> Vec<&GroupState> {
        match self {
            SerializedNode::Leaf { group, .. } => vec![group],
            SerializedNode::Branch { children, .. } => {
                children.iter().flat_map(SerializedNode::groups).collect()
            }
        }
    }
}

/// One group: its editors in tab order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupState {
    pub id: u32,
    pub editors: Vec<EditorState>,
    /// Indexes into `editors`, the one used last first.
    pub mru: Vec<usize>,
    /// The editor in preview, in italics, that the next opened file replaces.
    pub preview: Option<usize>,
    /// How many editors at the start are pinned.
    pub sticky: usize,
}

impl<'de> Deserialize<'de> for GroupState {
    /// An editor whose resource this app does not open is left out, and the indexes follow.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            id: u32,
            #[serde(default)]
            editors: Vec<Value>,
            #[serde(default)]
            mru: Vec<usize>,
            #[serde(default)]
            preview: Option<usize>,
            #[serde(default)]
            sticky: usize,
        }
        let raw = Raw::deserialize(deserializer)?;
        let mut editors = Vec::new();
        let mut index = Vec::new();
        for value in raw.editors {
            match serde_json::from_value::<EditorState>(value) {
                Ok(editor) => {
                    index.push(Some(editors.len()));
                    editors.push(editor);
                }
                Err(_) => index.push(None),
            }
        }
        let new = |old: usize| index.get(old).copied().flatten();
        let sticky = (0..raw.sticky).filter_map(new).count();
        Ok(GroupState {
            id: raw.id,
            mru: raw.mru.into_iter().filter_map(new).collect(),
            preview: raw.preview.and_then(new),
            sticky,
            editors,
        })
    }
}

/// An open editor: what it shows, and where its cursors and scroll were.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditorState {
    #[serde(serialize_with = "to_uri", deserialize_with = "from_uri")]
    pub resource: Resource,
    #[serde(default)]
    pub view: Option<ViewState>,
    /// What shows in place of the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneState>,
}

/// A preview in a tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PaneState {
    /// A Markdown preview, and the line at its top.
    Markdown {
        line: Option<f64>,
        /// The preview has a tab of its own, beside that of the file.
        tab: Option<PreviewTabState>,
    },
    /// An image, `imagePreviewViewState`: its scale, or `None` when all of it shows, and how far
    /// it is scrolled.
    Image {
        scale: Option<f32>,
        left: f32,
        top: f32,
    },
}

/// VS Code's state of a `markdown.preview` web view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewTabState {
    /// It stays at its file when another one is edited.
    pub locked: bool,
    /// The group its file opens in: `resourceColumn`.
    pub source_group: u32,
}

impl EditorState {
    /// The tab of a preview, which is not the tab of its file.
    pub fn preview_tab(&self) -> Option<&PreviewTabState> {
        match &self.pane {
            Some(PaneState::Markdown { tab, .. }) => tab.as_ref(),
            _ => None,
        }
    }
}

/// What VS Code's `textEditorViewState` keeps of a text editor.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewState {
    /// Each selection as anchor line and column, head line and column, from 1.
    pub selections: Vec<[u32; 4]>,
    pub scroll_top: f32,
    pub scroll_left: f32,
    /// The first lines of the folded ranges.
    pub folded: Vec<u32>,
}

fn to_uri<S: Serializer>(resource: &Resource, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&resource.to_uri())
}

fn from_uri<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Resource, D::Error> {
    let uri = String::deserialize(deserializer)?;
    Resource::from_uri(&uri)
        .ok_or_else(|| serde::de::Error::custom(format!("not a file or untitled text: {uri}")))
}

/// All groups, which one is active, and the order they were used in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditorsState {
    pub grid: SerializedGrid,
    pub active_group: u32,
    /// Group ids, the one used last first.
    pub mru_groups: Vec<u32>,
}

impl EditorsState {
    /// One group with one editor, as when a single file was open.
    pub fn single(resource: Resource) -> Self {
        let group = GroupState {
            id: 0,
            editors: vec![EditorState {
                resource,
                view: None,
                pane: None,
            }],
            mru: vec![0],
            preview: None,
            sticky: 0,
        };
        EditorsState {
            grid: SerializedGrid {
                orientation: Orientation::Horizontal,
                width: 0.0,
                height: 0.0,
                root: SerializedNode::Branch {
                    size: 0.0,
                    children: vec![SerializedNode::Leaf { size: 0.0, group }],
                },
            },
            active_group: 0,
            mru_groups: vec![0],
        }
    }

    /// The groups, left to right and top to bottom.
    pub fn groups(&self) -> Vec<&GroupState> {
        self.grid.root.groups()
    }

    /// What every group shows, each once, in the order of the groups and their tabs.
    pub fn resources(&self) -> Vec<Resource> {
        let mut resources: Vec<Resource> = Vec::new();
        for group in self.groups() {
            for editor in &group.editors {
                if !resources.contains(&editor.resource) {
                    resources.push(editor.resource.clone());
                }
            }
        }
        resources
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::{StateStore, WorkspaceId, WorkspaceState};

    fn file(path: &str) -> EditorState {
        EditorState {
            resource: Resource::File(PathBuf::from(path)),
            view: None,
            pane: None,
        }
    }

    /// Two groups side by side: the left with a pinned file, a preview and an untitled text, the
    /// right with one file and its cursor.
    fn two_groups() -> EditorsState {
        let left = GroupState {
            id: 0,
            editors: vec![
                file("/p/a.rs"),
                file("/p/b.rs"),
                EditorState {
                    resource: Resource::Untitled("Untitled-1".into()),
                    view: None,
                    pane: None,
                },
            ],
            mru: vec![1, 0, 2],
            preview: Some(1),
            sticky: 1,
        };
        let right = GroupState {
            id: 3,
            editors: vec![EditorState {
                resource: Resource::File(PathBuf::from("/p/c.rs")),
                view: Some(ViewState {
                    selections: vec![[4, 2, 4, 9]],
                    scroll_top: 120.0,
                    scroll_left: 0.0,
                    folded: vec![10],
                }),
                pane: None,
            }],
            mru: vec![0],
            preview: None,
            sticky: 0,
        };
        EditorsState {
            grid: SerializedGrid {
                orientation: Orientation::Horizontal,
                width: 1000.0,
                height: 600.0,
                root: SerializedNode::Branch {
                    size: 600.0,
                    children: vec![
                        SerializedNode::Leaf {
                            size: 400.0,
                            group: left,
                        },
                        SerializedNode::Leaf {
                            size: 600.0,
                            group: right,
                        },
                    ],
                },
            },
            active_group: 3,
            mru_groups: vec![3, 0],
        }
    }

    #[test]
    fn the_editors_survive_a_round_trip_through_json() {
        let state = two_groups();
        let json = serde_json::to_string(&state).unwrap();
        let back: EditorsState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, state);
        // Resources are kept as VS Code's URIs.
        assert!(json.contains("\"untitled:Untitled-1\""), "{json}");
        assert!(json.contains("\"file:///p/a.rs\""), "{json}");
    }

    #[test]
    fn groups_are_listed_in_grid_order() {
        let state = two_groups();
        let ids: Vec<u32> = state.groups().iter().map(|group| group.id).collect();
        assert_eq!(ids, [0, 3]);
        assert_eq!(state.grid.root.groups().len(), 2);
    }

    #[test]
    fn the_resources_of_all_groups_once_each() {
        let mut state = two_groups();
        if let SerializedNode::Branch { children, .. } = &mut state.grid.root
            && let SerializedNode::Leaf { group, .. } = &mut children[1]
        {
            group.editors.push(file("/p/a.rs"));
        }
        assert_eq!(
            state.resources(),
            [
                Resource::File(PathBuf::from("/p/a.rs")),
                Resource::File(PathBuf::from("/p/b.rs")),
                Resource::Untitled("Untitled-1".into()),
                Resource::File(PathBuf::from("/p/c.rs")),
            ]
        );
    }

    #[test]
    fn one_file_is_one_group_with_one_tab() {
        let state = EditorsState::single(Resource::File(PathBuf::from("/p/a.rs")));
        let groups = state.groups();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].editors, [file("/p/a.rs")]);
        assert_eq!(groups[0].mru, [0]);
        assert_eq!(state.active_group, groups[0].id);
    }

    #[test]
    fn a_workspace_kept_before_tabs_reopens_its_file() {
        // What P21 kept: the file that was open, no editors.
        let old = r#"{ "expanded": ["src"], "scroll_top": 0.0, "open_file": "/p/a.rs" }"#;
        let state: WorkspaceState = serde_json::from_str(old).unwrap();
        let editors = state.editors_or_open_file().unwrap();
        assert_eq!(editors.groups()[0].editors, [file("/p/a.rs")]);
        assert!(WorkspaceState::default().editors_or_open_file().is_none());
    }

    #[test]
    fn the_editors_are_kept_per_workspace_and_for_the_window_without_a_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        let id = WorkspaceId::for_folder_path("/p", None);
        let kept = WorkspaceState {
            editors: Some(two_groups()),
            ..WorkspaceState::default()
        };
        store.save_workspace(&id, &kept).unwrap();
        assert_eq!(store.load_workspace(&id).unwrap(), kept);

        assert_eq!(store.load_empty_window().unwrap(), None);
        store.save_empty_window(Some(&two_groups())).unwrap();
        assert_eq!(store.load_empty_window().unwrap(), Some(two_groups()));
        store.save_empty_window(None).unwrap();
        assert_eq!(store.load_empty_window().unwrap(), None);
    }

    #[test]
    fn a_resource_that_is_not_a_uri_drops_its_editor() {
        let json = r#"{ "resource": "http://example.com/a", "view": null }"#;
        assert!(serde_json::from_str::<EditorState>(json).is_err());
        // In a group, only that editor goes.
        let group = r#"{ "id": 1, "editors": [
            { "resource": "http://example.com/a" },
            { "resource": "file:///p/a.rs" }
        ], "mru": [1, 0], "preview": 1, "sticky": 0 }"#;
        let group: GroupState = serde_json::from_str(group).unwrap();
        assert_eq!(group.editors, [file("/p/a.rs")]);
        assert_eq!(group.mru, [0]);
        assert_eq!(group.preview, Some(0));
    }

    #[test]
    fn what_shows_in_place_of_the_text_is_kept() {
        let with = |pane| EditorState {
            pane: Some(pane),
            ..file("/p/a.md")
        };
        let locked = with(PaneState::Markdown {
            line: Some(3.5),
            tab: Some(PreviewTabState {
                locked: true,
                source_group: 2,
            }),
        });
        let image = with(PaneState::Image {
            scale: None,
            left: 1.0,
            top: 2.0,
        });
        for state in [&locked, &image] {
            let json = serde_json::to_string(state).unwrap();
            assert_eq!(serde_json::from_str::<EditorState>(&json).unwrap(), *state);
        }
        assert!(locked.preview_tab().is_some_and(|tab| tab.locked));
        assert_eq!(image.preview_tab(), None);
        // As it was kept before there were previews.
        let before = r#"{ "resource": "file:///p/a.md", "view": null }"#;
        let before: EditorState = serde_json::from_str(before).unwrap();
        assert_eq!(before.pane, None);
        assert!(!serde_json::to_string(&before).unwrap().contains("pane"));
    }
}
