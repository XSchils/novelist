//! The shortcuts F1 shows. Written by hand: a new shortcut needs a line here.

/// Width of a column's shortcuts, in DIPs; what they do starts after it.
pub const KEYS: f32 = 200.0;
/// Width of a whole column.
pub const COLUMN: f32 = 420.0;

/// A heading over its shortcuts and what each does.
pub type Group = (&'static str, &'static [(&'static str, &'static str)]);

/// The guide's two columns of groups.
pub const GUIDE: [&[Group]; 2] = [
    &[
        (
            "Writing",
            &[
                ("Ctrl+B / Ctrl+I", "bold / italic"),
                ("Ctrl+Shift+D", "scene break"),
                ("Ctrl+Z / Ctrl+Y", "undo / redo"),
                ("Ctrl+X / C / V", "cut / copy / paste"),
                ("Ctrl+Shift+C", "copy whole chapter"),
                ("Ctrl+Bksp / Del", "delete a word"),
            ],
        ),
        (
            "Moving",
            &[
                ("Ctrl+Left / Right", "by word"),
                ("Home / End", "line start / end"),
                ("Ctrl+Home / End", "chapter start / end"),
                ("PgUp / PgDn", "by screen"),
                ("Shift + any move", "select"),
                ("Ctrl+A", "select all"),
            ],
        ),
    ],
    &[
        (
            "Chapter list",
            &[
                ("Ctrl+O", "open / close"),
                ("type", "filter"),
                ("Enter", "open chapter or book"),
                ("Ctrl+N", "new chapter"),
                ("Ctrl+Shift+N", "new book"),
                ("F2", "rename chapter"),
                ("Ctrl+Up / Down", "move chapter"),
                ("Delete", "delete chapter"),
            ],
        ),
        ("App", &[("F1", "this guide"), ("Ctrl+1 to 4", "page colour"), ("Alt+F4", "close")]),
    ],
];

/// How many lines a column takes: each group's heading and shortcuts, with a
/// blank line between groups.
pub fn lines(column: &[Group]) -> usize {
    column.iter().map(|(_, keys)| keys.len() + 2).sum::<usize>() - 1
}
