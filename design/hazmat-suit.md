# The hazmat suit

Every player wears a hazmat suit while he plays: a jacket, trousers and boots. The head stays open: no helmet, the
player's own face shows. The suit cannot be taken off.

## The look

A yellow suit with dark seams, a dark belt line with its buckle, grey gloves, boots with an orange band, and on the
back a filter tank with its air hose. The head stays bare. Level 0's dead surveyor wears the same suit, with its hood
and visor. Kane Parsons' surveyors of Async wear yellow suits; nothing is taken from the films or the wiki.

| Piece | What it is |
| --- | --- |
| Jacket | the body and the arms: the zip, the belt line, the grey gloves; on the back the air hose and the filter tank |
| Trousers | the legs with their dark seams, and the belt on the waist |
| Boots | the bottom two rows of the legs and the soles: the orange band |
| Head | nothing |

The game draws an armour layer over the body, one pixel out for the jacket and the boots and half a pixel out for the
trousers, so the suit is a little wider than the player, as a suit over clothes is.

## Its pictures

The suit is six pictures: the two armour layers (the jacket with the boots, and the trousers; 64 x 32), the three
pieces' icons (16 x 16) and the dead man's skin (64 x 64). `pack/suit-textures.cjs` computes every one of them from
the numbers written in it, into `pack/textures/`. It reads no picture and no other file, so nothing in them is traced
or sampled from another suit. The same script gives the same bytes, and it is the only source of the suit's look.

`pack/suit.test.cjs` runs the script with every read refused and holds the kept pictures to what it writes; with the
pack tool it also builds the pack and checks that the suit pictures of both editions are those.


![The suit, front and back, on a player whose face is a grey stand-in](pictures/hazmat/suit-front-back.png)

![The dead man in it, front and back, with the hood and the visor](pictures/hazmat/dead-man.png)

![The three icons, enlarged](pictures/hazmat/icons.png)

### In the pack and on the piece

The suit uses the platform's armour look, which the pack tool supports:

- the pack description has an `equipment` entry `hazmat` with the two layers above, and three `items`
  (`hazmat_jacket`, `hazmat_trousers`, `hazmat_boots`, on their leather base items) with
  `"wear": { "slot": "chest" | "legs" | "feet", "equipment": "hazmat" }`, their icons (above) and their names in four
  languages. They belong to the game's half of the pack (the lobby's players wear no suit);
- each piece has `equippable` with its slot and `asset_id = backrooms_demo:hazmat` (not dispensable, not swappable, no
  damage on hurt), the pack item as its `item_model`, and no dye. The earlier dyed leather is gone;
- Java draws the equipment asset on the body. Bedrock gets the same two pictures through the pack tool's attachables on
  vanilla's armour shapes, and the item's own icon; the engine translates, so there is no Bedrock-only variant;
- not yet seen on a real client.

## It stays on

How servers give players armour they cannot take off (sources, nothing copied):

- **Curse of Binding**, the vanilla rule: an armour piece whose enchantments carry `prevent_armor_change` stays in its
  slot for a survival or adventure player against a click, a shift-click, a number key, Q and a swap
  ([Minecraft Wiki, Curse of Binding](https://minecraft.wiki/w/Curse_of_Binding)). The client knows the rule, so the
  piece never flickers out and back and the server sends nothing. The engine enforces it.
- **Cancelling inventory clicks** on the armour slots (Paper's `InventoryClickEvent`, as minigame plugins do): it works
  only on the server, so the client first moves the piece and the server then puts it back: a flicker and extra
  packets. Not used: Binding already covers every way, without a packet.
- **The equipment asset** for the look (`equippable.asset_id` and `assets/<namespace>/equipment/<name>.json`, since Java
  1.21.4; [Minecraft Wiki, Equipment](https://minecraft.wiki/w/Equipment)), the way custom-armour plugins ship
  armour of their own. Used now (above).

What the suit is besides:

- **It protects nothing**: its armour points are taken away (an empty `attribute_modifiers`), so the game's dangers hurt
  as much as before and no armour bar appears.
- **It never wears out** (`unbreakable`) and does not shine (`enchantment_glint_override` false).
- **It is kept through a fall and a respawn**, since the game keeps the inventory (`keep_inventory`).
- **A creative player** (staff) can take it off, as vanilla allows.
- **When he arrives** in the game it is put on, piece by piece, only where a slot does not hold it yet; **when his part
  of the game ends** (he leaves, or goes back to the lobby's world in one server) it is taken off, and his next arrival
  puts it on again. The game gives no other armour, so no slot ever held anything else.

Packets: three slots when he arrives (and the usual equipment of a player to those who see him). Nothing per tick.

## Its words

Each piece is described like every item (`items-and-inventory.md`): its name and two lines. The vanilla lines the game
adds ("Curse of Binding", "Unbreakable"; "Dyed" has no line any more, the suit is not dyed) are hidden
(`set-tooltip-display`), as every line the game adds by itself is
(`items-and-inventory.md`). The piece's own "Use:" line says why it stays on ("Stays on all run."), so "Curse of
Binding" is not needed for that.

| | Jacket | Trousers | Boots |
| --- | --- | --- | --- |
| en | Hazmat Jacket | Hazmat Trousers | Hazmat Boots |
| fr | Veste anti-contamination | Pantalon anti-contamination | Bottes anti-contamination |
| es | Chaqueta de protección | Pantalón de protección | Botas de protección |
| tr | Hazmat Ceketi | Hazmat Pantolonu | Hazmat Botları |

| | Flavour | Use |
| --- | --- | --- |
| en | Stiff yellow rubber, and too warm. | Stays on all run. It stops no blow. |
| fr | Du caoutchouc jaune, raide et chaud. | Reste sur toi. N'arrête aucun coup. |
| es | Goma amarilla, rígida y calurosa. | No se quita. No para ningún golpe. |
| tr | Sert, sarı bir lastik; fazla sıcak. | Hep üstünde kalır. Darbeyi durdurmaz. |

## Where it is built

| What | Where |
| --- | --- |
| the pieces and their rules | `backrooms-demo/src/suit.rs` |
| putting it on and taking it off | `backrooms-demo/src/game/suit.rs`, called from `flow::joined_with` and `events::leave_game` |
| the component bytes that have no typed setter | `backrooms-demo/src/components.rs` |
| the suit's look in the pack (equipment, the three wear items), in the game's half | `backrooms-demo/pack/backrooms-demo-pack.json`, `backrooms-demo-split.json` |
| the armour layers, the three icons and the dead man's skin | `backrooms-demo/pack/suit-textures.cjs` |
