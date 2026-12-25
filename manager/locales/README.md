# The words on screen

- `en-US/`: the Manager's, one file for each page. The file's name is the page's, and every text's id begins with it: `boot-add-mapping` is in `boot.ftl`.
- `../../client/locales/en-US/client.ftl`: the client's.
- `window.ftl`, `menu.ftl` and `page-names.ftl` hold what is around the pages, `shared.ftl` what several pages share.

To change a text, search for it in these folders, change what is after the `=`, and build again.

- Leave the id before the `=`.
- `{ $name }` is a value put in by the program. It can move, but not be renamed.
- `[one]` and `*[other]` are the wordings for one and for any other number.
- Lines that begin with `#` are notes and never shown.

`cargo test i18n` in `manager/` says if a text is missing, unused or lost a value.
