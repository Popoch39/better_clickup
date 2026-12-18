//! The icons embedded in the binary.

use std::borrow::Cow;

use gpui_kit::assets::{Assets, IconNamed, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

// The default set of gpui-kit has no lock, which marks a private Space, no list, which stands for
// a List, no grid, the Spaces entry of the rail, no door, which signs out, and no person, which
// marks a Task assigned to nobody, no paperclip, which counts the Attachments of a Task, and no
// crossed-out image, for a cover that cannot be read, no funnel, which filters the List view, and
// no corner arrow, which counts the Subtasks of its rows, nor the icons of the types of the files
// attached to a Task, but for a plain file and a document, and none of the circled plus, the
// pencil, the link, the archive box and the bin of the quick actions of a card. Nor has it the
// icons of the properties of a Task (its Status, assignees, priority, estimate, Sprint points,
// time tracked and left, and tags), the chevrons that hide its empty fields, the ticked box of a
// checkbox field and the board mark, nor the house of the Home entry of the rail. It has the
// chevrons of a Space row and the folder.
icon_assets!(
    ExtraIcons,
    [
        Lock,
        List,
        LayoutGrid,
        LogOut,
        User,
        Paperclip,
        ImageOff,
        KeyRound,
        ArrowUpRight,
        Funnel,
        CornerDownRight,
        FileImage,
        FileSpreadsheet,
        FileArchive,
        FileVideoCamera,
        FileMusic,
        FileCode,
        CirclePlus,
        Pencil,
        Link,
        Archive,
        CircleDot,
        Users,
        Flag,
        Hourglass,
        Gauge,
        Timer,
        Clock,
        Tag,
        ChevronsDownUp,
        SquareCheck,
        SquareKanban,
        Trash,
        House
    ]
);

/// The two strokes of the ClickUp mark, drawn in their gradients as images: the chevron on top,
/// which lifts under the pointer, and the smile under it.
pub const CLICKUP_MARK_TOP: &str = "images/app/clickup-mark-top.svg";
pub const CLICKUP_MARK_BOTTOM: &str = "images/app/clickup-mark-bottom.svg";

/// The layers of the Lightstack, the mark of the app, drawn as SVGs in one ink each so that each
/// rises on its own: its four capsules from left to right, then where each crosses the next. Every
/// layer is drawn over the whole frame of the mark, 85 by 104 units, with an empty margin of 8 units
/// around it.
pub const LIGHTSTACK_CAPSULES: [&str; 4] = [
    "icons/app/lightstack-capsule-0.svg",
    "icons/app/lightstack-capsule-1.svg",
    "icons/app/lightstack-capsule-2.svg",
    "icons/app/lightstack-capsule-3.svg",
];
pub const LIGHTSTACK_CROSSINGS: [&str; 3] = [
    "icons/app/lightstack-crossing-0.svg",
    "icons/app/lightstack-crossing-1.svg",
    "icons/app/lightstack-crossing-2.svg",
];

/// The band of light of a shimmer, clear at its edges and solid at its centre, drawn as an SVG so
/// that the window moves it on its own.
pub const SHIMMER_BAND: &str = "icons/app/shimmer-band.svg";

/// The bar of a toast, solid, as wide as 64 times its height: drawn as an SVG so that the window
/// slides it on its own as the toast's time runs out. Its height follows its width; the track it
/// slides in cuts it to the thickness of the bar.
pub const PROGRESS_BAR: &str = "icons/app/progress-bar.svg";

/// The icon of the app, which the window takes on X11.
pub const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/app-icon.png");

/// The pictures embedded in the binary, by their asset path.
const IMAGES: [(&str, &[u8]); 11] = [
    (
        CLICKUP_MARK_TOP,
        include_bytes!("../../assets/icons/clickup-mark-top.svg"),
    ),
    (
        CLICKUP_MARK_BOTTOM,
        include_bytes!("../../assets/icons/clickup-mark-bottom.svg"),
    ),
    (
        LIGHTSTACK_CAPSULES[0],
        include_bytes!("../../assets/icons/lightstack-capsule-0.svg"),
    ),
    (
        LIGHTSTACK_CAPSULES[1],
        include_bytes!("../../assets/icons/lightstack-capsule-1.svg"),
    ),
    (
        LIGHTSTACK_CAPSULES[2],
        include_bytes!("../../assets/icons/lightstack-capsule-2.svg"),
    ),
    (
        LIGHTSTACK_CAPSULES[3],
        include_bytes!("../../assets/icons/lightstack-capsule-3.svg"),
    ),
    (
        LIGHTSTACK_CROSSINGS[0],
        include_bytes!("../../assets/icons/lightstack-crossing-0.svg"),
    ),
    (
        LIGHTSTACK_CROSSINGS[1],
        include_bytes!("../../assets/icons/lightstack-crossing-1.svg"),
    ),
    (
        LIGHTSTACK_CROSSINGS[2],
        include_bytes!("../../assets/icons/lightstack-crossing-2.svg"),
    ),
    (
        SHIMMER_BAND,
        include_bytes!("../../assets/icons/shimmer-band.svg"),
    ),
    (
        PROGRESS_BAR,
        include_bytes!("../../assets/icons/progress-bar.svg"),
    ),
];

/// The icons of the views of a List, drawn for this application as the design draws them: no
/// Lucide icon matches its Board view.
#[derive(Clone, Copy)]
pub enum ViewIcon {
    List,
    Board,
    Calendar,
}

impl ViewIcon {
    const ALL: [Self; 3] = [Self::List, Self::Board, Self::Calendar];

    fn asset_path(self) -> &'static str {
        match self {
            Self::List => "icons/app/view-list.svg",
            Self::Board => "icons/app/view-board.svg",
            Self::Calendar => "icons/app/view-calendar.svg",
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Self::List => include_bytes!("../../assets/icons/view-list.svg"),
            Self::Board => include_bytes!("../../assets/icons/view-board.svg"),
            Self::Calendar => include_bytes!("../../assets/icons/view-calendar.svg"),
        }
    }
}

impl IconNamed for ViewIcon {
    fn path(self) -> SharedString {
        self.asset_path().into()
    }
}

/// The flag of the priority of a Task, as the design draws it: hollow for the calm priorities,
/// filled for the pressing ones. Lucide's flag has another shape and no filled form.
#[derive(Clone, Copy)]
pub enum PriorityFlag {
    Hollow,
    Filled,
}

impl PriorityFlag {
    const ALL: [Self; 2] = [Self::Hollow, Self::Filled];

    fn asset_path(self) -> &'static str {
        match self {
            Self::Hollow => "icons/app/priority-flag.svg",
            Self::Filled => "icons/app/priority-flag-filled.svg",
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Hollow => include_bytes!("../../assets/icons/priority-flag.svg"),
            Self::Filled => include_bytes!("../../assets/icons/priority-flag-filled.svg"),
        }
    }
}

impl IconNamed for PriorityFlag {
    fn path(self) -> SharedString {
        self.asset_path().into()
    }
}

/// The icons gpui-kit components draw, plus the few more this application uses.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(icon) = ViewIcon::ALL.iter().find(|icon| icon.asset_path() == path) {
            return Ok(Some(Cow::Borrowed(icon.bytes())));
        }
        if let Some(flag) = PriorityFlag::ALL
            .iter()
            .find(|flag| flag.asset_path() == path)
        {
            return Ok(Some(Cow::Borrowed(flag.bytes())));
        }
        if let Some((_, bytes)) = IMAGES.iter().find(|(image, _)| *image == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        let own = ViewIcon::ALL
            .map(ViewIcon::asset_path)
            .into_iter()
            .chain(PriorityFlag::ALL.map(PriorityFlag::asset_path))
            .chain(IMAGES.map(|(image, _)| image));
        paths.extend(own.filter(|own| own.starts_with(path)).map(Into::into));
        Ok(paths)
    }
}
