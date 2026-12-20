//! Sign block entity implementation.
//!
//! Signs store text on both front and back sides, along with color and glow
//! information.

use std::array;
use std::sync::{Arc, Weak};

use simdnbt::borrow::{
    BaseNbtCompound as BorrowedNbtCompound, NbtCompound as BorrowedNbtCompoundView,
};
use simdnbt::owned::{NbtCompound, NbtList};
use text_components::{TextComponent, content::Content};
use uuid::Uuid;

use steel_registry::block_entity_type::BlockEntityTypeRef;
use steel_registry::data_components::vanilla_components::{
    SIGN_TEXT_BACK, SIGN_TEXT_FRONT, SignText as SignTextComponent, WAXED,
};
use steel_registry::sound_event::SoundEventRef;
use steel_registry::sound_events::{
    BLOCK_HANGING_SIGN_WAXED_INTERACT_FAIL, BLOCK_SIGN_WAXED_INTERACT_FAIL,
};
use steel_registry::{DyeColor, vanilla_block_entity_types};
use steel_utils::nbt::NbtNumeric as _;
use steel_utils::nbt::NbtValueInput as _;
use steel_utils::{
    BlockPos, BlockStateId, DowncastType, DowncastTypeKey, locks::SyncMutex, types::SignTextSlot,
};

use steel_kernel::block_entity::{
    BlockEntity, BlockEntityBase, EditableSign, ImplicitComponentGetter, SignText,
};
use steel_kernel::entity::Entity;
use steel_kernel::world::World;

/// Maximum distance (in blocks) a player can be from a sign while editing.
/// If they move further away, the edit lock is released.
const MAX_EDIT_DISTANCE: f64 = 4.0;

/// Sign block entity.
///
/// Stores text on both front and back sides of the sign.
pub struct SignBlockEntity {
    base: BlockEntityBase,
    sign: SyncMutex<SignState>,
}

struct SignState {
    /// Text on the front side.
    front_text: SignText,
    /// Text on the back side.
    back_text: SignText,
    /// Whether the sign is waxed (prevents editing).
    is_waxed: bool,
    /// UUID of the player currently allowed to edit this sign.
    /// Used to prevent multiple players from editing simultaneously.
    player_who_may_edit: Option<Uuid>,
}

// SAFETY: This key identifies Steel's shared sign implementation for both sign
// registry entries, rather than either registry entry itself.
unsafe impl DowncastType for SignBlockEntity {
    const TYPE_KEY: DowncastTypeKey = DowncastTypeKey::new("steel:block_entity/sign");
}

impl SignBlockEntity {
    /// Creates a new sign block entity.
    #[must_use]
    pub fn new(level: Weak<World>, pos: BlockPos, state: BlockStateId) -> Self {
        Self::with_type(level, &vanilla_block_entity_types::SIGN, pos, state)
    }

    /// Creates a new hanging sign block entity.
    #[must_use]
    pub fn new_hanging(level: Weak<World>, pos: BlockPos, state: BlockStateId) -> Self {
        Self::with_type(level, &vanilla_block_entity_types::HANGING_SIGN, pos, state)
    }

    /// Creates a sign block entity with a specific type.
    #[must_use]
    pub fn with_type(
        level: Weak<World>,
        block_entity_type: BlockEntityTypeRef,
        pos: BlockPos,
        state: BlockStateId,
    ) -> Self {
        Self {
            base: BlockEntityBase::new(block_entity_type, level, pos, state),
            sign: SyncMutex::new(SignState {
                front_text: SignText::new(),
                back_text: SignText::new(),
                is_waxed: false,
                player_who_may_edit: None,
            }),
        }
    }

    /// Checks if another player (not the given one) is currently editing this sign.
    #[must_use]
    pub fn is_other_player_editing(&self, player_uuid: Uuid) -> bool {
        self.sign
            .lock()
            .player_who_may_edit
            .is_some_and(|editor| editor != player_uuid)
    }

    /// Returns the sound event to play when a player fails to interact with this waxed sign.
    #[must_use]
    pub fn sign_interaction_failed_sound_event(&self) -> SoundEventRef {
        if self.base.block_entity_type() == &vanilla_block_entity_types::HANGING_SIGN {
            &BLOCK_HANGING_SIGN_WAXED_INTERACT_FAIL
        } else {
            &BLOCK_SIGN_WAXED_INTERACT_FAIL
        }
    }
}

impl EditableSign for SignBlockEntity {
    fn get_player_who_may_edit(&self) -> Option<Uuid> {
        self.sign.lock().player_who_may_edit
    }

    fn set_player_who_may_edit(&self, player: Option<Uuid>) {
        self.sign.lock().player_who_may_edit = player;
    }

    fn get_text(&self, slot: SignTextSlot) -> SignText {
        let sign = self.sign.lock();
        if slot.is_front() {
            sign.front_text.clone()
        } else {
            sign.back_text.clone()
        }
    }

    fn is_waxed(&self) -> bool {
        self.sign.lock().is_waxed
    }

    fn wax(&self) -> bool {
        let mut sign = self.sign.lock();
        if sign.is_waxed {
            return false;
        }
        sign.is_waxed = true;
        true
    }

    fn set_glowing(&self, slot: SignTextSlot, glowing: bool) -> bool {
        let mut sign = self.sign.lock();
        let text = if slot.is_front() {
            &mut sign.front_text
        } else {
            &mut sign.back_text
        };
        if text.has_glowing_text == glowing {
            return false;
        }
        text.has_glowing_text = glowing;
        true
    }

    fn set_color(&self, slot: SignTextSlot, color: DyeColor) -> bool {
        let mut sign = self.sign.lock();
        let text = if slot.is_front() {
            &mut sign.front_text
        } else {
            &mut sign.back_text
        };
        if text.color == color {
            return false;
        }
        text.color = color;
        true
    }

    fn set_text(&self, text: SignText, slot: SignTextSlot) {
        let mut sign = self.sign.lock();
        if slot.is_front() {
            sign.front_text = text;
        } else {
            sign.back_text = text;
        }
    }
}

impl BlockEntity for SignBlockEntity {
    fn as_editable_sign(&self) -> Option<&dyn EditableSign> {
        Some(self)
    }

    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn load_additional(&self, nbt: &BorrowedNbtCompound<'_>) {
        // Convert to NbtCompound view for accessing methods
        let nbt_view: BorrowedNbtCompoundView<'_, '_> = nbt.into();
        let mut sign = self.sign.lock();

        // Load front text
        if let Some(front_nbt) = nbt_view.compound("front_text") {
            sign.front_text.load(front_nbt);
        }

        // Load back text
        if let Some(back_nbt) = nbt_view.compound("back_text") {
            sign.back_text.load(back_nbt);
        }

        // Load waxed state
        if let Some(waxed) = nbt_view.byte_value("is_waxed") {
            sign.is_waxed = waxed != 0;
        }
    }

    fn apply_implicit_components(&self, components: &mut ImplicitComponentGetter<'_>) {
        let mut sign = self.sign.lock();
        sign.front_text = SignText::from_component(components.get(SIGN_TEXT_FRONT).as_ref());
        sign.back_text = SignText::from_component(components.get(SIGN_TEXT_BACK).as_ref());
        sign.is_waxed = components.get(WAXED).is_some();
    }

    fn save_additional(&self, nbt: &mut NbtCompound) {
        let sign = self.sign.lock();
        // Save front text
        let mut front_nbt = NbtCompound::new();
        sign.front_text.save(&mut front_nbt);
        nbt.insert("front_text", front_nbt);

        // Save back text
        let mut back_nbt = NbtCompound::new();
        sign.back_text.save(&mut back_nbt);
        nbt.insert("back_text", back_nbt);

        // Save waxed state
        nbt.insert("is_waxed", i8::from(sign.is_waxed));
    }

    fn get_update_tag(&self) -> Option<NbtCompound> {
        // Send full sign data to client
        let mut nbt = NbtCompound::new();
        self.save_additional(&mut nbt);
        Some(nbt)
    }

    fn tick(&self, world: &Arc<World>) {
        // Clear the edit lock if the editing player is too far away or gone
        let editor_uuid = self.sign.lock().player_who_may_edit;
        let Some(editor_uuid) = editor_uuid else {
            return;
        };
        let should_clear = world
            .players
            .get_by_uuid(&editor_uuid)
            .is_none_or(|player| {
                let pos = self.get_block_pos();
                let player_pos = player.position();
                let dx = player_pos.x - f64::from(pos.0.x) - 0.5;
                let dy = player_pos.y - f64::from(pos.0.y) - 0.5;
                let dz = player_pos.z - f64::from(pos.0.z) - 0.5;
                let distance_sq = dx * dx + dy * dy + dz * dz;
                distance_sq > MAX_EDIT_DISTANCE * MAX_EDIT_DISTANCE
            });

        if should_clear {
            let mut sign = self.sign.lock();
            if sign.player_who_may_edit == Some(editor_uuid) {
                sign.player_who_may_edit = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{array, io::Cursor, sync::Arc};

    use simdnbt::borrow::read_tag;
    use simdnbt::owned::{NbtCompound, NbtList, NbtTag};
    use text_components::{Modifier as _, TextComponent};
    use uuid::Uuid;

    use steel_registry::{
        init_vanilla_registry, item_stack::ItemStack, vanilla_blocks, vanilla_items,
    };
    use steel_utils::{BlockPos, translations, types::SignTextSlot};

    use super::{DyeColor, SIGN_TEXT_FRONT, SignBlockEntity, SignText, SignTextComponent, WAXED};
    use steel_kernel::block_entity::{BlockEntity as _, EditableSign as _};
    use steel_kernel::test_support::fresh_test_world;
    use steel_kernel::test_support::internals;

    #[test]
    fn plain_sign_lines_save_as_a_string_list() {
        let mut text = SignText::new();
        text.messages = array::from_fn(|index| TextComponent::plain(index.to_string()));

        let mut nbt = NbtCompound::new();
        text.save(&mut nbt);

        assert_eq!(
            nbt.get("messages"),
            Some(&NbtTag::List(NbtList::String(vec![
                "0".into(),
                "1".into(),
                "2".into(),
                "3".into(),
            ])))
        );
    }

    #[test]
    fn mixed_sign_lines_round_trip_through_the_component_codec() {
        let mut expected = SignText::new();
        expected.messages[0] = TextComponent::plain("plain");
        expected.messages[1] = TextComponent::plain("styled").bold(true);

        let mut nbt = NbtCompound::new();
        expected.save(&mut nbt);
        assert!(matches!(
            nbt.get("messages"),
            Some(NbtTag::List(NbtList::Compound(_)))
        ));

        let mut bytes = Vec::new();
        NbtTag::Compound(nbt).write(&mut bytes);
        let borrowed = read_tag(&mut Cursor::new(bytes.as_slice()))
            .expect("saved sign text should be valid NBT");
        let borrowed_tag = borrowed.as_tag();
        let compound = borrowed_tag
            .compound()
            .expect("saved sign text should be a compound");

        let mut decoded = SignText::new();
        decoded.load(compound);

        assert_eq!(decoded.messages, expected.messages);
        assert_eq!(decoded.color, expected.color);
        assert_eq!(decoded.has_glowing_text, expected.has_glowing_text);
    }

    #[test]
    fn styled_plain_text_is_editable_but_translations_are_not() {
        let mut text = SignText::new();
        text.messages[0] = TextComponent::plain("styled").bold(true);
        assert!(text.has_editable_text());

        text.messages[1] = TextComponent::translated(translations::BLOCK_MINECRAFT_STONE.msg());
        assert!(!text.has_editable_text());
    }

    #[test]
    fn placed_sign_takes_text_and_wax_from_item_components() {
        init_vanilla_registry();
        let world_fixture = fresh_test_world("sign_item_components");
        let world = &world_fixture.world;
        let pos = BlockPos::new(0, 64, 0);
        let sign = SignBlockEntity::new(
            Arc::downgrade(world),
            pos,
            vanilla_blocks::OAK_SIGN.default_state(),
        );

        let mut messages = array::from_fn(|_| TextComponent::new());
        messages[0] = TextComponent::plain("front");
        let mut item = ItemStack::new(&vanilla_items::OAK_SIGN);
        item.set(
            SIGN_TEXT_FRONT,
            SignTextComponent::new(messages.clone(), None, DyeColor::Red, true),
        );
        item.set(WAXED, ());

        sign.apply_components_from_item_stack(&item);

        let front = sign.get_text(SignTextSlot::Front);
        assert_eq!(front.messages, messages);
        assert_eq!(front.color, DyeColor::Red);
        assert!(front.has_glowing_text);
        assert!(!sign.get_text(SignTextSlot::Back).has_message());
        assert!(sign.is_waxed());
        assert!(!internals::stored_components(sign.base()).has(SIGN_TEXT_FRONT));
        assert!(!internals::stored_components(sign.base()).has(WAXED));
    }

    #[test]
    fn sign_tick_releases_state_before_player_lookup_and_editor_clear() {
        init_vanilla_registry();
        let world_fixture = fresh_test_world("sign_editor_clear");
        let world = &world_fixture.world;
        let sign = SignBlockEntity::new(
            Arc::downgrade(world),
            BlockPos::new(8, 64, 8),
            vanilla_blocks::OAK_SIGN.default_state(),
        );
        sign.set_player_who_may_edit(Some(Uuid::from_u128(1)));

        sign.tick(world);
        assert_eq!(sign.get_player_who_may_edit(), None);
    }

    #[test]
    fn set_color_updates_color_and_reports_change() {
        init_vanilla_registry();
        let world_fixture = fresh_test_world("sign_set_color");
        let world = &world_fixture.world;
        let sign = SignBlockEntity::new(
            Arc::downgrade(world),
            BlockPos::new(0, 64, 0),
            vanilla_blocks::OAK_SIGN.default_state(),
        );

        assert_eq!(sign.get_text(SignTextSlot::Front).color, DyeColor::Black);
        assert!(sign.set_color(SignTextSlot::Front, DyeColor::Blue));
        assert_eq!(sign.get_text(SignTextSlot::Front).color, DyeColor::Blue);
        assert!(!sign.set_color(SignTextSlot::Front, DyeColor::Blue));

        assert_eq!(sign.get_text(SignTextSlot::Back).color, DyeColor::Black);
        assert!(sign.set_color(SignTextSlot::Back, DyeColor::Red));
        assert_eq!(sign.get_text(SignTextSlot::Back).color, DyeColor::Red);
    }
}
