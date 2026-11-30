//! Data components as the network writes them: the bytes `item-stack.set-component` takes. The
//! server reads a value with its own codec and drops one it cannot read without a word, so each
//! encoding here has a test with its bytes.

/// A VarInt, as the protocol writes a length.
pub fn write_var_int(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let byte = u8::try_from(value & 0x7F).unwrap_or(0);
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// A string: its UTF-8 length as a VarInt, then its bytes.
pub fn write_string(out: &mut Vec<u8>, text: &str) {
    write_var_int(out, u32::try_from(text.len()).unwrap_or(0));
    out.extend_from_slice(text.as_bytes());
}

/// The `item_model` component: the id of an item definition in a resource pack, `<namespace>:<name>`
/// for `assets/<namespace>/items/<name>.json`.
#[must_use]
pub fn item_model(model: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(model.len() + 2);
    write_string(&mut out, model);
    out
}

/// The `tooltip_style` component: one identifier, `<namespace>:<name>`, a string as the item model
/// is. The client draws the item's description box from the pack's sprites
/// `<namespace>:tooltip/<name>_background` and `_frame`.
#[must_use]
pub fn tooltip_style(style: &str) -> Vec<u8> {
    item_model(style)
}

/// The `enchantment_glint_override` component: one Boolean, whether the item shines.
#[must_use]
pub fn glint_override(shines: bool) -> Vec<u8> {
    vec![u8::from(shines)]
}

/// The `attribute_modifiers` component with no modifier: an empty list (its length, 0). Set on
/// armour, it takes away the base item's armour points: the piece protects nothing.
#[must_use]
pub fn no_attribute_modifiers() -> Vec<u8> {
    vec![0]
}

/// A block position as the network writes it: one Long, X in the top 26 bits, Z in the next 26
/// and Y in the low 12, each in two's complement.
#[must_use]
pub fn block_pos(x: i32, y: i32, z: i32) -> i64 {
    ((i64::from(x) & 0x3FF_FFFF) << 38)
        | ((i64::from(z) & 0x3FF_FFFF) << 12)
        | (i64::from(y) & 0xFFF)
}

/// The `lodestone_tracker` component: its target, an optional global position (present:
/// a Boolean; the dimension's key as a string; the block position as one big-endian Long), then
/// `tracked`, a Boolean, here false. A compass with it points at the block whenever its holder is
/// in that dimension, where a plain compass spins; untracked, the server never takes the target
/// away for want of a lodestone there.
#[must_use]
pub fn lodestone_tracker(dimension: &str, (x, y, z): (i32, i32, i32)) -> Vec<u8> {
    let mut out = Vec::with_capacity(dimension.len() + 11);
    out.push(1);
    write_string(&mut out, dimension);
    out.extend_from_slice(&block_pos(x, y, z).to_be_bytes());
    out.push(0);
    out
}

/// The `unbreakable` component: it has no field, so its value is empty.
#[must_use]
pub const fn unbreakable() -> Vec<u8> {
    Vec::new()
}

/// A component that is one number, as a var int: `max_damage`, `damage`, `max_stack_size`
/// (the umbrella's wear).
#[must_use]
pub fn var_int(value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    write_var_int(&mut out, value);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server's item model codec reads one string: the length as a VarInt, then UTF-8.
    #[test]
    fn the_item_model_is_a_string_with_its_length_first() {
        let mut want = vec![20];
        want.extend_from_slice(b"backrooms_demo:juice");
        assert_eq!(item_model("backrooms_demo:juice"), want);
        let long = "a".repeat(200);
        let bytes = item_model(&long);
        assert_eq!(&bytes[..2], &[0xC8, 0x01], "200 as a VarInt");
        assert_eq!(bytes.len(), 202);
    }

    /// A description box is named by one identifier, written like any string.
    #[test]
    fn the_tooltip_style_is_one_identifier() {
        let mut want = vec![26];
        want.extend_from_slice(b"minecraft:backrooms_supply");
        assert_eq!(tooltip_style("minecraft:backrooms_supply"), want);
    }

    /// A block position is one Long: X in the top 26 bits, Z in the next 26, Y in the
    /// low 12, each in two's complement.
    #[test]
    fn a_block_position_packs_into_one_long() {
        assert_eq!(block_pos(1, 2, 3), (1 << 38) | (3 << 12) | 2);
        assert_eq!(block_pos(-1, -1, -1), -1);
        assert_eq!(block_pos(0, -64, 0), 0xFC0);
        assert_eq!(block_pos(-2, 70, 5), (0x3FF_FFFE << 38) | (5 << 12) | 70);
    }

    /// The lodestone tracker names its target (present: true; the dimension's key; the
    /// packed position) and is not tracked, so the server keeps it with no lodestone there.
    #[test]
    fn a_lodestone_tracker_is_a_present_global_position_not_tracked() {
        let bytes = lodestone_tracker("minecraft:overworld", (1, 2, 3));
        let mut want = vec![1, 19];
        want.extend_from_slice(b"minecraft:overworld");
        want.extend_from_slice(&block_pos(1, 2, 3).to_be_bytes());
        want.push(0);
        assert_eq!(bytes, want);
    }

    #[test]
    fn the_glint_the_attributes_and_unbreakable_are_one_byte_or_none() {
        assert_eq!(glint_override(false), vec![0]);
        assert_eq!(glint_override(true), vec![1]);
        assert_eq!(no_attribute_modifiers(), vec![0]);
        assert!(unbreakable().is_empty());
    }
}
