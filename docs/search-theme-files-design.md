# Theme files for the search card

The rust-search card (Alt+Space) gets theme files, much like Flow Launcher has. A theme is a small text file with one
`setting = value` per line, kept in `%APPDATA%\WinRust\search-themes\`. It can change the card's colours, font, sizes, corners and
see-through level, hide parts of it, and add a clock. The theme is picked in WinRust Settings > Personalization > Search theme.
Without a theme the card looks exactly as before. Every setting is explained in [examples/search-theme.txt](examples/search-theme.txt).

## Terms

- **Search card**: the window that opens with Alt+Space, including its Run mode, right-click menu and delete panel.
  Avoid: launcher window, Start search.
- **Theme file**: a text file the user can edit that sets how the search card looks. Avoid: style, skin.
- **WinRust style**: the shared look (Normal, Terminal, Dock and so on) that the top bar and the other WinRust windows use.
  Avoid: theme.
- **Delete panel**: the part of the search card that asks before deleting a file forever, along with its registry entries.
  Avoid: purge (the code still uses this word).

## Why

The user has a Flow Launcher theme they like (a small window, their own colours and font, a clock in the search box) and wanted the
WinRust search card to look the same. They asked whether rust-search already had themes in `.xaml` or `.css` files. It did not: the
card followed the WinRust style, and its sizes were fixed numbers in the code.

## Locked decisions

**A theme is WinRust's own simple text file** (`background = #242424`). This is the one choice that is hard to undo, because people
will have files in this format. Rejected:

- *The same file plus an importer for any Flow Launcher `.xaml` theme.* Only worth it to bring over many themes. It can be added
  later without changing the file format.
- *Reading `.xaml` directly.* Those files are written for the toolkit Flow is built with and lean on its `Base.xaml` and on Flow's
  own settings (the font, for example, is not in the theme). WinRust draws its window by hand, so only part of XAML could ever work
  and many themes would come out half right.
- *A small part of CSS.* It looks familiar, but most real CSS would not work in it.

## Routine choices

- **How much a theme covers:** colours, font, sizes, corners, see-through level, hiding single parts (magnifier, divider, key hints,
  the mark on the selected row, recent items), plus a clock in the search box.
- **Where it applies:** the whole search card, including Run mode, the right-click menu and the delete panel. No other WinRust window
  changes, and that includes the mod store and app store windows, which belong to the same program.
- **How it is picked:** a "Search theme" row in WinRust Settings, under Personalization. It lists the files in the themes folder, with
  "WinRust style" first to turn themes off. A theme that makes the card unreadable can therefore always be turned off from outside it.
- **When it is read:** each time the card opens. Save the file, open the card, see the change.
- **Before anything is typed:** a theme can hide the recent files and the recent-search buttons, so only the search box shows. Run
  mode always lists its recent commands.
- **Delete panel:** uses the theme's colours, but the card widens to 680 px while the panel is open, so that the path, the registry
  entries and the warning can be read before anything is deleted.
- **No Alt+1 / Alt+2 shortcuts** and no labels for them. Rows show the icon, the name and the folder.
- **Themes in the repository:** only the plain example. Personal themes stay on their owner's PC.
- **A setting that is left out** uses the WinRust style's value.
- **A line with a mistake is skipped** (unknown setting, bad colour, number out of range). The rest of the theme works, and search
  always opens.
- **Opacity applies to the whole card**, text included.
- **More results than fit:** a theme can show a thin bar on the right. It is off unless the theme asks for it, because the normal
  card already writes the number of results at the bottom.
- **Clock:** the format can be set (`hh:mm tt`). Without one it is Windows' own short time. It shows only while the search box is
  empty, so it never takes room from typed text.

## How it is built

- `common/src/search_theme.rs`: the folder, the list of themes, the chosen one, and the parser. rs-launcher and rust-settings share
  it. The chosen name is in `%APPDATA%\WinRust\search-theme.txt` and counts only if it is one of the listed files, so it cannot point
  outside the folder.
- `plugins/rust-search/src/bin/rs-launcher/look.rs`: `Look`, every colour and size of the card, made from the WinRust style and the
  theme. The drawing, mouse, IME, menu and paging code read it instead of constants. The `c_*` colours in `state.rs` stay as the
  WinRust style's own and are used by the store windows.
- `plugins/rust-settings/src/look.rs`: the "Search theme" row (`Op::Look(9)`). A change is broadcast with the usual "style changed"
  message, and the card has the new look the next time it opens.

## Verified facts

- rust-search had no theme files of any kind before this. Its colours came from the seven-colour palette of the WinRust style.
- The card is one layered window with a single opacity for everything in it (`SetLayeredWindowAttributes`).
- On Windows 11 the system rounds the window itself and offers only three shapes: square, slightly round, round. A theme therefore
  picks one of these instead of a number of pixels.
- The card already reopens with the last search typed in and selected. That stays as it is with every theme.

## Risks

- Very see-through themes also fade the text. The lowest opacity is 30 %, so the card can never become invisible.
- A narrow card cuts off long hints. The full key hints need about 680 px, so narrow themes should hide them.
- With the key hints and the magnifier both hidden, Run mode differs from search only by its hint text and its list of commands.

## Deferred

- An importer for Flow Launcher `.xaml` themes. To be reopened if someone wants to bring over several themes.
- Fading only the background and not the text. It needs another way of putting the window on screen, and matters only for themes that
  are much more see-through than about 90 %.
- The window's shadow. Windows draws it, and a theme cannot turn it off.

## Open threads

None.
