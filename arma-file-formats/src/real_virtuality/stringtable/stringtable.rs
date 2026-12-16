use std::io::{Read, Write};

use crate::errors::{AffError, StringtableError};

/// The signature of a binarized stringtable.
pub const STRINGTABLE_SIGNATURE: &[u8; 4] = b"BLMX";

/// A binarized stringtable, see the [module docs](super).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stringtable {
    /// Key IDs (`STR_...`) in file order, with their case. Duplicates stay.
    pub keys: Vec<String>,
    /// The languages in file order.
    pub languages: Vec<StringtableLanguage>,
    /// The blocks of translations in file order, each has one string per key. Several languages
    /// can use the same block.
    pub blocks: Vec<Vec<String>>,
}

/// A language and which block holds its translations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StringtableLanguage {
    /// The XML element name, like `English` or `Original`.
    pub name: String,
    /// Index into [`Stringtable::blocks`].
    pub block: usize,
}

impl Stringtable {
    /// A stringtable with one block per language, like Binarize writes it. `languages` are the
    /// names and their strings, one per key.
    #[must_use]
    pub fn new(keys: Vec<String>, languages: Vec<(String, Vec<String>)>) -> Self {
        let (languages, blocks) = languages
            .into_iter()
            .enumerate()
            .map(|(block, (name, strings))| (StringtableLanguage { name, block }, strings))
            .unzip();
        Self {
            keys,
            languages,
            blocks,
        }
    }

    pub fn from<I: Read>(input: &mut I) -> Result<Self, AffError> {
        let mut bytes = Vec::new();
        input.read_to_end(&mut bytes)?;
        Ok(Self::parse(&bytes)?)
    }

    fn parse(bytes: &[u8]) -> Result<Self, StringtableError> {
        let mut input = Reader { bytes, pos: 0 };
        let signature = input.take(4)?;
        if signature != STRINGTABLE_SIGNATURE {
            return Err(StringtableError::UnknownSignature(
                String::from_utf8_lossy(signature).into_owned(),
            ));
        }

        let names = input.strings()?;
        let offsets = input.list(Reader::u32)?;
        if offsets.len() != names.len() {
            return Err(StringtableError::OffsetCountMismatch {
                languages: names.len(),
                offsets: offsets.len(),
            });
        }
        let keys = input.strings()?;

        // Blocks in the order languages first use them, which is file order in every known file.
        let mut block_offsets: Vec<u32> = Vec::new();
        let mut blocks = Vec::new();
        let mut languages = Vec::with_capacity(names.len());
        for (name, offset) in names.into_iter().zip(offsets) {
            if let Some(block) = block_offsets.iter().position(|&o| o == offset) {
                languages.push(StringtableLanguage { name, block });
                continue;
            }
            input.pos = offset as usize;
            if input.pos > bytes.len() {
                return Err(StringtableError::Truncated);
            }
            let strings = input.strings()?;
            if strings.len() != keys.len() {
                return Err(StringtableError::StringCountMismatch {
                    language: name,
                    keys: keys.len(),
                    strings: strings.len(),
                });
            }
            block_offsets.push(offset);
            blocks.push(strings);
            languages.push(StringtableLanguage {
                name,
                block: blocks.len() - 1,
            });
        }

        Ok(Self {
            keys,
            languages,
            blocks,
        })
    }

    /// Writes the stringtable: the blocks follow the keys in order, the offsets are computed.
    pub fn write<W: Write>(&self, out: &mut W) -> Result<(), AffError> {
        Ok(out.write_all(&self.to_bytes()?)?)
    }

    fn to_bytes(&self) -> Result<Vec<u8>, StringtableError> {
        for (block, strings) in self.blocks.iter().enumerate() {
            if strings.len() != self.keys.len() {
                return Err(StringtableError::BlockSizeMismatch {
                    block,
                    keys: self.keys.len(),
                    strings: strings.len(),
                });
            }
        }

        let mut bytes = Vec::new();
        bytes.extend(STRINGTABLE_SIGNATURE);
        put_strings(&mut bytes, self.languages.iter().map(|l| l.name.as_str()))?;
        let offsets_at = bytes.len() + 4;
        put_u32(&mut bytes, self.languages.len())?;
        bytes.resize(bytes.len() + 4 * self.languages.len(), 0);
        put_strings(&mut bytes, self.keys.iter().map(String::as_str))?;

        let mut block_offsets = Vec::with_capacity(self.blocks.len());
        for strings in &self.blocks {
            block_offsets.push(u32::try_from(bytes.len()).map_err(|_| StringtableError::TooLarge)?);
            put_strings(&mut bytes, strings.iter().map(String::as_str))?;
        }

        for (i, language) in self.languages.iter().enumerate() {
            let offset = block_offsets.get(language.block).ok_or_else(|| {
                StringtableError::MissingBlock {
                    language: language.name.clone(),
                    block: language.block,
                }
            })?;
            let at = offsets_at + 4 * i;
            bytes[at..at + 4].copy_from_slice(&offset.to_le_bytes());
        }
        Ok(bytes)
    }

    /// The language called `name`, ignoring ASCII case.
    #[must_use]
    pub fn language(&self, name: &str) -> Option<&StringtableLanguage> {
        self.languages
            .iter()
            .find(|language| language.name.eq_ignore_ascii_case(name))
    }

    /// The translations of the language called `name` (ignoring ASCII case), one per key.
    #[must_use]
    pub fn strings(&self, name: &str) -> Option<&[String]> {
        self.blocks
            .get(self.language(name)?.block)
            .map(Vec::as_slice)
    }

    /// The index of `key` in [`Stringtable::keys`], ignoring ASCII case. The first one if a key
    /// is there more than once.
    #[must_use]
    pub fn key_index(&self, key: &str) -> Option<usize> {
        self.keys.iter().position(|k| k.eq_ignore_ascii_case(key))
    }

    /// The translation of `key` into `language`, both ignoring ASCII case.
    #[must_use]
    pub fn get(&self, key: &str, language: &str) -> Option<&str> {
        let index = self.key_index(key)?;
        self.strings(language)?.get(index).map(String::as_str)
    }
}

fn put_u32(bytes: &mut Vec<u8>, value: usize) -> Result<(), StringtableError> {
    let value = u32::try_from(value).map_err(|_| StringtableError::TooLarge)?;
    bytes.extend(value.to_le_bytes());
    Ok(())
}

fn put_strings<'a>(
    bytes: &mut Vec<u8>,
    strings: impl ExactSizeIterator<Item = &'a str>,
) -> Result<(), StringtableError> {
    put_u32(bytes, strings.len())?;
    for string in strings {
        if string.contains('\0') {
            return Err(StringtableError::NulInString(string.to_owned()));
        }
        bytes.extend(string.as_bytes());
        bytes.push(0);
    }
    Ok(())
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    const fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], StringtableError> {
        let bytes = self
            .pos
            .checked_add(len)
            .and_then(|end| self.bytes.get(self.pos..end))
            .ok_or(StringtableError::Truncated)?;
        self.pos += len;
        Ok(bytes)
    }

    fn u32(&mut self) -> Result<u32, StringtableError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().unwrap_or_default(),
        ))
    }

    fn string(&mut self) -> Result<String, StringtableError> {
        let rest = &self.bytes[self.pos..];
        let len = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or(StringtableError::Truncated)?;
        let string = std::str::from_utf8(&rest[..len])
            .map_err(|_| StringtableError::InvalidUtf8(self.pos))?
            .to_owned();
        self.pos += len + 1;
        Ok(string)
    }

    /// A `u32` count and that many items. The count is not trusted for the allocation.
    fn list<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, StringtableError>,
    ) -> Result<Vec<T>, StringtableError> {
        let count = self.u32()? as usize;
        let mut items = Vec::with_capacity(count.min(self.remaining()));
        for _ in 0..count {
            items.push(item(self)?);
        }
        Ok(items)
    }

    fn strings(&mut self) -> Result<Vec<String>, StringtableError> {
        self.list(Self::string)
    }
}
