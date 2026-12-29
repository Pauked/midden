//! Every keyboard shortcut, in one table that the Keyboard Shortcuts
//! window also shows.

use eframe::egui::{Key, KeyboardShortcut, Modifiers, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    SelectNext,
    SelectPrevious,
    AddNext,
    AddPrevious,
    Left,
    Right,
    OpenSelected,
    Up,
    Top,
    Back,
    Forward,
    Refresh,
    /// Stops a scan or refresh.
    Stop,
    Reveal,
    GoToFolder,
    ChooseFolder,
    ShowDrives,
    Find,
    /// Shows nothing on the map but what was found.
    OnlyFound,
    ToggleList,
    ToggleBiggest,
    ToggleWholeDisk,
    NextColours,
    CopyPath,
    OpenFile,
    OpenFileWith,
    QuickLook,
    Trash,
    Settings,
    /// Every scan there has been.
    ScanHistory,
    ToggleFavourite,
    /// Counting from 0.
    OpenFavourite(usize),
    About,
    Shortcuts,
    Help,
    ShowLog,
    FullScreen,
    Minimise,
    CloseWindow,
}

impl Command {
    fn is_for_window(self) -> bool {
        matches!(self, Self::FullScreen | Self::Minimise | Self::CloseWindow)
    }
}

/// The shortcuts that are shown together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    GettingAround,
    Files,
    /// What to show, and the window itself.
    Window,
}

impl Group {
    pub const ALL: [Self; 3] = [Self::GettingAround, Self::Files, Self::Window];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::GettingAround => "Getting around",
            Self::Files => "Files and folders",
            Self::Window => "What is shown",
        }
    }

    fn has(self, command: Command) -> bool {
        let group = match command {
            Command::AddNext
            | Command::AddPrevious
            | Command::Refresh
            | Command::Stop
            | Command::Reveal
            | Command::QuickLook
            | Command::CopyPath
            | Command::OpenFile
            | Command::OpenFileWith
            | Command::Trash
            | Command::ToggleFavourite => Self::Files,
            Command::ToggleList
            | Command::ToggleBiggest
            | Command::OnlyFound
            | Command::ToggleWholeDisk
            | Command::NextColours
            | Command::Settings
            | Command::ScanHistory
            | Command::About
            | Command::Shortcuts
            | Command::Help
            | Command::ShowLog
            | Command::FullScreen
            | Command::Minimise
            | Command::CloseWindow => Self::Window,
            _ => Self::GettingAround,
        };
        self == group
    }
}

/// Which shortcuts to listen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listen {
    All,
    /// A button has been reached with Tab, so Return and Space press it.
    WithArrows,
    /// Plain keys belong to something else, such as a text box.
    WithCommand,
    /// The same in the search box, except those that go down into the list. Nor
    /// Command-Delete, which clears the text.
    Searching,
    /// Something is in front of everything else.
    ForWindow,
}

struct Binding {
    command: Command,
    keys: &'static [KeyboardShortcut],
    does: &'static str,
}

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const COMMAND: Modifiers = Modifiers::COMMAND;
const SHIFT_COMMAND: Modifiers = COMMAND.plus(Modifiers::SHIFT);
const OPTION_COMMAND: Modifiers = COMMAND.plus(Modifiers::ALT);
const CONTROL_COMMAND: Modifiers = COMMAND.plus(Modifiers::MAC_CMD).plus(Modifiers::CTRL);

const fn key(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(modifiers, key)
}

/// The same keys as the Finder where it has them.
const BINDINGS: &[Binding] = &[
    Binding {
        command: Command::SelectNext,
        keys: &[key(NONE, Key::ArrowDown)],
        does: "Select the next item in the list",
    },
    Binding {
        command: Command::SelectPrevious,
        keys: &[key(NONE, Key::ArrowUp)],
        does: "Select the previous item",
    },
    Binding {
        command: Command::AddNext,
        keys: &[key(SHIFT, Key::ArrowDown)],
        does: "Select the next item as well",
    },
    Binding {
        command: Command::AddPrevious,
        keys: &[key(SHIFT, Key::ArrowUp)],
        does: "Select the previous item as well",
    },
    Binding {
        command: Command::Right,
        keys: &[key(NONE, Key::ArrowRight)],
        does: "Open the selected folder",
    },
    Binding {
        command: Command::Left,
        keys: &[key(NONE, Key::ArrowLeft)],
        does: "Go up a folder",
    },
    Binding {
        command: Command::OpenSelected,
        keys: &[key(NONE, Key::Enter), key(COMMAND, Key::ArrowDown)],
        does: "The same, or go to a big file's folder",
    },
    Binding {
        command: Command::Up,
        keys: &[
            key(NONE, Key::Escape),
            key(NONE, Key::Backspace),
            key(COMMAND, Key::ArrowUp),
        ],
        does: "Go up a folder",
    },
    Binding {
        command: Command::Top,
        keys: &[key(SHIFT_COMMAND, Key::ArrowUp)],
        does: "Go to the top of the scan",
    },
    Binding {
        command: Command::Back,
        keys: &[key(COMMAND, Key::OpenBracket)],
        does: "Go back, or swipe right with two fingers",
    },
    Binding {
        command: Command::Forward,
        keys: &[key(COMMAND, Key::CloseBracket)],
        does: "Go forward, or swipe left with two fingers",
    },
    Binding {
        command: Command::Refresh,
        keys: &[key(COMMAND, Key::R)],
        does: "Scan again",
    },
    Binding {
        command: Command::Stop,
        keys: &[key(COMMAND, Key::Period)],
        does: "Stop scanning",
    },
    Binding {
        command: Command::Reveal,
        keys: &[key(SHIFT_COMMAND, Key::R)],
        does: "Show it in the Finder",
    },
    Binding {
        command: Command::QuickLook,
        keys: &[key(NONE, Key::Space), key(COMMAND, Key::Y)],
        does: "Look at it without opening it",
    },
    Binding {
        command: Command::CopyPath,
        keys: &[key(OPTION_COMMAND, Key::C)],
        does: "Copy its path",
    },
    Binding {
        command: Command::Trash,
        keys: &[key(COMMAND, Key::Backspace)],
        does: "Move it to the Trash, after asking",
    },
    Binding {
        command: Command::GoToFolder,
        keys: &[key(SHIFT_COMMAND, Key::G)],
        does: "Go to a folder by name",
    },
    Binding {
        command: Command::Find,
        keys: &[key(COMMAND, Key::F)],
        does: "Find by name, in the folder on show",
    },
    Binding {
        command: Command::ChooseFolder,
        keys: &[key(SHIFT_COMMAND, Key::O)],
        does: "Choose a folder",
    },
    Binding {
        command: Command::ShowDrives,
        keys: &[key(COMMAND, Key::O), key(SHIFT_COMMAND, Key::C)],
        does: "Show the drives and favourites",
    },
    Binding {
        command: Command::ToggleFavourite,
        keys: &[key(COMMAND, Key::D)],
        does: "Add or remove a favourite",
    },
    Binding {
        command: Command::ToggleList,
        keys: &[key(COMMAND, Key::L)],
        does: "Show or hide the list",
    },
    Binding {
        command: Command::ToggleBiggest,
        keys: &[key(COMMAND, Key::B)],
        does: "List the biggest files, or the folder",
    },
    Binding {
        command: Command::OnlyFound,
        keys: &[key(SHIFT_COMMAND, Key::F)],
        does: "Show only what is found, or everything",
    },
    Binding {
        command: Command::ToggleWholeDisk,
        keys: &[key(COMMAND, Key::E)],
        does: "Show or hide free space",
    },
    Binding {
        command: Command::NextColours,
        keys: &[key(COMMAND, Key::J)],
        does: "Colour by level, size or kind",
    },
    Binding {
        command: Command::Settings,
        keys: &[key(COMMAND, Key::Comma)],
        does: "Show the settings",
    },
    Binding {
        command: Command::ScanHistory,
        keys: &[key(SHIFT_COMMAND, Key::Y)],
        does: "Show every scan so far",
    },
    Binding {
        command: Command::Shortcuts,
        keys: &[key(NONE, Key::Questionmark), key(COMMAND, Key::Slash)],
        does: "Show this window",
    },
    Binding {
        command: Command::Help,
        keys: &[key(NONE, Key::F1)],
        does: "Show the help",
    },
    Binding {
        command: Command::FullScreen,
        keys: &[key(CONTROL_COMMAND, Key::F)],
        does: "Fill the screen, or stop",
    },
    Binding {
        command: Command::Minimise,
        keys: &[key(COMMAND, Key::M)],
        does: "Minimise the window",
    },
    Binding {
        command: Command::CloseWindow,
        keys: &[key(COMMAND, Key::W)],
        does: "Close the window",
    },
];

const FAVOURITES: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

/// The command whose keys were just pressed.
pub fn pressed(ui: &Ui, listen: Listen) -> Option<Command> {
    let bound = BINDINGS
        .iter()
        .flat_map(|binding| binding.keys.iter().map(|&keys| (keys, binding.command)));
    let favourites = FAVOURITES.iter().enumerate();
    let favourites =
        favourites.map(|(index, &number)| (key(COMMAND, number), Command::OpenFavourite(index)));
    let mut all: Vec<(KeyboardShortcut, Command)> = bound
        .chain(favourites)
        .filter(|(keys, command)| match listen {
            Listen::ForWindow => command.is_for_window(),
            // Its key types nothing.
            _ if *command == Command::Help => true,
            Listen::All => true,
            Listen::WithArrows => keys.modifiers.command || is_arrow(keys.logical_key),
            Listen::WithCommand => keys.modifiers.command,
            Listen::Searching => match command {
                Command::Trash => false,
                Command::SelectNext | Command::OpenSelected => true,
                _ => keys.modifiers.command,
            },
        })
        .collect();
    // Those with more keys held first, as the same keys without them would match as well.
    all.sort_by_key(|(keys, _)| {
        let held = keys.modifiers;
        !(held.shift || held.alt || held.ctrl)
    });
    ui.input_mut(|input| {
        let mut all = all.iter();
        all.find(|(keys, _)| input.consume_shortcut(keys))
            .map(|&(_, command)| command)
    })
}

fn is_arrow(key: Key) -> bool {
    matches!(
        key,
        Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
    )
}

/// Getting around with keys that aren't one command each.
const OTHERS: [(&str, &str); 2] = [
    ("Command-1 to 9", "Open a favourite"),
    ("Arrows, with no list", "Go from block to block on the map"),
];

/// The keys and what they do, for reading.
pub fn help(group: Group) -> impl Iterator<Item = (String, &'static str)> {
    let bindings = BINDINGS.iter();
    let bound = bindings.filter(move |binding| group.has(binding.command));
    let bound = bound.map(|binding| {
        let keys: Vec<String> = binding.keys.iter().map(name).collect();
        (keys.join("  "), binding.does)
    });
    let others = match group {
        Group::GettingAround => &OTHERS[..],
        _ => &[],
    };
    bound.chain(others.iter().map(|&(keys, does)| (keys.to_owned(), does)))
}

/// The first of a command's keys, for reading.
#[must_use]
pub fn first(command: Command) -> Option<String> {
    let binding = BINDINGS.iter().find(|binding| binding.command == command)?;
    binding.keys.first().map(name)
}

/// A command's keys as a menu wants them, like `Shift+Command+G`. A menu can
/// only have keys held with Command.
#[must_use]
pub fn for_menu(command: Command) -> Option<String> {
    let binding = BINDINGS.iter().find(|binding| binding.command == command)?;
    let keys = binding.keys.iter().find(|keys| keys.modifiers.command)?;
    // To a menu, Delete is the key that deletes forwards.
    Some(name(keys).replace('-', "+").replace("Delete", "Backspace"))
}

/// In words, because the font has no symbols for them.
fn name(keys: &KeyboardShortcut) -> String {
    let Modifiers {
        alt,
        ctrl,
        shift,
        command,
        ..
    } = keys.modifiers;
    let held = [
        (ctrl, "Control-"),
        (alt, "Option-"),
        (shift, "Shift-"),
        (command, "Command-"),
    ];
    let held: String = held
        .iter()
        .filter_map(|&(is_held, name)| is_held.then_some(name))
        .collect();
    let key = match keys.logical_key {
        Key::Enter => "Return",
        Key::Backspace => "Delete",
        key @ (Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight) => key.name(),
        key => key.symbol_or_name(),
    };
    format!("{held}{key}")
}
