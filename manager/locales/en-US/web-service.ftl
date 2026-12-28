### The Web Service page

web-service-open = Open in Browser
# The address only answers on the server's own computer.
web-service-only-there = Only reachable on the server's own computer
web-service-tab-addresses = Addresses
web-service-tab-appearance = Appearance
web-service-tab-fonts = Fonts and Icons

## Appearance

web-service-brand = Brand
web-service-name = Name
web-service-logo = Logo
web-service-picture = Picture
web-service-choose = Choose…
web-service-remove = Remove
web-service-choose-logo = Choose a Logo
web-service-choose-picture = Choose a Picture
web-service-not-a-picture = Choose a PNG or JPEG picture of at most 4 MB.
web-service-theme = Theme
web-service-use-default = Use Default
web-service-theme-default = Default
web-service-theme-gray = Gray
web-service-theme-teal = Teal
web-service-theme-green = Green
web-service-theme-plum = Plum
web-service-theme-brick = Brick
web-service-theme-own = Own colors
web-service-light = Light
web-service-dark = Dark
web-service-bar = Bar
web-service-background = Background
web-service-accent = Accent
web-service-icons = Icons
# For a screen reader: a color field, such as "Bar, light".
web-service-color-light = { $color }, light
web-service-color-dark = { $color }, dark
web-service-moved = Changed the Web Service's addresses
web-service-saved = Saved the web client's appearance
web-service-saved-logo = Saved the web client's logo
web-service-saved-picture = Saved the web client's picture

## The preview: words of the web client's own pages

web-service-preview = Preview
web-service-app-files = File Manager
web-service-app-mail = Mail Manager
web-service-app-print = Print Manager
web-service-app-desktop = Desktop
web-service-app-settings = Settings
web-service-recent = Recent Documents
web-service-mail = Mail
web-service-printing = Printing

## Screen fonts

web-service-col-font = Font
web-service-col-sizes = Sizes
web-service-col-styles = Styles
web-service-col-size = Size
web-service-col-added = Added
# A document asked for a font in $sizes that is not installed.
web-service-missing = Missing: { $sizes }
web-service-hyphenation = Hyphenation
# The fonts of a script for $family, as Xerox named them: Japanese Classic.
web-service-arabic = Arabic { $family }
web-service-hebrew = Hebrew { $family }
web-service-chinese = Chinese { $family }
web-service-japanese = Japanese { $family }
web-service-icons-row = Icons
web-service-icon-count = { $count ->
    [one] { $count } icon
   *[other] { $count } icons
}
web-service-no-fonts = No fonts or icons
web-service-filter = Filter
web-service-delete-font-ask = Delete Font…
web-service-delete-font-title = Delete Font
# $name is a family of fonts, or a hyphenation dictionary's language.
web-service-delete-font-text = Delete { $name } from this server? Documents that use it will show boxes for its characters.
web-service-delete-icons-text = Delete the icons from this server? Files in the web client will show Drongo's own icons.
web-service-delete-font-button = Delete
web-service-deleted-font = Deleted { $name }
web-service-add-files = Add Files…
web-service-add-folder = Add Folder…
web-service-add-files-title = Add Fonts and Icons
web-service-add-folder-title = Add Fonts and Icons from a Folder
web-service-adding = Adding fonts and icons
# $fonts, $dictionaries and $icons were added; $known were there already.
web-service-added = { $fonts ->
    [one] { $fonts } font
   *[other] { $fonts } fonts
}, { $dictionaries ->
    [one] { $dictionaries } dictionary
   *[other] { $dictionaries } dictionaries
}, { $icons ->
    [one] { $icons } icon
   *[other] { $icons } icons
} added; { $known } already here
