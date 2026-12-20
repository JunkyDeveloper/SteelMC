//! Sign text data and the sign-editing capability used by packet handlers and sign applicators.

use std::array;

use simdnbt::borrow::NbtCompound as BorrowedNbtCompoundView;
use simdnbt::owned::{NbtCompound, NbtList};
use text_components::{TextComponent, content::Content};
use uuid::Uuid;

use steel_registry::DyeColor;
use steel_registry::data_components::vanilla_components::SignText as SignTextComponent;
use steel_utils::nbt::NbtNumeric as _;
use steel_utils::nbt::NbtValueInput as _;
use steel_utils::types::SignTextSlot;

use super::BlockEntity;

/// Number of text lines on each side of a sign.
pub const SIGN_LINES: usize = 4;

/// Text and styling for one side of a sign.
#[derive(Debug, Clone)]
pub struct SignText {
    /// The 4 lines of text (raw, unfiltered).
    pub messages: [TextComponent; SIGN_LINES],
    /// Text color (dye color applied to the sign).
    pub color: DyeColor,
    /// Whether the text has a glowing effect (from glow ink sac).
    pub has_glowing_text: bool,
}

impl Default for SignText {
    fn default() -> Self {
        Self::new()
    }
}

impl SignText {
    /// Creates a new empty sign text with default color (black) and no glow.
    #[must_use]
    pub fn new() -> Self {
        Self {
            messages: array::from_fn(|_| TextComponent::new()),
            color: DyeColor::Black,
            has_glowing_text: false,
        }
    }

    /// Gets a message line by index.
    #[must_use]
    pub fn get_message(&self, index: usize) -> Option<&TextComponent> {
        self.messages.get(index)
    }

    /// Sets a message line by index.
    pub fn set_message(&mut self, index: usize, message: TextComponent) {
        if index < SIGN_LINES {
            self.messages[index] = message;
        }
    }

    /// Checks if any line has text content.
    #[must_use]
    pub fn has_message(&self) -> bool {
        self.messages.iter().any(|msg| {
            // Check if the text component has any actual content
            match &msg.content {
                Content::Text { text } => !text.is_empty(),
                _ => true, // Translations, etc. count as having a message
            }
        })
    }

    /// Builds sign text from an item's `sign_text_front`/`sign_text_back`
    /// component. Filtered messages are dropped: Steel has no text filtering.
    #[must_use]
    pub fn from_component(component: Option<&SignTextComponent>) -> Self {
        component.map_or_else(Self::new, |component| Self {
            messages: component.messages.clone(),
            color: component.color,
            has_glowing_text: component.has_glowing_text,
        })
    }

    /// Returns whether the sign editor can edit every line, i.e. all lines are
    /// plain text. Styling is ignored; translations, scores, etc. are not editable.
    #[must_use]
    pub fn has_editable_text(&self) -> bool {
        self.messages
            .iter()
            .all(|msg| matches!(msg.content, Content::Text { .. }))
    }

    /// Loads sign text from borrowed NBT.
    pub fn load(&mut self, nbt: BorrowedNbtCompoundView<'_, '_>) {
        if let Some(messages) = nbt.list("messages") {
            let tags = messages.to_owned().as_nbt_tags();
            let messages = tags
                .iter()
                .map(TextComponent::from_nbt)
                .collect::<Option<Vec<_>>>();
            if let Some(messages) = messages
                && let Ok(messages) = <[TextComponent; SIGN_LINES]>::try_from(messages)
            {
                self.messages = messages;
            }
        }

        // Load color
        if let Some(color_str) = nbt.string("color") {
            self.color =
                DyeColor::from_serialized_name(&color_str.to_str()).unwrap_or(DyeColor::Black);
        }

        // Load glow
        if let Some(glow) = nbt.get("has_glowing_text").and_then(|tag| tag.codec_bool()) {
            self.has_glowing_text = glow;
        }
    }

    /// Saves sign text to NBT.
    pub fn save(&self, nbt: &mut NbtCompound) {
        nbt.insert(
            "messages",
            NbtList::from(
                self.messages
                    .iter()
                    .map(TextComponent::to_codec_nbt)
                    .collect::<Vec<_>>(),
            ),
        );

        // Save color
        nbt.insert("color", self.color.serialized_name());

        // Save glow
        nbt.insert("has_glowing_text", i8::from(self.has_glowing_text));
    }
}

/// Text editing surface of vanilla `SignBlockEntity`.
///
/// Implemented by sign block entities so editor packets and sign applicators
/// work without naming the concrete content type.
pub trait EditableSign: BlockEntity {
    /// Returns the player currently allowed to edit this sign.
    fn get_player_who_may_edit(&self) -> Option<Uuid>;

    /// Sets the player allowed to edit this sign.
    fn set_player_who_may_edit(&self, player: Option<Uuid>);

    /// Returns a copy of the text on `slot`'s side.
    fn get_text(&self, slot: SignTextSlot) -> SignText;

    /// Replaces the text on `slot`'s side.
    fn set_text(&self, text: SignText, slot: SignTextSlot);

    /// Returns whether this sign is waxed.
    fn is_waxed(&self) -> bool;

    /// Waxes this sign, returning whether its state changed.
    fn wax(&self) -> bool;

    /// Sets whether `slot`'s text glows, returning whether its state changed.
    fn set_glowing(&self, slot: SignTextSlot, glowing: bool) -> bool;

    /// Sets `slot`'s text color, returning whether its state changed.
    fn set_color(&self, slot: SignTextSlot, color: DyeColor) -> bool;
}
