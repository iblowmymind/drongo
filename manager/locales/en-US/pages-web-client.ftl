## The Web Client page (src/ui/pages/web_client.rs): what people without a
## Xerox workstation use in a browser.

web-client-turn-on = Turn the web client on
web-client-turn-off = Turn the web client off
web-client-turned-on = The web client is on
web-client-turned-off = The web client is off
web-client-open = Open in Browser
# The address only answers on the server's own computer.
web-client-only-there = Only the server's own computer reaches this address.
web-client-tab-appearance = Appearance
web-client-tab-fonts = Screen Fonts

## Appearance.
web-client-address = Address
web-client-brand = Brand
web-client-name = Name
web-client-logo = Logo
web-client-picture = Picture
web-client-choose = Choose…
web-client-remove = Remove
web-client-choose-logo = Choose a Logo
web-client-choose-picture = Choose a Picture
web-client-not-a-picture = Choose a PNG or JPEG picture of at most 4 MB.
web-client-theme = Theme
web-client-use-default = Use Default
web-client-theme-default = Default
web-client-theme-gray = Gray
web-client-theme-teal = Teal
web-client-theme-green = Green
web-client-theme-plum = Plum
web-client-theme-brick = Brick
web-client-theme-own = Own colors
web-client-light = Light
web-client-dark = Dark
web-client-bar = Bar
web-client-background = Background
web-client-accent = Accent
web-client-icons = Icons
# For a screen reader: a color field, such as "Bar, light".
web-client-color-light = { $color }, light
web-client-color-dark = { $color }, dark
# $address is where it is reached now.
web-client-moved = The web client is at { $address }
web-client-saved = Saved the web client's appearance
web-client-saved-logo = Saved the web client's logo
web-client-saved-picture = Saved the web client's picture

## The preview: words of the web client's own pages.
web-client-preview = Preview
web-client-app-files = File Manager
web-client-app-mail = Mail Manager
web-client-app-print = Print Manager
web-client-app-desktop = Desktop
web-client-app-settings = Settings
web-client-recent = Recent Documents
web-client-mail = Mail
web-client-printing = Printing

## Screen fonts.
web-client-col-font = Font
web-client-col-sizes = Sizes
web-client-col-styles = Styles
web-client-col-size = Size
web-client-col-added = Added
# A document asked for a font in $sizes that is not installed.
web-client-missing = Missing: { $sizes }
web-client-hyphenation = Hyphenation
web-client-no-fonts = No screen fonts
web-client-filter = Filter
web-client-delete-font-ask = Delete Font…
web-client-delete-font-title = Delete Font
# $name is a family of fonts, or a hyphenation dictionary's language.
web-client-delete-font-text = Delete { $name } from this server? Documents that use it will show boxes for its characters.
web-client-delete-font-button = Delete
web-client-deleted-font = Deleted { $name }
web-client-add-files = Add Files…
web-client-add-folder = Add Folder…
web-client-add-files-title = Add Screen Fonts
web-client-add-folder-title = Add Screen Fonts from a Folder
web-client-adding = Adding screen fonts
# $fonts and $dictionaries were added; $known were there already.
web-client-added = { $fonts ->
    [one] { $fonts } font
   *[other] { $fonts } fonts
}, { $dictionaries ->
    [one] { $dictionaries } dictionary
   *[other] { $dictionaries } dictionaries
} added; { $known } already here
