# Items and the inventory

The look of the inventory and of an item's description follows the kind of a reference picture from another server,
without copying it.

That picture shows: a dark inventory with its own slot frames; an item's description in a dark framed box with the
name, a line of flavour, a line "Hint: ..." that says what the thing is for, and a coloured word for its tier. We take
the kind of it: a dark screen of our own, and a description that always has the same four parts. We take no colour,
mark, word or drawing from it.

## An item's description

Every item of the game is described the same way, top to bottom, with an empty line between the parts:

| Part | What it is | Colour |
| --- | --- | --- |
| the name | what the thing is called | white, upright, not bold |
| the flavour | one sentence of what it is like to hold it. It explains nothing | grey `#8C8C8C`, italic |
| the use | the word "Use:" and one or two plain sentences: what to do with it | "Use:" in `#D9D9D9`, the rest in `#A6A6A6` |
| the kind | one word in capitals, bold | the kind's colour |

- **Kinds, not rarity.** The picture's last line is a tier ("uncommon"). Our game has no loot and no chances, so a
  tier would be invented. Ours says what sort of thing it is:

| Kind | en | fr | es | tr | Colour |
| --- | --- | --- | --- | --- | --- |
| something used up | SUPPLY | PROVISION | PROVISIÓN | ERZAK | wallpaper yellow `#E8C547` |
| something that does a thing in its level | TOOL | OUTIL | HERRAMIENTA | ALET | sage `#A3B18A` |
| something found that does nothing | KEEPSAKE | SOUVENIR | RECUERDO | HATIRA | grey `#9A9A9A` |

- TOOL was pool blue `#7FD6E0` at first. Cyan and pink tiles in Level 188 did not look good and are not wanted;
  that blue was nearly the same cyan, so TOOL is a muted sage.
- A line is at most 40 characters; longer text is broken by hand in each language.
- "Use:" is "Usage :" (fr), "Uso:" (es), "Kullanım:" (tr).
- The lines "Cannot be sold." go: nothing is sold in the game.
- What the game adds by itself to a description (attack values, "When in main hand") is hidden where the script API
  can hide it.
- A Bedrock player reads the same lines; they are text.

### The items

| Item | Kind | Where it comes from |
| --- | --- | --- |
| Forgotten Fruit Juice | SUPPLY | stations and cases (`game.md`) |
| Survey Lamp, Wind-up Clock, Valve Handle, Black Umbrella | TOOL, SUPPLY, TOOL, TOOL | the survey's kit: `survey.md` |
| Old Key | TOOL | under the paper on the Manila Room's table, Level 0; the iron door takes it back (`level-0.md`) |
| Wind Charge | TOOL | the dead surveyor, Level 0 |
| Compass | TOOL | Level 0, given to a player who is far from the next thing (`level-0.md`) |
| Pool Boat | TOOL | the mooring, Level 37 |
| Office Map | KEEPSAKE | the survey's first case, Level 4 |
| Old Note | KEEPSAKE | the survey's second case, Level 4 |
| Stopped Clock | KEEPSAKE | the survey's third case, Level 4 |

The old "Flashlight" goes: a flashlight that gives no light misleads. The camcorder goes with its task. The
three keepsakes were the random gifts of the old Level 4's panels; now each case of the camp holds one, the same
for everyone, beside its juice. A keepsake leaves the inventory when the run ends.

**Forgotten Fruit Juice**

| | Flavour | Use |
| --- | --- | --- |
| en | Sweet, flat, a little too old. | Drink it. It fills your bar again. |
| fr | Sucré, plat, un peu trop vieux. | Bois-le. Il remplit ta barre. |
| es | Dulce, sin gas, algo pasado. | Bébelo. Vuelve a llenar tu barra. |
| tr | Tatlı, gazı kaçmış, biraz bayat. | İç. Barını yeniden doldurur. |

**Wind Charge** (fr "Charge de vent", es "Carga de viento", tr "Rüzgâr Yükü")

| | Flavour | Use |
| --- | --- | --- |
| en | It hums in your hand. | Stand under the hole in the wall and throw it at your feet. |
| fr | Elle bourdonne dans ta main. | Place-toi sous le trou du mur et lance-la à tes pieds. |
| es | Zumba en tu mano. | Ponte bajo el agujero del muro y lánzala a tus pies. |
| tr | Elinde uğulduyor. | Duvardaki deliğin altında dur ve ayaklarına fırlat. |

**Old Key** (fr "Vieille clé", es "Llave vieja", tr "Eski Anahtar"), a `minecraft:trial_key`

| | Flavour | Use |
| --- | --- | --- |
| en | Cold. A paper tag, its writing gone. | It opens the iron door. |
| fr | Froide. Une étiquette, l'écriture effacée. | Elle ouvre la porte de fer. |
| es | Fría. Una etiqueta, la letra borrada. | Abre la puerta de hierro. |
| tr | Soğuk. Kâğıt bir etiket, yazısı silinmiş. | Demir kapıyı açar. |

**Compass** (fr "Boussole", es "Brújula", tr "Pusula")

| | Flavour | Use |
| --- | --- | --- |
| en | Its needle does not point north. | Follow the needle. It leaves you when you are near. |
| fr | Son aiguille ne montre pas le nord. | Suis l'aiguille. Elle te quitte quand tu es près. |
| es | Su aguja no señala el norte. | Sigue la aguja. Te deja cuando estás cerca. |
| tr | İbresi kuzeyi göstermiyor. | İbreyi izle. Yaklaşınca seni bırakır. |

**Pool Boat** (fr "Barque du bassin", es "Bote de la piscina", tr "Havuz Botu")

| | Flavour | Use |
| --- | --- | --- |
| en | Somebody left it by the water. | Put it on the water. Murky water is crossed by boat only. |
| fr | Quelqu'un l'a laissée au bord de l'eau. | Pose-la sur l'eau. L'eau trouble ne se traverse qu'en barque. |
| es | Alguien lo dejó junto al agua. | Ponlo en el agua. El agua turbia solo se cruza en bote. |
| tr | Biri onu suyun kenarında bırakmış. | Suya koy. Bulanık su yalnızca botla geçilir. |

**Office Map** (fr "Plan des bureaux", es "Plano de la oficina", tr "Ofis Haritası")

| | Flavour | Use |
| --- | --- | --- |
| en | The corridors on it are not the ones around you. | Nothing. It is yours until you leave. |
| fr | Ses couloirs ne sont pas ceux qui t'entourent. | Aucun. Il est à toi jusqu'à ton départ. |
| es | Sus pasillos no son los que te rodean. | Ninguno. Es tuyo hasta que te vayas. |
| tr | Üstündeki koridorlar etrafındakiler değil. | Yok. Sen gidene kadar senin. |

**Old Note** (fr "Vieille note", es "Nota vieja", tr "Eski Not")

| | Flavour | Use |
| --- | --- | --- |
| en | It only says: the exits keep moving. | Nothing. It is yours until you leave. |
| fr | Elle dit seulement : les sorties se déplacent. | Aucun. Elle est à toi jusqu'à ton départ. |
| es | Solo dice: las salidas se mueven. | Ninguno. Es tuya hasta que te vayas. |
| tr | Yalnızca şunu yazıyor: çıkışlar yer değiştiriyor. | Yok. Sen gidene kadar senin. |

**Stopped Clock** (fr "Horloge arrêtée", es "Reloj parado", tr "Durmuş Saat")

| | Flavour | Use |
| --- | --- | --- |
| en | Its hands are stuck on the same minute. | Nothing. It is yours until you leave. |
| fr | Ses aiguilles sont bloquées sur la même minute. | Aucun. Elle est à toi jusqu'à ton départ. |
| es | Sus agujas se quedaron en el mismo minuto. | Ninguno. Es tuyo hasta que te vayas. |
| tr | Akrebi ve yelkovanı aynı dakikada kalmış. | Yok. Sen gidene kadar senin. |

The juice's names stay as they are in the pack. Entries of the lobby's menus use the same colours: the name in
white, one grey line under it, no kind.

## The screens (the pack)

One look for everything a player opens: dark, warm, quiet, with the wallpaper's yellow as the only colour.

| Thing | The look | Can a creator ship it today? |
| --- | --- | --- |
| the hotbar | a dark strip `#1B1A17` with a darker outline, nine slots a shade lighter (`#26241F`, a darker edge around each), a thin line of dim yellow `#8E7A2E` along its top | **shipped**: `hud/hotbar`, 182 x 22 |
| the chosen slot | a frame two pixels thick in wallpaper yellow `#E8C547`, a dark line outside it | **shipped**: `hud/hotbar_selection`, 24 x 23 |
| the off hand's slot beside the hotbar | a piece of the same strip with one slot | **shipped**: `hud/hotbar_offhand_left` and `hud/hotbar_offhand_right`, 29 x 24 each |
| the slot under the pointer | a soft yellow frame on the slot's edge and a faint warm wash under the item, in place of the white wash | **shipped**: `container/slot_highlight_front` and `container/slot_highlight_back`, 24 x 24 each |
| the inventory | a dark panel `#1B1A17` with the same thin yellow line; slots `#26241F` with a darker inner edge; the slots the game never uses (armour, off hand, the small crafting square and its result) drawn as outlines only, so they recede; the player's figure in a deep box; the word BACKROOMS small, right of the recipe book's button | **shipped**: `gui/container/inventory`, 256 x 256 |
| the empty armour and off-hand slots' marks | plain shapes of our own (a helmet, a shirt, trousers, boots, a shield) as dim as the outlines | **shipped**: `container/slot/helmet`, `chestplate`, `leggings`, `boots`, `shield`, 16 x 16 |
| the game's menu (the travel chest) | the same panel; the menu's slots; a thin dark line between the menu and the player's own things | **shipped**: `gui/container/generic_54`, 256 x 256 |
| the description box | ground `#141310`, nearly opaque, its corners cut; a frame one pixel wide one pixel inside its edge: dim yellow for anything, the kind's colour for our items | **shipped**: `tooltip/background`, `tooltip/frame`, and per kind `tooltip/backrooms_<kind>_background`, `tooltip/backrooms_<kind>_frame`, 100 x 100, nine-sliced |
| the boss bar | a thin dark strip, three pixels, and its fill in the bar's colour muted to the pack, the wallpaper's yellow first: lit above, shadowed below | **shipped**: `boss_bar/<colour>_background` and `_progress` for the six colours the game uses, 182 x 5, drawn by `pack/boss-bar.cjs`; Java only |

- **What shipped first.** The six sprites of the hotbar and the slot highlight are drawn by
  `backrooms-demo/pack/screens-sprites.cjs` and listed under `sprites` in the pack description (the game's half of
  the split; the whole pack carries them, so a lobby that lists the whole pack shows them from the first screen on).
  Their names and sizes are the game's own (Java 1.21.2 and later, where the slot highlight became two sprites), so
  the client draws them pixel for pixel and none needs scaling data. Sprites are Java only and change nothing for
  Bedrock.
- The slot highlight also shows in every other screen with slots (a chest, the travel menu): it is one sprite for
  all of them.

### The screens and the description box

The pack tool takes a container screen's picture (`textures`, `gui/container/<screen>`, exactly 256 x 256),
`tooltip/` sprites, and a sprite's scaling data. The pictures are drawn by `screens-sprites.cjs` and listed in the
pack description under `textures` and `sprites`. The hotbar, the slot highlight and the description boxes are in the
lobby's half, which the lobby lists, so they show from the first screen on; the inventory, the menus' chest screen and
the slot marks are in the game's half (the lobby's half holds no `textures` entry, and the marks must land with the
inventory), so the screens take their look when the party enters the game.

Where the client puts things (the game's layout; the Minecraft wiki's pages on the inventory and the chest give the
slot coordinates, each slot's item corner):

- **The inventory** (176 x 166 in the top left of its picture): armour `8, 8 + 18 i`; off hand `77, 62`; the small
  crafting square `98 + 18 c, 18 + 18 r` and its result `154, 28`; the backpack `8 + 18 c, 84 + 18 r`; the hotbar
  `8 + 18 c, 142`; the player's figure in the box `26..75 x 8..77`. The client writes "Crafting" at `97, 6` itself
  and draws the recipe book's button at `104, 61` (20 x 18). So the word BACKROOMS stands at the right, level with
  the button (`135..169 x 70..74`, in dim yellow, in small letters of our own), not in the top right corner, which
  the client's word holds.
- **The chest screen** serves every menu of one to six rows: the client draws its top down to the last row of
  slots (`17 + 18 rows` pixels) and puts the 96 rows from `Y 126` under it. So the top part (`Y 0..124`: the
  title's place at `8, 6`, six rows of slots `8 + 18 c, 18 + 18 r`) has no bottom edge, and the player's part
  (`Y 126..221`: its label at `8, 129`, the backpack at `8 + 18 c, 140 + 18 r`, the hotbar at `8 + 18 c, 198`)
  begins with a thin dark line that parts the menu from the player's own things. The game opens one such menu, the
  travel chest of one row (`ChestScreen::Generic9x1`, `backrooms-demo/src/game/menu.rs`); the lobby opens none.
- **The description box:** the client draws the ground and then the frame over the same box, the text's box grown
  by 12 on each side, each nine-sliced to it. Like the game's own (`tooltip/background` 100 x 100 with a border of
  9, `tooltip/frame` 100 x 100 with a border of 10), the ground's edge is 8 pixels in from the sprite's side and the
  frame's line 9 in, so the ground shows 4 pixels around the text and the frame one pixel inside its edge, 3 pixels
  from the text.

The words the client writes in a screen ("Crafting", "Inventory") keep its own dark grey; on the dark panel they
recede like the slots the game never uses, which is what they are here. A menu's title is the game's text and takes
its own colour: the travel menu's title is written dark grey today (`&8` in the language files), which the dark panel
would swallow; this design asks the code for a light grey (`&7`).

**An item names its box by its kind** through the item's `tooltip_style` component. The client looks for the
sprites `<namespace>:tooltip/<name>_background` and `_frame`; the pack tool writes sprites under the `minecraft`
namespace, so:

| Item | Kind | `tooltip_style` |
| --- | --- | --- |
| Forgotten Fruit Juice | SUPPLY | `minecraft:backrooms_supply` |
| Old Key, Wind Charge, Compass, Pool Boat | TOOL | `minecraft:backrooms_tool` |
| Office Map, Old Note, Stopped Clock | KEEPSAKE | `minecraft:backrooms_keepsake` |

Anything else (the lobby's items, a menu's entries) has no style and gets the default box with the dim yellow
frame.

- **What stays the game's own:** the recipe book's button (its sprites are under `recipe_book/`, which the tool does
  not take; the button is green and stands in the inventory) and every screen the game never opens.
- **Bedrock:** these pictures are Java only (the tool says so for each); Bedrock's own screens stay, as everywhere in
  the game, until the platform translates them. A Bedrock player gets the descriptions' words.
- **The pack's generation stays** (whole 16, game half 15, lobby half 1): Bedrock does not change, and the tool
  keeps the generation when only Java changes (its README). Only the Java zips and their records are new.
- **Pictures** (`design/pictures/screens/`, drawn by `backrooms-demo/pack/screens-pictures.cjs` from the drawn
  sprites, with a pixel font of its own for the words): `hotbar.png`, the hotbar as shipped over the game's own
  layout in plain grey; `inventory.png`, the inventory with the juice in two slots; `travel-menu.png`, the travel
  chest; `descriptions.png`, the boxes of three items in English and one in Turkish, nine-sliced as the client does.
  `before-inventory.png` and `before-descriptions.png` are the first drawings.

## The survey's kit

Registered through `custom-models` (names in the four languages, a 16 x 16 texture of our own drawn by
`pack/survey-items.cjs`). Where that script or its pack is not there, the item is its vanilla base with the same name,
lines and kind. How each is used is in `survey.md`.

**Survey Lamp** (fr "Lampe du relevé", es "Lámpara del reconocimiento", tr "Keşif Feneri"), TOOL

| | Flavour | Use |
| --- | --- | --- |
| en | Its light is the colour of nothing. | Hold it near the walls. The survey's ink will show. |
| fr | Sa lumière n'a aucune couleur. | Tiens-la près des murs. L'encre du relevé apparaît. |
| es | Su luz no tiene ningún color. | Acércala a las paredes. Aparece la tinta que dejaron. |
| tr | Işığının rengi yok gibi. | Duvarlara yaklaştır. Ekibin mürekkebi görünür. |

**Wind-up Clock** (fr "Réveil à remontoir", es "Reloj de cuerda", tr "Kurmalı Saat"), SUPPLY

| | Flavour | Use |
| --- | --- | --- |
| en | The spring is stiff and eager. | Set it down on the floor. It rings, and things go to it. |
| fr | Le ressort est raide et impatient. | Pose-le au sol. Il sonne et tout va vers lui. |
| es | El muelle está tenso e impaciente. | Ponlo en el suelo. Suena y todo va hacia él. |
| tr | Yayı gergin, sabırsız. | Yere koy. Çalar ve her şey ona gider. |

**Valve Handle** (fr "Volant de vanne", es "Manivela de válvula", tr "Vana Kolu"), TOOL

| | Flavour | Use |
| --- | --- | --- |
| en | Wet, heavy, cold from deep water. | Right click a bare valve stem to fit it. |
| fr | Mouillé, lourd, froid d'eau profonde. | Clic droit sur une tige nue pour le poser. |
| es | Mojada, pesada, fría de agua honda. | Clic derecho en un eje desnudo para montarla. |
| tr | Islak, ağır, derin sudan soğumuş. | Boş vana miline sağ tıkla. |

**Black Umbrella** (fr "Parapluie noir", es "Paraguas negro", tr "Siyah Şemsiye"), TOOL

| | Flavour | Use |
| --- | --- | --- |
| en | The cloth swallows all the light. | Hold it. Windows cannot see you, nor a friend beside you. |
| fr | La toile avale toute la lumière. | Tiens-le : les fenêtres ne te voient pas, ni un ami à côté. |
| es | La tela se traga toda la luz. | Sostenlo. Las ventanas no te ven, ni a un amigo a tu lado. |
| tr | Kumaşı bütün ışığı yutuyor. | Elinde tut. Pencereler seni ve yanındaki arkadaşını görmez. |

## Tests

- Every item of the table has its four parts in the four languages; no line is longer than 40 characters; no line
  says that something can or cannot be sold.
- The pack builds with the new sprites and its record is current.
- The two screens are 256 x 256, the description boxes' sprites 100 x 100 with the scaling above, the slot marks
  16 x 16; the pack builds with them (the tool checks each size) and its records are current.

## For the code

- The descriptions: the layout, colours and words above for the seven items; the flashlight leaves; the three
  keepsakes come from the camp's cases, one per case; the game's own extra lines hidden.
- Each item carries its `tooltip_style` from the table above, and the travel menu's title turns light
  grey (`&7`).
