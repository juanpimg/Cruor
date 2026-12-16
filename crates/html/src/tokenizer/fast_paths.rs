//! Bulk fast paths for tag names, attribute names and quoted attribute values.
//! They perform the same transitions as the per-code-point arms, only faster.

use super::*;
use crate::input_stream::is_ascii_whitespace;

impl Tokenizer {
    /// Appends a run of already-validated ASCII code points to `dst`. `lowercase`
    /// performs the ASCII lowercase folding of tag/attribute-name states.
    /// UTF-16 twin of `append_ascii_run` for attribute values.
    fn append_ascii_run_u16(dst: &mut Vec<u16>, units: &[u32]) {
        dst.reserve(units.len());
        dst.extend(units.iter().map(|&cp| cp as u16));
    }

    fn append_ascii_run(dst: &mut String, units: &[u32], lowercase: bool) {
        if units.is_empty() {
            return;
        }
        dst.reserve(units.len());
        let mut buffer = [0u8; 64];
        for chunk in units.chunks(64) {
            for (slot, &cp) in buffer.iter_mut().zip(chunk) {
                let byte = cp as u8;
                *slot = if lowercase {
                    byte.to_ascii_lowercase()
                } else {
                    byte
                };
            }
            let bytes = &buffer[..chunk.len()];
            dst.push_str(std::str::from_utf8(bytes).expect("validated ASCII run"));
        }
    }

    /// Executes a single state transition of the 84-state HTML Tokenizer.
    /// Bulk-consumes the common character runs of tag/attribute tokenization.
    ///
    /// The per-code-point state machine is required for correctness on arbitrary input, but
    /// real documents spend most of their non-text bytes spelling tag and attribute names:
    /// this function scans those runs in a tight loop and then performs the *same* state
    /// transition the per-character arm would have taken for the delimiter. Any character
    /// that needs per-character handling (NUL, character-reference `&`, quotes, `=`...) is
    /// left to the state machine; the observable tokens, parse errors and positions are
    /// identical (validated by the html5lib tokenizer/tree-construction gates).
    pub(super) fn fast_character_run(&mut self) -> bool {
        match self.state {
            TokenizerState::TagName => self.fast_tag_name_run(),
            TokenizerState::BeforeAttributeName => self.fast_before_attribute_name_run(),
            TokenizerState::AttributeName => self.fast_attribute_name_run(),
            TokenizerState::BeforeAttributeValue => self.fast_before_attribute_value_run(),
            TokenizerState::AttributeValueDoubleQuoted => self.fast_attribute_value_run(0x22),
            TokenizerState::AttributeValueSingleQuoted => self.fast_attribute_value_run(0x27),
            TokenizerState::TagOpen => self.fast_tag_open_run(false),
            TokenizerState::EndTagOpen => self.fast_tag_open_run(true),
            _ => false,
        }
    }

    /// Fuses `tag open`/`end tag open` with the following tag-name scan.
    ///
    /// The per-character state machine would use 2-3 steps for the `<name` prefix; here the
    /// first alphabetic character creates the pending tag and the bulk tag-name scan runs
    /// immediately. Non-alphabetic first characters (comments, `?`, bogus tags) fall back to
    /// the state machine unchanged.
    pub(super) fn fast_tag_open_run(&mut self, end_tag: bool) -> bool {
        let Some(&cp) = self.input.get(self.pos) else {
            return false;
        };
        if !((cp as u8).is_ascii_alphabetic() && cp <= 0x7F) {
            return false;
        }
        self.pending_tag = Some(if end_tag {
            PendingTag::new_end()
        } else {
            PendingTag::new_start()
        });
        self.pos += 1;
        self.current_cp = Some(cp);
        if let Some(tag) = self.pending_tag.as_mut() {
            tag.name.push(if (0x41..=0x5A).contains(&cp) {
                (cp + 0x20) as u8 as char
            } else {
                cp as u8 as char
            });
        }
        self.state = TokenizerState::TagName;
        let _ = self.fast_tag_name_run();
        true
    }

    pub(super) fn fast_tag_name_run(&mut self) -> bool {
        let start = self.pos;
        let mut index = start;
        while index < self.input.len() {
            let cp = self.input[index];
            if cp < 0x80 && !is_ascii_whitespace(cp) && !matches!(cp, 0x2F | 0x3E | 0x00) {
                let run_start = index;
                while index < self.input.len() {
                    let cp = self.input[index];
                    if cp >= 0x80 || is_ascii_whitespace(cp) || matches!(cp, 0x2F | 0x3E | 0x00) {
                        break;
                    }
                    index += 1;
                }
                if let Some(tag) = self.pending_tag.as_mut() {
                    Self::append_ascii_run(&mut tag.name, &self.input[run_start..index], true);
                }
                continue;
            }
            match cp {
                cp if is_ascii_whitespace(cp) => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.state = TokenizerState::BeforeAttributeName;
                    return true;
                }
                0x2F => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.state = TokenizerState::SelfClosingStartTag;
                    return true;
                }
                0x3E => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.state = TokenizerState::Data;
                    self.emit_current_tag();
                    return true;
                }
                0x00 => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.record_error(ParseErrorCode::UnexpectedNullCharacter);
                    if let Some(tag) = self.pending_tag.as_mut() {
                        tag.name.push('\u{FFFD}');
                    }
                    index += 1;
                }
                cp => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    if let Some(tag) = self.pending_tag.as_mut() {
                        Self::push_cp_to_string(&mut tag.name, cp);
                    }
                    index += 1;
                }
            }
        }
        self.pos = index;
        if index > start {
            self.current_cp = self.input.get(index - 1).copied();
        }
        index > start
    }

    /// Bulk `before attribute name`: skips whitespace and starts the next
    /// attribute directly in the attribute-name fast path.
    pub(super) fn fast_before_attribute_name_run(&mut self) -> bool {
        let start = self.pos;
        let mut index = start;
        while index < self.input.len() && is_ascii_whitespace(self.input[index]) {
            index += 1;
        }
        if index >= self.input.len() {
            if index > start {
                self.pos = index;
                self.current_cp = self.input.get(index - 1).copied();
                return true;
            }
            return false;
        }
        let cp = self.input[index];
        self.pos = index + 1;
        self.current_cp = Some(cp);
        if cp == 0x2F {
            self.state = TokenizerState::SelfClosingStartTag;
            return true;
        }
        if cp == 0x3E {
            self.state = TokenizerState::Data;
            self.emit_current_tag();
            return true;
        }
        if cp == 0x3D {
            self.record_error(ParseErrorCode::UnexpectedEqualsSignBeforeAttributeName);
            if let Some(tag) = self.pending_tag.as_mut() {
                tag.start_new_attribute(&mut self.errors);
                tag.current_attr_name.push('=');
            }
            self.state = TokenizerState::AttributeName;
            let _ = self.fast_attribute_name_run();
            return true;
        }
        if let Some(tag) = self.pending_tag.as_mut() {
            tag.start_new_attribute(&mut self.errors);
        }
        match cp {
            0x00 => {
                self.record_error(ParseErrorCode::UnexpectedNullCharacter);
                if let Some(tag) = self.pending_tag.as_mut() {
                    tag.current_attr_name.push('\u{FFFD}');
                }
            }
            cp @ (0x22 | 0x27 | 0x3C) => {
                self.record_error(ParseErrorCode::UnexpectedCharacterInAttributeName);
                if let Some(tag) = self.pending_tag.as_mut() {
                    Self::push_cp_to_string(&mut tag.current_attr_name, cp);
                }
            }
            // Ordinary first character: leave `pos` on it and let the bulk
            // attribute-name run append the whole name (including this
            // character, with ASCII lowercasing) in one reserved copy instead
            // of a single-char push followed by a growing reserve. The bulk
            // run applies the identical transitions for the delimiter that
            // ends the name.
            _ => {
                self.pos = index;
                self.current_cp = Some(cp);
                self.state = TokenizerState::AttributeName;
                let _ = self.fast_attribute_name_run();
                return true;
            }
        }
        self.state = TokenizerState::AttributeName;
        let _ = self.fast_attribute_name_run();
        true
    }

    /// Bulk `before attribute value`: skips whitespace and, for a quoted value,
    /// consumes the opening quote and the value run in the same step.
    pub(super) fn fast_before_attribute_value_run(&mut self) -> bool {
        let start = self.pos;
        let mut index = start;
        while index < self.input.len() && is_ascii_whitespace(self.input[index]) {
            index += 1;
        }
        if index >= self.input.len() {
            if index > start {
                self.pos = index;
                self.current_cp = self.input.get(index - 1).copied();
                return true;
            }
            return false;
        }
        let cp = self.input[index];
        match cp {
            0x22 | 0x27 => {
                self.pos = index + 1;
                self.current_cp = Some(cp);
                self.state = if cp == 0x22 {
                    TokenizerState::AttributeValueDoubleQuoted
                } else {
                    TokenizerState::AttributeValueSingleQuoted
                };
                let _ = self.fast_attribute_value_run(cp);
                true
            }
            _ => {
                if index > start {
                    self.pos = index;
                    self.current_cp = self.input.get(index - 1).copied();
                }
                false
            }
        }
    }

    pub(super) fn fast_attribute_name_run(&mut self) -> bool {
        let start = self.pos;
        let mut index = start;
        while index < self.input.len() {
            let cp = self.input[index];
            if cp < 0x80
                && !is_ascii_whitespace(cp)
                && !matches!(cp, 0x2F | 0x3E | 0x3D | 0x00 | 0x22 | 0x27 | 0x3C)
            {
                let run_start = index;
                while index < self.input.len() {
                    let cp = self.input[index];
                    if cp >= 0x80
                        || is_ascii_whitespace(cp)
                        || matches!(cp, 0x2F | 0x3E | 0x3D | 0x00 | 0x22 | 0x27 | 0x3C)
                    {
                        break;
                    }
                    index += 1;
                }
                if let Some(tag) = self.pending_tag.as_mut() {
                    Self::append_ascii_run(
                        &mut tag.current_attr_name,
                        &self.input[run_start..index],
                        true,
                    );
                }
                continue;
            }
            if is_ascii_whitespace(cp) || matches!(cp, 0x2F | 0x3E) {
                self.pos = index + 1;
                self.current_cp = Some(cp);
                let (line, col) = self.current_position();
                if let Some(tag) = self.pending_tag.as_mut() {
                    tag.name_end_line = line;
                    tag.name_end_col = col;
                }
                if cp == 0x2F {
                    self.state = TokenizerState::SelfClosingStartTag;
                    return true;
                }
                if cp == 0x3E {
                    self.state = TokenizerState::Data;
                    self.emit_current_tag();
                    return true;
                }
                let mut next = index + 1;
                while next < self.input.len() && is_ascii_whitespace(self.input[next]) {
                    next += 1;
                }
                if next >= self.input.len() {
                    self.reconsume = true;
                    self.state = TokenizerState::AfterAttributeName;
                    return true;
                }
                let next_cp = self.input[next];
                match next_cp {
                    0x3E => {
                        self.pos = next + 1;
                        self.current_cp = Some(0x3E);
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                        return true;
                    }
                    0x2F => {
                        self.pos = next + 1;
                        self.current_cp = Some(0x2F);
                        self.state = TokenizerState::SelfClosingStartTag;
                        return true;
                    }
                    0x3D => {
                        self.pos = next + 1;
                        self.current_cp = Some(0x3D);
                        self.state = TokenizerState::BeforeAttributeValue;
                        let _ = self.fast_before_attribute_value_run();
                        return true;
                    }
                    0x00 | 0x22 | 0x27 | 0x3C => {
                        self.pos = next;
                        self.current_cp = None;
                        self.reconsume = false;
                        self.state = TokenizerState::BeforeAttributeName;
                        return true;
                    }
                    next_cp => {
                        if let Some(tag) = self.pending_tag.as_mut() {
                            tag.start_new_attribute(&mut self.errors);
                        }
                        self.pos = next + 1;
                        self.current_cp = Some(next_cp);
                        self.state = TokenizerState::AttributeName;
                        if let Some(tag) = self.pending_tag.as_mut() {
                            if (0x41..=0x5A).contains(&next_cp) {
                                tag.current_attr_name.push((next_cp + 0x20) as u8 as char);
                            } else {
                                Self::push_cp_to_string(&mut tag.current_attr_name, next_cp);
                            }
                        }
                        index = next + 1;
                        continue;
                    }
                }
            }
            match cp {
                0x3D => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    let (line, col) = self.current_position();
                    if let Some(tag) = self.pending_tag.as_mut() {
                        tag.name_end_line = line;
                        tag.name_end_col = col;
                    }
                    self.state = TokenizerState::BeforeAttributeValue;
                    let _ = self.fast_before_attribute_value_run();
                    return true;
                }
                0x00 => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.record_error(ParseErrorCode::UnexpectedNullCharacter);
                    if let Some(tag) = self.pending_tag.as_mut() {
                        tag.current_attr_name.push('\u{FFFD}');
                    }
                    index += 1;
                }
                cp @ (0x22 | 0x27 | 0x3C) => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.record_error(ParseErrorCode::UnexpectedCharacterInAttributeName);
                    if let Some(tag) = self.pending_tag.as_mut() {
                        Self::push_cp_to_string(&mut tag.current_attr_name, cp);
                    }
                    index += 1;
                }
                cp => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    if let Some(tag) = self.pending_tag.as_mut() {
                        Self::push_cp_to_string(&mut tag.current_attr_name, cp);
                    }
                    index += 1;
                }
            }
        }
        self.pos = index;
        if index > start {
            self.current_cp = self.input.get(index - 1).copied();
        }
        index > start
    }

    pub(super) fn fast_attribute_value_run(&mut self, quote: u32) -> bool {
        let start = self.pos;
        let mut index = start;
        while index < self.input.len() {
            let cp = self.input[index];
            if cp < 0x80 && cp != quote && !matches!(cp, 0x26 | 0x00) {
                let run_start = index;
                while index < self.input.len() {
                    let cp = self.input[index];
                    if cp >= 0x80 || cp == quote || matches!(cp, 0x26 | 0x00) {
                        break;
                    }
                    index += 1;
                }
                if let Some(tag) = self.pending_tag.as_mut() {
                    Self::append_ascii_run_u16(
                        &mut tag.current_attr_value,
                        &self.input[run_start..index],
                    );
                }
                continue;
            }
            if cp == quote {
                let next = self.input.get(index + 1).copied();
                if next == Some(0x3E) {
                    // Fuse quote + `>`: the AfterAttributeValueQuoted transition
                    // only consumes `>` and emits the tag.
                    self.pos = index + 2;
                    self.current_cp = Some(0x3E);
                    self.state = TokenizerState::Data;
                    self.emit_current_tag();
                    return true;
                }
                if next.is_some_and(is_ascii_whitespace) {
                    // Fuse quote + the whitespace consumed by
                    // AfterAttributeValueQuoted; the next step starts the next
                    // attribute (or tag end) directly.
                    self.pos = index + 2;
                    self.current_cp = next;
                    self.state = TokenizerState::BeforeAttributeName;
                    return true;
                }
                self.pos = index + 1;
                self.current_cp = Some(cp);
                self.state = TokenizerState::AfterAttributeValueQuoted;
                return true;
            }
            match cp {
                0x26 => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.return_state = self.state;
                    self.state = TokenizerState::CharacterReference;
                    return true;
                }
                0x00 => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    self.record_error(ParseErrorCode::UnexpectedNullCharacter);
                    if let Some(tag) = self.pending_tag.as_mut() {
                        tag.current_attr_value.push(0xFFFD);
                    }
                    index += 1;
                }
                cp => {
                    self.pos = index + 1;
                    self.current_cp = Some(cp);
                    if let Some(tag) = self.pending_tag.as_mut() {
                        Self::push_cp_to_utf16(&mut tag.current_attr_value, cp);
                    }
                    index += 1;
                }
            }
        }
        self.pos = index;
        if index > start {
            self.current_cp = self.input.get(index - 1).copied();
        }
        index > start
    }
}
