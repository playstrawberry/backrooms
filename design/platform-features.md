# The platform's features in Backrooms

> The lobby script (`backrooms-lobby/`) is not part of this repository, and neither are its windows (`ui/lobby/`,
> `ui/sketch-friends-page.cjs`). What this page says of them describes the lobby of our own server.

The platform's newer creator features, listed below, are general ones, for every creator. Backrooms uses them where they
fit the game, as a customer would, as each becomes available. Nothing is built around a feature that is
missing.

The rule for the choice: Backrooms is a game about being lost in an empty place. A feature is used where it makes
the game clearer to hold (menus, bars, the lobby) and not where it tells the player where he is.

| Feature | In Backrooms |
| --- | --- |
| a map on the Tab screen, live marker | yes, in every stop: the map on Tab with the friends on it, and only the places the player has been are open |
| a minimap on the HUD | none in Backrooms; the minimap is a general script of the platform |
| guide arrows on the ground for one player | the lobby: a player who has not played yet is led from where they appear to the nearest free platform for one player, until they first stand on a platform (`lobby.md`, "The way to a platform"). None in a level |
| animated custom characters | the stalker as a figure of our own, made with Blockbench when the feature is ready, not now (Level 0's creature has a figure of our own: `creature.md`); later the lobby's guide and the far figures of Level 188 |
| a boss bar with its own look | every bar of the game: thin, dark, the wallpaper's yellow (`items-and-inventory.md`) |
| inventory windows with their own look | the lobby's menu (Join a friend, Continue, the level list) and the party's invitation, each one large picture over the whole window with no "Inventory"; every note read with a right click, as its sheet of paper. The death choice stays the small bar. Made in `ui/` (below) |
| a client key opens the server's menu (L) | L opens the survey's notebook. Made in `ui/` (below) |
| the visual editor | the windows above are the files it writes and opens (`ui/`) |

## The notebook (the L key)

Not a phone: nothing has a signal here. A worn field notebook of the survey, one window in the look of the screens.

- In the lobby: Join a friend, Continue, the record (games, levels reached, tag); a game starts on the lobby's
  boxes, not here.
- In a run: the party (its stop once, then each member: playing, at the exit or watching, never a place); the notes the
  party has found so far, to read again in the reader's language; "Leave to the lobby", asked twice.
- It never shows a map, a direction or a task's answer.
- In the lobby it is the lobby's menu as well: one window, not two with the same buttons.

## The windows as they are made

Made for the market script `user_interface`, in the files its README describes and the panel's UI manager writes:
`ui/lobby/` and `ui/game/`, each a copy of one server's `plugins/data/user_interface/` (`ui/README.md`). Every window
is the script's **inventory menu** (`"kind": "menu"`, the README's "Two kinds of menu"). Images and the letter sheet
are drawn by `ui/make-images.cjs`, our own drawing in the look of the screens: the dark panel, the
wallpaper's yellow, plates for the buttons. `node ui/check.cjs` checks the files against the README's rules. Pictures:
`design/pictures/ui/`.

**Why the notebook is an inventory menu and not a full-screen page.** Only a file names a key (`open_key`), and
both kinds of file can. A page holds the player still on a stand and hides him from the others while it is open,
which a level with a stalker and a party must not do; a page file also has no live values, while a window's
labels fill in `{<script>:<key>}` for each player. The key is the advancements key: L, or the pause menu's
Advancements button, opens the notebook in place of the advancements screen (a Java player gets the game's first,
silent advancement tab when he joins, so that the game reports the key). A window is the same chest on Bedrock; a
Bedrock player opens it from the game's Settings screen, where the server's page has a switch "Open: Field
notebook" that opens it when he leaves Settings. He gets the buttons with their names and the menu's title, not
the panel and its lines (the README). Nothing is made for Bedrock alone.

### The second turn

The word "Inventory" should preferably not show, and the menus' picture should be large enough to cover more of the
screen. Play leaves the field notebook, since the boxes in the lobby start a game; Join a friend and Continue stay. The
theme, its colours and style, stays.

What changed, on the inventory menu (the look's canvas, `panel_x`/`panel_y`,
`inventory_label`):
- **"Inventory" is faint, and no grey bar.** The script can hide the game's word only with `"inventory_label":
  "hidden"`: it then paints a band of the game's grey (#404040) at x 8 to 167, y 125 to 136 under the word, which the
  game then writes in that same grey. Nothing of a look may lie on that band. On our dark page the band is a grey bar
  across the notebook. The first drawing of this turn painted a grey strap there, and a second one painted the whole
  page that grey. Neither was kept: no grey line and no grey page crosses the notebook. So every look keeps the word
  (`"shown"`): no band is drawn, the page stays dark, and the game writes "Inventory" in its dark grey on the dark
  page, faint, at x 8, y 128. Nothing of ours lies there. The word goes once a server can drop it without the band (an
  empty `container.inventory` in the pack, which the pack tool does not allow yet); then the looks switch to `"hidden"`
  with nothing else to change, as the band is no longer drawn.
- **One large picture over the whole window.** Each panel covers the chest window from its top to its foot, the
  player's own slots included, and reaches past it on both sides: the notebook is 224 x 240 at (-24, -9), the
  screens' panel 208 x 240 at (-16, -9), inside the canvas every client shows (320 x 240 around the window).
- **Six rows everywhere.** Every window has six rows, so every panel stands in the same place on the screen (going
  from the notebook to Friends or to the question does not move it) and the band has one place.
- **Play is out of the lobby's notebook**; the lobby's boxes (the platforms) start a game. `play.json` is gone.
  Join a friend and Continue stay, each a button of two rows.
- **The theme stays**: the colours, the plates, the yellow headings, our letters.

**The look.** A chest window of six rows is 176 x 222; slot n's cell is at x = 7 + 18 x (n % 9),
y = 17 + 18 x (n / 9). Under its rows the game draws the player's own part: the items of his slots at y 139, 157
and 175 and of his hotbar at y 197, over our picture (the README: a panel may cover that part; clicks there do
nothing). So no text and no button lies under the word's line in a run, where the player carries things (the juice,
the notes); that part is the notebook's lower page, empty, where his things lie. In the lobby nobody carries
anything, and the lobby's notebook writes the levels reached there.
- **The notebook** (`notebook`): a worn dark cover with its spine and stitching on the left, the open page
  (a shade lighter) with the survey's faint grid on the slots' lines and a faded yellow margin line, the edges of
  the pages under it, and the yellow ribbon as a short tab over the top edge.
- **The screens' panel** (`window`): the dark panel with the thin yellow line on top.
- Headings in wallpaper yellow at (8, 1), the highest a 12-pixel letter may stand (the game draws a glyph at most its
  own height above the title's line: top at y 13 - 12); sub-headings in a darker yellow at x 8, lines
  under them at x 12; the plates of the buttons over their slots (a button's own item is drawn with `minecraft:air`,
  so the plate shows); the captions on the plates in a warm white, in the
  middle of a plate of one row (y + 3) or of two (y + 11). The letters are our 5 x 7 pixel font with the marks of the
  four languages. Esc closes every window.
- **Nothing under the pointer.** Hovering shows nothing. Every window has `"tooltips": false` next to its
  `kind`: no name, no line, not F3+H's lines either. An older user_interface ignores the field (names show as before);
  a button's own `"tooltip": false` is never used, because such a build refuses the whole screen for it. A Bedrock
  player still reads each button's name: his menu has no picture to tell the buttons apart.

### The lobby (`ui/lobby/`)

**The notebook** (`notebook.json`; the L key and `/notebook`). It is the lobby's menu too: one window, no second
menu with the same buttons.

| Place | What | en | fr | es | tr | Does |
| --- | --- | --- | --- | --- | --- | --- |
| (8, 1) | heading | FIELD NOTEBOOK | CARNET DE TERRAIN | CUADERNO DE CAMPO | SAHA DEFTERİ | |
| rows 0-1, slots 0-17 | button | JOIN A FRIEND | REJOINDRE UN AMI | UNIRSE A UN AMIGO | ARKADAŞINA KATIL | runs `/joinfriend` (the friend page), closes |
| rows 2-3, slots 18-35 | button | CONTINUE | CONTINUER | CONTINUAR | DEVAM ET | runs `/continue` (the lobby's), closes |
| (8, 92) | line | YOUR PROGRESS | TA PROGRESSION | TU PROGRESO | İLERLEMEN | |
| right of (168, 92) | value | `{backrooms-lobby:tag}` | | | | |
| (12, 106) | line | Total games: `{backrooms-lobby:games}` | Parties jouées : ... | Partidas jugadas: ... | Toplam oyun: ... | |
| (12, 142), (92, 142), (12, 156), (92, 156), under the word's line | the level list | `{backrooms-lobby:l0}` Level 0, `{backrooms-lobby:l37}` Level 37, `{backrooms-lobby:l4}` Level 4, `{backrooms-lobby:l188}` Level 188 | | | | |

The record uses the sidebar's own words. A level's mark is `•` when the player has reached it and `–` when not.

**Friends** were an inventory window (`friends.json`): five plates that ran `/joinfriend <n>` before
it existed, then a line saying that joining a friend comes soon. With the platform's friend list and join call,
the notebook's JOIN A FRIEND runs `/joinfriend`, the lobby script's friend page below, and `friends.json` leaves
the data folder.

**Friends: a full-screen page, the death bar's kind.** Joining a friend is Play Strawberry's own friend system, reached
through the engine. Its picker is user_interface's **full-screen page** (the README's "Full-screen pages"), the kind the
game's death bar is: the Strawberry Core mod draws it natively, another Java client gets it drawn in the world, a
Bedrock player gets the form of its buttons. Not an inventory menu, not a dialog.

| Element | Place on the 1920 x 1080 canvas | Look |
| --- | --- | --- |
| panel (`block`) | (440, 112), 1040 x 880, layer 0 | `#1b1a17`, our windows' dark |
| its line (`block`) | (440, 112), 1040 x 6, layer 1 | `#8e7a2e`, the windows' thin yellow line |
| title (`text`) | centre 960, y 160, size 2, layer 1 | `#E8C547`: JOIN A FRIEND (REJOINDRE UN AMI, UNIRSE A UN AMIGO, ARKADAŞINA KATIL) |
| line (`text`, id `line`) | centre 960, y 268, size 1.25, layer 1 | `#D9D9D9`: "Pick a party to join." (Choisis un groupe à rejoindre., Elige un grupo al que unirte., Katılacağın partiyi seç.); when nobody plays "No friend is playing now" (Aucun ami ne joue, Ningún amigo juega ahora, Şu an oynayan arkadaşın yok) |
| a party (`button`, id `party_1` to `party_5`) | (520, 352 + 104 x (n - 1)), 880 x 88, layer 1 | `#2c2923`, hover `#3c382f` (the windows' plates); label left, no `size` (the plugin fits it) |
| a party that cannot be joined (`block` `off_<n>` and `text` `off_<n>_text`) | a party button's place | not a button: a well `#23211c` and fainter words `#908b7e`; with every party off, the line reads "No party can be joined now." (`lobby.md`, "The friend page") |
| back (`button`, id `back`) | (760, 888), 400 x 72, layer 1 | the same plate: "Back" (Retour, Volver, Geri) |

- **Colours of the texts** sit inside the text component (`"text": {"text": ..., "color": "#E8C547"}`): a `color` on
  a text element paints a box behind it. The table's colours of texts
  and labels are those components'.
- **Opening.** The notebook's JOIN A FRIEND runs `/joinfriend` (the lobby script's command, as the player) and
  closes the notebook (the page opens after that close, never before it: a container's close sent after a Core
  player's native page would close his screen); the script builds the page for him from the engine's list (his
  friends who play this game now, as Play Strawberry shows them to him, with whether each can be joined and the
  session each is in) and opens it (`{"op": "page.open", ...}`), so its clicks come back as `page_click`. The
  button and the page ship together, on a platform with that list.
- **The parties.** One button per party in which his friends play now, never one per friend: friends in one session
  are one button, their names joined by ", " and the party's stop written once, "Mira, Deniz · Level 37"; a friend
  in another party has his own, "Paco · Level 4"; a friend in the lobby, "Ada · Lobby" (Lobby, Lobby, Lobi), and in
  the Dark, "Ada · The Dark" (the game's own name for it in each language). Names that do not fit end as " +2". At
  most five, in the order the engine gives; a friend who cannot be joined is left out. When nobody plays: the line
  says so and only Back is there.
- **A click on a party** joins its first joinable friend through the engine's join call, as Play
  Strawberry's own friends menu does: it takes him to that friend's server, never into their party's run (as the
  first design said); never a command of ours. When the join is refused (he left, the server is full), the page
  stays and its line says "That party cannot be joined now." (Ce groupe ne peut pas être rejoint maintenant., No
  puedes unirte a ese grupo ahora., Bu partiye şu an katılamazsın.) through `page.set_text`.
- **Back** closes the page and opens the notebook again (`open_file` "notebook"). Sneaking closes it too (the page
  can be closed; Esc on the Core mod's screen).
- **The rest is the death bar's:** the pointer `{"text": "+", "color": "white", "sweep": 80}`, the page's `"title"`
  "Join a friend" (Rejoindre un ami, Unirse a un amigo, Arkadaşına katıl) for the Bedrock form, no animations (a
  page with animations is not drawn natively). The player is frozen and hidden while it is open, as on every page;
  in the lobby that is fine.
- The lobby pushes no `friend_1` to `friend_5` or `friends_none`; `friends.json` is gone from `ui/lobby/` (delete an
  earlier copy from a server's data folder).
- Pictures (`node ui/sketch-friends-page.cjs`; our pixel font, not the game's, and not from a client):
  `lobby-friends-page.png` (English, three parties, the pointer on the second), `lobby-friends-page-es.png`
  (Spanish), `lobby-friends-page-none-tr.png` (Turkish, nobody plays).

### The game (`ui/game/`)

**The notebook** (`notebook.json`; the L key and `/notebook`).

| Place | What | en | fr | es | tr | Does |
| --- | --- | --- | --- | --- | --- | --- |
| (8, 1) | heading | FIELD NOTEBOOK | CARNET DE TERRAIN | CUADERNO DE CAMPO | SAHA DEFTERİ | |
| (8, 18) | line | THE PARTY | LE GROUPE | EL GRUPO | PARTİ | |
| (168, 18), right | value | `{backrooms-demo:nb_stop}`, the party's stop | | | | |
| (12, 30), (12, 42), (12, 54), (12, 66) | values | `{backrooms-demo:nb_member_1}` to `_4` | | | | |
| (8, 80) | line | NOTES | NOTES | NOTAS | NOTLAR | |
| (12, 92) | value | `{backrooms-demo:nb_notes}` | | | | |
| row 5, slots 45-48 | button | READ NOTES | RELIRE | LEER NOTAS | NOTLARI OKU | runs `/backrooms notes` |
| row 5, slots 50-53 | button | LEAVE | QUITTER | SALIR | AYRIL | opens the question below |

A party is always in one stop, so the stop is written once, on the party's line: "Level 37". A member's line is his name
alone while he plays ("Wanderer_7"), "Mira · at the exit" (à la sortie, en la salida, çıkışta) while he waits at
the stop's exit for the others (`design/game.md`, "One stop for the whole party"), and "Deniz · watching" (regarde,
mira, izliyor) when he has fallen and watches; never a place inside a level. The notes'
line: "2 found" (2 trouvées, 2 encontradas, 2 bulundu), or "None yet" (Aucune encore, Ninguna aún, Henüz yok). The
buttons' names, which a Bedrock player reads: "Read the notes again" (Relire les notes, Volver a leer las notas,
Notları yeniden oku), "Leave to the lobby" (the death bar's words: Retour au lobby, Volver al lobby, Lobiye dön).

**Leave the run?** (`notebook_leave.json`, on the notebook): LEAVE THE RUN? (QUITTER LA PARTIE ?, ¿DEJAR LA
PARTIDA?, AYRILIYOR MUSUN?); "Your party goes on without you." / "You go back to the lobby." (Ton groupe continue
sans toi. Tu retournes au lobby. / Tu grupo sigue sin ti. Vuelves al lobby. / Partin sensiz devam eder. Lobiye
dönersin.); LEAVE (slots 27-30 and 36-39) runs `/backrooms leave` and closes, STAY (RESTER, QUEDARSE, KAL; slots
32-35 and 41-44) opens the notebook again. This is the second asking.

**The levels** (`travel.json`, on the screens' panel; today's travel menu): LEVELS (NIVEAUX, NIVELES, SEVİYELER);
LEVEL 0, LEVEL 37 and LEVEL 4 on rows 0 to 2, each over a whole row, with `{backrooms-demo:lock_l0}` (`_l37`, `_l4`) at
the right end, "locked" (verrouillé, bloqueado, kilitli) while the level is locked; RETURN TO REALITY (RETOUR À LA
RÉALITÉ, VOLVER A LA REALIDAD, GERÇEKLİĞE DÖN) on row 4, a row apart. The names, tooltips and commands are today's
(`/backrooms level0`, `level37`, `level4`, `exit`); a locked level's button stays and its click gives the reason, as
today.

**The party's question** (`party_choice.json`, on the screens' panel, the leader's): the heading BACKROOMS; "You
fell into the Backrooms." / "Should your partners come?" (Te voilà dans les Backrooms. / Tes partenaires
viennent-ils ?; Caíste en los Backrooms. / ¿Vienen tus compañeros?; Backrooms'a düştün. / Partnerlerin de gelsin
mi?); the partners' names `{backrooms-demo:partners}`, joined with ", "; INVITE (INVITER, INVITAR, DAVET ET; slots
27-30 and 36-39) and ALONE (SEUL, SOLO, TEK BAŞIMA; slots 32-35 and 41-44).

**The invitation** (`party_invitation.json`, on the screens' panel, a partner's): INVITATION (INVITACIÓN, DAVET);
the leader's name `{backrooms-demo:inviter}`, then "fell into the Backrooms." / "Join the same run?" (est tombé dans les
Backrooms. / Rejoindre la même partie ?; cayó en los Backrooms. / ¿Te unes a la misma partida?; Backrooms'a düştü.
/ Aynı oturuma katılır mısın?); GO TOGETHER (Y ALLER, IR JUNTOS, BİRLİKTE GİT) and DECLINE (REFUSER, RECHAZAR,
REDDET), on the same slots.

In both, the buttons' names and tooltips are today's lines of the language files. Their buttons are `yes` and `no`
and run nothing: each question belongs to one request, so the game's script opens it and hears the click (below).

The death choice stays the small bar; no window.

**The notes**. A note read with a right click opens as the sheet of paper itself, its words
written on it in the reader's language, and nothing goes to chat. The same for every note of the game:

| Window | Opens on a right click on | Sheet | Ink | Lines (the most of four languages) |
| --- | --- | --- | --- | --- |
| `note_manila` | the Manila Room's table (Level 0) | `note_paper`: torn off a pad, its lower right corner folded | pencil grey `#4F4B44` | 9 |
| `note_camp_0` to `_2` | the camp's three notes on the wall (Level 4) | `note_pinned`: a whole sheet, a red pin at its top | pencil grey | 2, 3, 3 |
| `note_notice` | the survey's notice (Level 188) | `note_pinned` | typewriter black `#2E2C29` | 6 |

- **The sheet** is a cheap pad's paper gone yellow (`#D4CAA6`, a few shades of grain and wear, darker towards the
  edges it was held by), faded blue rules every 11 pixels, a faded red margin line, a soft shadow. It is the one
  bright thing on the screen, as the wallpaper is in the level; nothing glows.
- **Its place** (window pixels, six rows): 244 x 129 from (-34, -6), the image 246 x 131 with its shadow. Wider than
  the window, because our letters cannot get smaller and the Manila note in French needs nine lines of 212 pixels
  (eleven at 190); no higher than the menu's rows, because the game draws the items a player carries over everything
  under them. It covers the rows whole and ends above the game's word "Inventory"; the player's own slots stay as
  every chest shows them.
- **The words** are the language files' (`backrooms.l0.note.1` to `.5`, `backrooms.l4.note.0` to `.2`,
  `backrooms.l188.notice.0` to `.2`); `node ui/make-notes.cjs` lays them on the sheet: one line of the files starts a
  new line on the sheet, and a line takes as many of the sheet's lines in every language as the longest of the four
  needs (a label has one place for all four), its words spread evenly over them. The Manila note's first line
  ("(A note on the table, in pencil.)") is the sheet itself and is not written on it; a camp note keeps what stands
  in its quotes ("A note on the wall:" is the sheet on the wall). Each line is a label at x -10, from y 3 every 11
  pixels, so its baseline sits on a rule and its descenders cross it, as handwriting on a pad does.
- **The window** is a menu of six rows with one button, `close`, over all 54 slots (`minecraft:paper`, drawn as
  nothing), and `"tooltips": false`: nothing shows under the pointer, a click anywhere on the sheet puts it down, Esc
  too. Its title, for a Bedrock player and the plain chest: "A note on the table" (Un mot sur la table, Una nota
  sobre la mesa, Masadaki not), "A note on the wall" (Une note au mur, Una nota en la pared, Duvardaki not), "The
  survey's notice" (L'avis de l'expédition, El aviso de la expedición, Keşif ekibinin duyurusu); the button "Close"
  (Fermer, Cerrar, Kapat).
- **The notebook's "Read the notes again"** opens the same sheets: the party's found notes in the order they were
  found, a click on a sheet turns to the next, the last one's click closes. No note goes to chat from there either.
- **Where the sheet cannot be shown**, the same words open as a `notice` (a native dialog on Java, a form on Bedrock):
  the window's title and the note's lines. That is a Bedrock player's way always, and a server whose data folder lacks
  the images (`bad_look`). Built this way (in the game 0.1.7): a Java player with the pack gets the sheet. A
  script cannot tell whether a player sees the look or a plain chest: a server whose pack does not reach a player would
  show him an empty chest.

Pictures: `game-note-manila.png` (English), `game-note-manila-fr.png` (French, the longest), `game-note-camp-tr.png`
(the camp's third note, Turkish), `game-note-notice-es.png` (the notice, Spanish), in `design/pictures/ui/`.

### Not verified

- **The look on a client.** A look is drawn once the server's own pack holds its images; no picture from a client is in
  this design. Where a look does not reach a player, the window is the plain chest with the same buttons (dark in our
  pack's chest screen), the lines drawn on the panel missing, and with `"tooltips": false` no names under
  the pointer either: a chest of bare items. The README lists what is not seen on a client yet (the band hiding the
  word in every language, a panel past the window lining up to the pixel).
- **A Bedrock player** gets the buttons with their names, not the lines drawn on the panel; the README marks
  Bedrock as not yet looked at on a Bedrock client. Bedrock is the engine's.

### For the code

- Copy `ui/lobby/` and `ui/game/` into each server's `plugins/data/user_interface/`, then `/ui reload`; delete a
  `play.json` an earlier copy left there.
- The key: nothing to bind; the files name `"open_key": "advancements"`. `/notebook` is the script's command
  (`user_interface:menu`, everyone), but the game lets a player type only `PLAYER_COMMANDS` (`rules.rs`): add
  `notebook`, and on the lobby whatever its script needs for the same.
- Commands the buttons run as the player: lobby `/continue` (exists), and with the platform's friend list the lobby
  script's command that opens the friend page above; game `/backrooms notes` (open the notes the party has found,
  in his language),
  `/backrooms leave` (exists; on servers behind a lobby it must send him to the lobby),
  `/backrooms level0|level37|level4|exit` (exist). `/play solo|duo|quad` is no longer needed.
- Values to push for each player (`placeholders/1`), on every change and again when he joins. A label names a value
  `{<script>:<key>}` with the pushing script's name exactly as the server reports it, in lower case with its `-` kept:
  `{backrooms-lobby:<key>}` on the lobby, `{backrooms-demo:<key>}` in the game.
  Lobby `games`, `tag`, `l0`, `l37`, `l4`, `l188` (`•` or `–`);
  game `nb_stop`, `nb_member_1` to `nb_member_4`, `nb_notes`, `lock_l0`, `lock_l37`, `lock_l4`, `partners`, `inviter`. A value
  that is missing hides its line, so clear what no longer holds (a friend who left, a level that opened). A value
  on a plate or a line has about 150 pixels: a name of 16 letters, " · " and a stop's name fit; nothing longer.
- `node ui/check.cjs` after any change to the files: the README's rules (the canvas, the word's line, image sizes), the
  letters, and every fixed text inside its page or its plate in all four languages.
- The travel menu and the two party questions are sent by the script (`{"op": "open", ...}` with the screen of the
  file, which names the data folder's images) in place of today's chest and form, because each carries its own
  request; their clicks come back as `click` events with the buttons `l0`, `l37`, `l4`, `exit`, `yes`, `no`. Push
  `partners` or `inviter` before opening.
- The notes are sent the same way, from `ui/game/screens/note_*.json`
  built in: a right click on the Manila Room's table, a camp note or the survey's notice opens its window in place
  of today's chat lines, with today's page-turn sound; the click on `close` closes it (from the notebook's Read the
  notes again: opens the next found note, the last one closes). Where the sheet cannot be shown (above), a `notice`
  with the window's title and the note's lines. Reading stays no event, and finding a note counts as before.

## The stalker as a figure of our own (when the platform has animated characters)

Thin, black, taller than a player, long arms, no face; it moves in few, wrong poses rather than walking smoothly.
Our own drawing: nothing of Kane Parsons' creature's shape is copied. Its rules do not change (`level-0.md`).

## The map on Tab

Backrooms shows no minimap; it has the map and the friends on Tab only, and only the places the player has been are
open.

- Every stop has its map on Tab: Level 0 with the Dark, Level 37, Level 4
  with both floors, Level 188 at street level.
- Drawn from the builders' own top views, one picture per stop, so it is always the map that is built.
- Only the places the player has been are open; the rest is the paper's blank. What "been" means: a tile opens when
  he stands in it (per player: a friend's walk does not open his map).
- His friends are on it: each member of his party as a mark, in the stop he is in. A player in the red state of
  Level 0 does not see his friends in the game, so not on the map either, and they do not see him.
- A creator needs two things for it: a map picture for a world that a
  script generates, and showing only a part of it per player.
- No minimap anywhere in Backrooms.
