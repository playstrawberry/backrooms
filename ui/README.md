# Backrooms' windows

The windows of the lobby (`lobby/`) belong to the lobby script, which is not in this repository; `game/` is here.
The windows of the lobby and the game: the survey's notebook on the L key, the lobby's menu
and the party's question as windows of their own look. They are made for the market script
`user_interface`, as its README describes the files the panel's UI manager writes; the design is in
`design/platform-features.md`, the pictures in `design/pictures/ui/`.

| Folder | Goes to | Holds |
| --- | --- | --- |
| `game/` | the game server's `plugins/data/user_interface/` | `screens/notebook.json` (L, `/notebook`), `notebook_leave.json`, `travel.json`, `party_choice.json`, `party_invitation.json`, the notes' sheets `note_manila.json`, `note_camp_0.json` to `_2`, `note_notice.json`; their images and the letter sheet |

- `node ui/make-notes.cjs` writes the notes' windows from the language files (`backrooms-demo/lang/`): run it after
  a note's words change there, then the two scripts below.
- `node ui/make-images.cjs` draws every image, the letter sheet (our own pixel font, the letters of
  English, French, Spanish and Turkish) and the pictures; the same script gives the same bytes.
- `node ui/check.cjs` checks the files against the rules of the script's README (every text in four
  languages, every fixed letter in the sheet, image sizes, pictures and texts inside the canvas and
  off the band under "Inventory", each fixed text inside its page or its plate, slots, the windows a
  button opens, the commands, one key per server), and that every note's window holds the language files'
  words.
- Every window has six rows and one panel over the whole window (`PANELS` in `make-images.cjs`): the
  notebook or the screens' panel; a note's sheet covers the menu's rows and leaves the player's slots as every
  chest shows them. The looks keep the game's word "Inventory" (`"shown"`), faint on
  the dark page, because hiding it paints a grey bar; nothing of ours lies where it is written.
- Nothing shows under the pointer: every screen has `"tooltips": false` next to its `kind`
  (an older user_interface ignores it), never a button's `"tooltip": false` (an older one
  refuses the screen). The check fails either.
- The screen files are the source: change them in the UI manager or by hand, then run both scripts.
- The look shows once the server's resource pack takes the script's images (the script's README,
  "Limits today"); the buttons run the commands of the scripts.

