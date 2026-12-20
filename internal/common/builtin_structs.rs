// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-4.0

//! This module contains all builtin structures exposed in the .slint language.

/// Maps the optional `$(= $field_default:expr)?` capture of a
/// [`for_each_builtin_structs!`](crate::for_each_builtin_structs) consumer to an `Option`
/// of the default's `stringify!`-ed tokens:
/// `builtin_struct_field_default_tokens!($($field_default)?)`.
/// Note that raw tokens stringify with spaces, such as `- 1.0` or `SortOrder :: Unsorted`.
#[macro_export]
macro_rules! builtin_struct_field_default_tokens {
    () => {
        None
    };
    ($field_default:expr) => {
        Some(stringify!($field_default))
    };
}

/// Call a macro with every builtin structures exposed in the .slint language
///
/// Each struct is declared with `pub struct` if it should be re-exported in a public
/// language-binding module (e.g. `slint::language` in the Rust crate), or plain `struct`
/// to stay private. Consumers can dispatch on `$vis:vis`.
///
/// A field can declare a default value with `= expression` after its type.
/// The expression is limited to number literals, bool literals, and enum values,
/// because the consumers translate it to every target language: Rust and C++ use
/// the expression verbatim, the other consumers apply their own minimal translation
/// (see [`builtin_struct_field_default_tokens!`](crate::builtin_struct_field_default_tokens))
/// and fail their build on anything outside the supported subset.
/// Fields without a default value default to the zero value of their type.
/// The consumers that generate documentation render the declared value themselves,
/// so don't mention it in the field's doc comment.
///
/// A struct or a field can have a `#[since("x.y")]` attribute with the Slint release that added it.
/// A consumer that puts the attributes back on a real struct derives `i_slint_core_macros::BuiltinSince`.
///
/// ## Example
/// ```rust
/// macro_rules! print_builtin_structs {
///     ($(
///         $(#[$struct_attr:meta])*
///         $vis:vis struct $Name:ident {
///             $( $(#[$field_attr:meta])* $field:ident : $field_type:ty $(= $field_default:tt)?, )*
///         }
///     )*) => {
///         $(println!("{} ({}) => [{}]", stringify!($Name), stringify!($vis), stringify!($($field),*));)*
///     };
/// }
/// i_slint_common::for_each_builtin_structs!(print_builtin_structs);
/// ```
#[macro_export]
macro_rules! for_each_builtin_structs {
    ($macro:ident) => {
        $macro! {
            /// The `KeyboardModifiers` struct provides booleans to indicate possible modifier keys on a keyboard, such as Shift, Control, etc.
            /// It is provided as part of `KeyEvent`'s `modifiers` field.
            ///
            /// Keyboard shortcuts on Apple platforms typically use the Command key (⌘), such as Command+C for "Copy". On other platforms
            /// the same shortcut is typically represented using Control+C. To make it easier to develop cross-platform applications, on macOS,
            /// Slint maps the Command key to the control modifier, and the Control key to the meta modifier.
            ///
            /// On Windows, the Windows key is mapped to the meta modifier.
            #[non_exhaustive]
            #[derive(Copy, Eq)]
            pub struct KeyboardModifiers {
                /// Indicates the Alt key on a keyboard.
                alt: bool,
                /// Indicates the Control key on a keyboard, except on macOS, where it is the Command key (⌘).
                control: bool,
                /// Indicates the Shift key on a keyboard.
                shift: bool,
                /// Indicates the Control key on macos, and the Windows key on Windows.
                meta: bool,
            }

            /// Represents a Pointer event sent by the windowing system.
            /// This structure is passed to the `pointer-event` callback of the `TouchArea` element.
            #[non_exhaustive]
            pub struct PointerEvent {
                /// The button that was pressed or released
                button: PointerEventButton,
                /// The kind of the event
                kind: PointerEventKind,
                /// The keyboard modifiers pressed during the event
                #[since("1.2")]
                modifiers: KeyboardModifiers,
                /// The unique ID of the touch point, indicating the finger ID. 0 means it's not a touch event (e.g., mouse).
                #[since("1.17")]
                touch_finger_id: i32,
            }

            /// Represents a Pointer scroll (or wheel) event sent by the windowing system.
            /// This structure is passed to the `scroll-event` callback of the `TouchArea` element.
            #[non_exhaustive]
            #[since("1.3")]
            pub struct PointerScrollEvent {
                /// The amount of pixel in the horizontal direction
                delta_x: Coord,
                /// The amount of pixel in the vertical direction
                delta_y: Coord,
                /// The keyboard modifiers pressed during the event
                modifiers: KeyboardModifiers,
            }

            /// This structure is generated and passed to the key press and release callbacks of the `FocusScope` element.
            #[non_exhaustive]
            pub struct KeyEvent {
                /// The unicode representation of the key pressed.
                text: SharedString,
                /// The keyboard modifiers active at the time of the key press event.
                modifiers: KeyboardModifiers,
                /// This field is set to true for key press events that are repeated,
                /// i.e. the key is held down. It's always false for key release events.
                #[since("1.4")]
                repeat: bool,
            }

            /// This structure is passed to the callbacks of the `DropArea` element
            #[non_exhaustive]
            #[since("1.17")]
            pub struct DropEvent {
                /// The payload set on the source `DragArea`.
                data: DataTransfer,

                /// The cursor position in the `DropArea`'s local coordinates.
                position: LogicalPosition,

                /// The action negotiated from current modifier state, clamped to the allowed set;
                /// when no modifier is pressed, the first allowed of move, copy, link.
                /// Updated on every `DragMove`. The target's `can-drop` callback can return this
                /// to honor the user's modifier choice, or override with any other allowed action.
                proposed_action: DragAction,
            }

            /// Represents an item in a StandardListView and a StandardTableView.
            #[non_exhaustive]
            pub struct StandardListViewItem {
                /// The text content of the item
                text: SharedString,
            }

            /// This is used to define the column and the column header of a TableView
            #[non_exhaustive]
            pub struct TableColumn {
                /// The title of the column header
                title: SharedString,
                /// The minimum column width (logical length)
                min_width: Coord,
                /// The horizontal column stretch
                horizontal_stretch: f32,
                /// Sorts the column
                sort_order: SortOrder,
                /// the actual width of the column (logical length)
                width: Coord,
            }

            /// A structure to hold metrics of a font for a specified pixel size.
            #[since("1.9")]
            struct FontMetrics {
                /// The distance between the baseline and the top of the tallest glyph in the font.
                ascent: Coord,
                /// The distance between the baseline and the bottom of the tallest glyph in the font.
                /// This is usually negative.
                descent: Coord,
                /// The distance between the baseline and the horizontal midpoint of the tallest glyph in the font,
                /// or zero if not specified by the font.
                x_height: Coord,
                /// The distance between the baseline and the top of a regular upper-case glyph in the font,
                /// or zero if not specified by the font.
                cap_height: Coord,
            }

            /// A single OpenType font variation axis setting: the four-byte axis
            /// `tag` (e.g. `"wght"`, `"wdth"`, `"opsz"`) and its value in user-space
            /// font design units.
            pub struct FontVariation {
                /// The four-byte axis tag, e.g. `"wght"`. Must be exactly 4 characters,
                /// which is enforced at compile time.
                tag: SharedString,
                /// The axis value in the font's user coordinate space.
                value: f32,
            }

            /// This structure holds the hints that a `TextInput` gives to the platform's input method
            /// (e.g. a soft keyboard) about the expected input.
            /// The input method may take these hints into account, but might also ignore them.
            #[non_exhaustive]
            #[since("1.18")]
            pub struct InputMethodHints {
                /// The auto-capitalization behavior that the input method should apply.
                capitalization: CapitalizationMode = (CapitalizationMode::Sentences),
                /// Hint that the input method may automatically correct spelling mistakes as the user types.
                auto_correct: bool = true,
                /// Hint that the input method may offer auto-completion suggestions for the entered text.
                auto_complete: bool = true,
            }

            /// An item in the menu of a menu bar or context menu
            struct MenuEntry {
                /// The text of the menu entry
                title: SharedString,
                /// the icon associated with the menu entry
                icon: Image,
                /// an opaque id that can be used to identify the menu entry
                id: SharedString,
                // keys: KeySequence,
                /// whether the menu entry is enabled
                enabled: bool,
                /// whether the menu entry is checkable
                checkable: bool,
                /// whether the menu entry is checked
                checked: bool,
                /// Sub menu
                has_sub_menu: bool,
                /// The menu entry is a separator
                is_separator: bool,
                /// The shortcut keys
                shortcut: Keys,
                /// The platform role of the menu entry
                role: MenuItemRole,
            }

            /// The amount and quality of rounding around a single vertex of a `shape`.
            /// `radius` is the radius of the circle which forms the basis of the
            /// rounding for the vertex; `smoothing` is the amount by which the curve is
            /// extended from the circular arc around the corner to the edge between
            /// vertices (0 is a purely circular curve, 1 maximizes the flanking
            /// curves). Mirrors androidx.graphics.shapes' `CornerRounding` and is
            /// used by the `Shapes.*` constructor functions.
            #[non_exhaustive]
            #[derive(Copy)]
            pub struct CornerRounding {
                /// The radius of the circle that defines the inner rounding arc of
                /// the corner. A value of 0 means the corner is sharp.
                radius: f32,
                /// The amount by which the arc is smoothed, in the 0 to 1 range.
                smoothing: f32,
            }

            /// A structure representing the four edges of an axis-aligned rectangle
            #[since("1.15")]
            struct Edges {
                /// The left edge value
                left: Coord,
                /// The top edge value
                top: Coord,
                /// The right edge value
                right: Coord,
                /// The bottom edge value
                bottom: Coord,
            }

            /// The color roles of a Material Design color scheme, generated at run time by
            /// `MaterialColors.color-scheme()`. The fields are the Material Design 3 color roles.
            pub struct MaterialColorScheme {
                /// The primary color
                primary: Color,
                /// The color used to tint elevated surfaces
                surface_tint: Color,
                /// Content color on `primary`
                on_primary: Color,
                /// A container color tinted by the primary color
                primary_container: Color,
                /// Content color on `primary-container`
                on_primary_container: Color,
                /// The secondary color
                secondary: Color,
                /// Content color on `secondary`
                on_secondary: Color,
                /// A container color tinted by the secondary color
                secondary_container: Color,
                /// Content color on `secondary-container`
                on_secondary_container: Color,
                /// The tertiary color
                tertiary: Color,
                /// Content color on `tertiary`
                on_tertiary: Color,
                /// A container color tinted by the tertiary color
                tertiary_container: Color,
                /// Content color on `tertiary-container`
                on_tertiary_container: Color,
                /// The error color
                error: Color,
                /// Content color on `error`
                on_error: Color,
                /// The error container color
                error_container: Color,
                /// Content color on `error-container`
                on_error_container: Color,
                /// The background color
                background: Color,
                /// Content color on `background`
                on_background: Color,
                /// The surface color
                surface: Color,
                /// Content color on `surface`
                on_surface: Color,
                /// A surface variant color
                surface_variant: Color,
                /// Content color on `surface-variant`
                on_surface_variant: Color,
                /// The outline color
                outline: Color,
                /// A subtler outline color
                outline_variant: Color,
                /// The shadow color
                shadow: Color,
                /// The scrim color
                scrim: Color,
                /// The inverse surface color
                inverse_surface: Color,
                /// Content color on `inverse-surface`
                inverse_on_surface: Color,
                /// The inverse primary color
                inverse_primary: Color,
                /// The fixed primary color, constant across light and dark schemes
                primary_fixed: Color,
                /// Content color on `primary-fixed`
                on_primary_fixed: Color,
                /// A dimmer fixed primary color
                primary_fixed_dim: Color,
                /// Content color on `primary-fixed` and `primary-fixed-dim`
                on_primary_fixed_variant: Color,
                /// The fixed secondary color
                secondary_fixed: Color,
                /// Content color on `secondary-fixed`
                on_secondary_fixed: Color,
                /// A dimmer fixed secondary color
                secondary_fixed_dim: Color,
                /// Content color on `secondary-fixed` and `secondary-fixed-dim`
                on_secondary_fixed_variant: Color,
                /// The fixed tertiary color
                tertiary_fixed: Color,
                /// Content color on `tertiary-fixed`
                on_tertiary_fixed: Color,
                /// A dimmer fixed tertiary color
                tertiary_fixed_dim: Color,
                /// Content color on `tertiary-fixed` and `tertiary-fixed-dim`
                on_tertiary_fixed_variant: Color,
                /// A dimmed surface color
                surface_dim: Color,
                /// A brightened surface color
                surface_bright: Color,
                /// The lowest surface container color
                surface_container_lowest: Color,
                /// A low surface container color
                surface_container_low: Color,
                /// The default surface container color
                surface_container: Color,
                /// A high surface container color
                surface_container_high: Color,
                /// The highest surface container color
                surface_container_highest: Color,
            }
        }
    };
}
