//! VS Code file icon themes: which icon a file or folder gets. VS Code turns a theme into CSS rules
//! and gives each file a list of classes (`getIconClasses`); the rule with the most classes wins,
//! and of those the last one. This works out the same rule without CSS. Ports
//! `FileIconThemeLoader.processIconThemeDocument` of VS Code 1.150.0's
//! `src/vs/workbench/services/themes/browser/fileIconThemeData.ts` and `getIconClasses` of
//! `src/vs/editor/common/services/getIconClasses.ts` (MIT, Copyright (c) Microsoft Corporation).

use std::borrow::Cow;
use std::collections::HashMap;

use jsonc_parser::{JsonObject, JsonValue};

use crate::color_theme::join;
use crate::{Color, ThemeKind};

/// What an icon is drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconImage {
    /// An SVG or PNG file in the extension, by its path there.
    File(String),
    /// A character of an icon font: not drawn yet.
    Font {
        character: String,
        color: Option<Color>,
    },
}

/// An icon of the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IconId(usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    File,
    Folder,
    /// A folder of the workspace.
    RootFolder,
}

/// A file or folder to find the icon of.
#[derive(Debug, Clone, Copy)]
pub struct Item<'a> {
    pub kind: ItemKind,
    /// Its name, without the folder.
    pub name: &'a str,
    /// The name of the folder it is in.
    pub parent: Option<&'a str>,
    /// A folder that shows what is in it.
    pub expanded: bool,
    /// The language of a file: `syntax::language_id`.
    pub language_id: Option<&'a str>,
}

/// Which colors a rule is for: VS Code's `light` and `highContrast` sections only apply to
/// themes of that kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variant {
    All,
    Light,
    HighContrast,
}

impl Variant {
    fn applies(self, kind: ThemeKind) -> bool {
        match self {
            Variant::All => true,
            Variant::Light => kind == ThemeKind::Light,
            Variant::HighContrast => {
                matches!(
                    kind,
                    ThemeKind::HighContrastDark | ThemeKind::HighContrastLight
                )
            }
        }
    }
}

/// One CSS selector of the theme.
#[derive(Debug, Clone)]
struct Rule {
    variant: Variant,
    /// The folder name the item must be in (`.<parent>-name-dir-icon`).
    parent: Option<String>,
    /// Only for an expanded folder.
    expanded: bool,
    /// The number of classes in the selector.
    specificity: u32,
    icon: usize,
}

/// A loaded icon theme.
#[derive(Debug, Clone)]
pub struct FileIconTheme {
    pub has_file_icons: bool,
    pub has_folder_icons: bool,
    pub hides_explorer_arrows: bool,
    icons: Vec<IconImage>,
    /// For each icon, where its CSS rule is in the style sheet: a later one wins a tie.
    order: Vec<usize>,
    files: Vec<Rule>,
    folders: Vec<Rule>,
    root_folders: Vec<Rule>,
    file_names: HashMap<String, Vec<Rule>>,
    extensions: HashMap<String, Vec<Rule>>,
    languages: HashMap<String, Vec<Rule>>,
    folder_names: HashMap<String, Vec<Rule>>,
    root_folder_names: HashMap<String, Vec<Rule>>,
}

/// The classes of `.monaco-tl-twistie.collapsible:not(.collapsed) + .monaco-tl-contents`.
const EXPANDED_CLASSES: u32 = 4;

/// `handleParentFolder`: `parent/name` is `name` in a folder named `parent`.
fn split_parent(key: &str) -> (Option<String>, &str) {
    match key.rfind('/') {
        Some(slash) => (Some(key[..slash].to_owned()), &key[slash + 1..]),
        None => (None, key),
    }
}

impl FileIconTheme {
    /// Reads a theme file. `path` is where it is in the extension; `read` gives a file of the
    /// extension, for VS Code's error when the file cannot be read.
    pub fn load(text: &str, path: &str) -> Result<FileIconTheme, String> {
        let document = match crate::json::parse_ordered(text)? {
            Some(JsonValue::Object(document)) => document,
            _ => return Err("Invalid format for file icons theme file: Object expected.".into()),
        };
        Ok(Builder::new(path).build(document))
    }

    /// The icon of a file or folder, in a theme of a kind. `None` when no rule applies.
    pub fn icon(&self, item: &Item, kind: ThemeKind) -> Option<IconId> {
        let name = item.name.to_lowercase();
        let parent = item.parent.map(str::to_lowercase);
        let mut best: Option<(u32, usize, usize)> = None;
        let mut consider = |rules: Option<&Vec<Rule>>| {
            for rule in rules.into_iter().flatten() {
                if !rule.variant.applies(kind)
                    || (rule.expanded && !item.expanded)
                    || (rule.parent.is_some() && rule.parent != parent)
                {
                    continue;
                }
                let candidate = (rule.specificity, self.order[rule.icon], rule.icon);
                if best.is_none_or(|best| (candidate.0, candidate.1) > (best.0, best.1)) {
                    best = Some(candidate);
                }
            }
        };
        match item.kind {
            ItemKind::File => {
                consider(Some(&self.files));
                consider(self.file_names.get(&name));
                // The classes of each extension exist only for names up to 255 chars.
                if name.len() <= 255 {
                    for (dot, _) in name.match_indices('.') {
                        consider(self.extensions.get(&name[dot + 1..]));
                    }
                }
                if let Some(language) = item.language_id {
                    consider(self.languages.get(language));
                }
            }
            ItemKind::Folder => {
                consider(Some(&self.folders));
                consider(self.folder_names.get(&name));
            }
            ItemKind::RootFolder => {
                consider(Some(&self.root_folders));
                consider(self.root_folder_names.get(&name));
            }
        }
        best.map(|(_, _, icon)| IconId(icon))
    }

    pub fn image(&self, icon: IconId) -> &IconImage {
        &self.icons[icon.0]
    }

    fn rules(&mut self, selector: &Selector) -> (&mut Vec<Rule>, Option<String>, u32, bool) {
        // Every selector starts with `.show-file-icons` and ends with the kind's class.
        let expanded_specificity = |expanded: bool| if expanded { EXPANDED_CLASSES } else { 0 };
        match *selector {
            Selector::File => (&mut self.files, None, 2, false),
            Selector::Folder { expanded } => (
                &mut self.folders,
                None,
                2 + expanded_specificity(expanded),
                expanded,
            ),
            Selector::RootFolder { expanded } => (
                &mut self.root_folders,
                None,
                2 + expanded_specificity(expanded),
                expanded,
            ),
            Selector::FolderName { ref key, expanded } => {
                let (parent, name) = split_parent(key);
                let specificity = 3 + u32::from(parent.is_some()) + expanded_specificity(expanded);
                let rules = self.folder_names.entry(name.to_owned()).or_default();
                (rules, parent, specificity, expanded)
            }
            Selector::RootFolderName { ref key, expanded } => {
                let rules = self.root_folder_names.entry(key.to_owned()).or_default();
                (rules, None, 3 + expanded_specificity(expanded), expanded)
            }
            Selector::Language(ref id) => (
                self.languages.entry(id.clone()).or_default(),
                None,
                3,
                false,
            ),
            Selector::Extension(ref key) => {
                let (parent, name) = split_parent(key);
                let segments = name.split('.').count() as u32;
                let specificity = 3 + segments + u32::from(parent.is_some());
                let rules = self.extensions.entry(name.to_owned()).or_default();
                (rules, parent, specificity, false)
            }
            Selector::FileName(ref key) => {
                let (parent, name) = split_parent(key);
                let segments = name.split('.').count() as u32;
                let specificity = 4 + segments + u32::from(parent.is_some());
                let rules = self.file_names.entry(name.to_owned()).or_default();
                (rules, parent, specificity, false)
            }
        }
    }
}

/// Turns a theme document into rules, as `processIconThemeDocument` turns it into CSS.
struct Builder {
    theme: FileIconTheme,
    /// The folder of the theme file: icon paths are relative to it.
    path: String,
    /// The definition of each icon id, in the order the selectors first name them.
    ids: Vec<String>,
    by_id: HashMap<String, usize>,
    has_specific_file_icons: bool,
}

impl Builder {
    fn new(path: &str) -> Builder {
        Builder {
            theme: FileIconTheme {
                has_file_icons: false,
                has_folder_icons: false,
                hides_explorer_arrows: false,
                icons: Vec::new(),
                order: Vec::new(),
                files: Vec::new(),
                folders: Vec::new(),
                root_folders: Vec::new(),
                file_names: HashMap::new(),
                extensions: HashMap::new(),
                languages: HashMap::new(),
                folder_names: HashMap::new(),
                root_folder_names: HashMap::new(),
            },
            path: path.to_owned(),
            ids: Vec::new(),
            by_id: HashMap::new(),
            has_specific_file_icons: false,
        }
    }

    fn build(mut self, mut document: JsonObject) -> FileIconTheme {
        self.theme.hides_explorer_arrows =
            document.get_boolean("hidesExplorerArrows") == Some(true);
        let Some(definitions) = document.take_object("iconDefinitions") else {
            return self.theme;
        };
        let light = document.take_object("light");
        let high_contrast = document.take_object("highContrast");
        // As the rules: `.vs` for light themes, then `.hc-black` and `.hc-light` for both kinds
        // of high contrast, which one variant covers.
        let mut rules = Vec::new();
        self.collect(&document, Variant::All, &mut rules);
        if let Some(light) = &light {
            self.collect(light, Variant::Light, &mut rules);
        }
        if let Some(high_contrast) = &high_contrast {
            self.collect(high_contrast, Variant::HighContrast, &mut rules);
        }
        if !self.theme.has_file_icons && !self.theme.has_folder_icons {
            return self.theme;
        }
        // Icon ids that have no definition, or one that draws nothing, make no CSS rule.
        let mut icon_of = vec![None; self.ids.len()];
        let mut css_order = Vec::new();
        for (index, id) in self.ids.iter().enumerate() {
            let Some(JsonValue::Object(definition)) = definitions.get(id) else {
                continue;
            };
            if let Some(image) = self.image(definition) {
                icon_of[index] = Some(self.theme.icons.len());
                self.theme.icons.push(image);
                css_order.push(index);
            }
        }
        // The rules are written in the order JavaScript goes through the keys of an object:
        // keys that are array indices first, by value, then the others as they were added.
        css_order.sort_by_key(|&index| match array_index(&self.ids[index]) {
            Some(value) => (0, value, 0),
            None => (1, 0, index),
        });
        self.theme.order = vec![0; self.theme.icons.len()];
        for (position, &index) in css_order.iter().enumerate() {
            if let Some(icon) = icon_of[index] {
                self.theme.order[icon] = position;
            }
        }
        for (selector, variant, id) in rules {
            let Some(icon) = icon_of[id] else { continue };
            let (list, parent, specificity, expanded) = self.theme.rules(&selector);
            let bonus = u32::from(variant != Variant::All);
            list.push(Rule {
                variant,
                parent,
                expanded,
                specificity: specificity + bonus,
                icon,
            });
        }
        self.theme
    }

    /// `collectSelectors`: the selectors of one section, in the order VS Code makes them.
    fn collect(
        &mut self,
        section: &JsonObject,
        variant: Variant,
        out: &mut Vec<(Selector, Variant, usize)>,
    ) {
        let mut add = |builder: &mut Builder, selector: Selector, id: &str| {
            if id.is_empty() {
                return;
            }
            let index = *builder.by_id.entry(id.to_owned()).or_insert_with(|| {
                builder.ids.push(id.to_owned());
                builder.ids.len() - 1
            });
            out.push((selector, variant, index));
        };
        let string = |name: &str| section.get_string(name).map(Cow::to_string);
        let folder = string("folder");
        let folder_expanded = string("folderExpanded");
        if let Some(id) = &folder {
            add(self, Selector::Folder { expanded: false }, id);
            self.theme.has_folder_icons = true;
        }
        if let Some(id) = &folder_expanded {
            add(self, Selector::Folder { expanded: true }, id);
            self.theme.has_folder_icons = true;
        }
        if let Some(id) = string("rootFolder").or_else(|| folder.clone()) {
            add(self, Selector::RootFolder { expanded: false }, &id);
            self.theme.has_folder_icons = true;
        }
        if let Some(id) = string("rootFolderExpanded").or_else(|| folder_expanded.clone()) {
            add(self, Selector::RootFolder { expanded: true }, &id);
            self.theme.has_folder_icons = true;
        }
        if let Some(id) = string("file") {
            add(self, Selector::File, &id);
            self.theme.has_file_icons = true;
        }
        for (name, expanded) in [("folderNames", false), ("folderNamesExpanded", true)] {
            for (key, id) in entries(section, name) {
                let key = key.to_lowercase();
                add(self, Selector::FolderName { key, expanded }, &id);
                self.theme.has_folder_icons = true;
            }
        }
        for (name, expanded) in [
            ("rootFolderNames", false),
            ("rootFolderNamesExpanded", true),
        ] {
            for (key, id) in entries(section, name) {
                let key = key.to_lowercase();
                add(self, Selector::RootFolderName { key, expanded }, &id);
                self.theme.has_folder_icons = true;
            }
        }
        let mut languages = entries(section, "languageIds");
        if !languages.iter().any(|(key, _)| key == "jsonc")
            && let Some((_, id)) = languages.iter().find(|(key, _)| key == "json")
        {
            languages.push(("jsonc".into(), id.clone()));
        }
        for (key, id) in languages {
            add(self, Selector::Language(key), &id);
            self.theme.has_file_icons = true;
            self.has_specific_file_icons = true;
        }
        for (key, id) in entries(section, "fileExtensions") {
            add(self, Selector::Extension(key.to_lowercase()), &id);
            self.theme.has_file_icons = true;
            self.has_specific_file_icons = true;
        }
        for (key, id) in entries(section, "fileNames") {
            add(self, Selector::FileName(key.to_lowercase()), &id);
            self.theme.has_file_icons = true;
            self.has_specific_file_icons = true;
        }
    }

    /// What a definition draws: `iconPath`, else `iconMaskPath` (drawn as it is, without the
    /// text color), else a font character. `None` when it draws nothing.
    fn image(&self, definition: &JsonObject) -> Option<IconImage> {
        let path = definition
            .get_string("iconPath")
            .or_else(|| definition.get_string("iconMaskPath"))
            .filter(|path| !path.is_empty());
        if let Some(path) = path {
            return Some(IconImage::File(join(&self.path, path)));
        }
        let character = definition.get_string("fontCharacter").map(Cow::to_string);
        let color = definition
            .get_string("fontColor")
            .and_then(|color| Color::parse(color));
        if character.is_none() && color.is_none() {
            return None;
        }
        Some(IconImage::Font {
            character: character.unwrap_or_default(),
            color,
        })
    }
}

/// The selector of `fileIconThemeData.ts` that each kind of association makes, with its key.
enum Selector {
    File,
    Folder { expanded: bool },
    RootFolder { expanded: bool },
    FolderName { key: String, expanded: bool },
    RootFolderName { key: String, expanded: bool },
    Language(String),
    Extension(String),
    FileName(String),
}

/// The string values of an object of associations, in order.
fn entries(section: &JsonObject, name: &str) -> Vec<(String, String)> {
    let Some(object) = section.get_object(name) else {
        return Vec::new();
    };
    object
        .clone()
        .into_iter()
        .filter_map(|(key, value)| match value {
            JsonValue::String(id) => Some((key.into_owned(), id.into_owned())),
            _ => None,
        })
        .collect()
}

/// The value of a key JavaScript keeps as an array index: digits without a leading zero.
fn array_index(key: &str) -> Option<u32> {
    let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty());
    if canonical && key.bytes().all(|b| b.is_ascii_digit()) {
        key.parse().ok().filter(|&value| value < u32::MAX)
    } else {
        None
    }
}
