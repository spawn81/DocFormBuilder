//! Font di ripiego (installati o inclusi) per i caratteri che il font originale non contiene.
//!
//! I CID sono assegnati al momento della scrittura del testo (stesso remapper usato poi dal
//! subsetter), quindi le stringhe scritte restano valide quando il font viene incorporato.
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat, dictionary};
use std::collections::{BTreeMap, BTreeSet};
use subsetter::{GlyphRemapper, subset};

pub use crate::fonts::{NARROW_SCALE, Variant};
/// Stato di un font di ripiego durante la modifica di un documento.
pub struct FallbackUse {
    pub(crate) variant: Variant,
    remapper: GlyphRemapper,
    /// carattere -> (gid originale, cid)
    chars: BTreeMap<char, (u16, u16)>,
    pub pages: BTreeSet<ObjectId>,
}

impl FallbackUse {
    pub fn new(variant: Variant) -> Self {
        Self {
            variant,
            remapper: GlyphRemapper::new(),
            chars: BTreeMap::new(),
            pages: BTreeSet::new(),
        }
    }

    /// Gid del carattere nel font di ripiego, se presente.
    pub fn has_glyph(variant: Variant, ch: char) -> bool {
        variant.face().and_then(|f| f.glyph_index(ch)).is_some()
    }

    /// Assegna (o recupera) il CID del carattere.
    pub fn cid(&mut self, ch: char) -> Option<u16> {
        if let Some((_, cid)) = self.chars.get(&ch) {
            return Some(*cid);
        }
        let face = self.variant.face()?;
        let gid = face.glyph_index(ch)?.0;
        let cid = self.remapper.remap(gid);
        self.chars.insert(ch, (gid, cid));
        Some(cid)
    }

    /// Larghezza in millesimi di em.
    pub fn width(variant: Variant, ch: char) -> Option<f64> {
        let face = variant.face()?;
        let gid = face.glyph_index(ch)?;
        Some(face.glyph_hor_advance(gid)? as f64 * 1000.0 / face.units_per_em() as f64)
    }

    /// Incorpora il font nel documento e lo registra nelle risorse delle pagine che lo usano.
    /// `name`: nome della risorsa nelle pagine (vedi `TextEditor::font_resource`).
    pub fn embed(&self, doc: &mut Document, name: &str) -> Result<(), String> {
        if self.chars.is_empty() {
            return Ok(());
        }
        let data = self.variant.data();
        let face =
            ttf_parser::Face::parse(data, self.variant.face_index()).map_err(|e| e.to_string())?;
        let upem = face.units_per_em() as f64;
        let k = 1000.0 / upem;
        let sub = subset(data, self.variant.face_index(), &self.remapper)
            .map_err(|e| format!("{e:?}"))?;

        let mut ff = Stream::new(dictionary! { "Length1" => sub.len() as i64 }, sub);
        let _ = ff.compress();
        let ff_id = doc.add_object(ff);

        let bbox = face.global_bounding_box();
        let desc = dictionary! {
            "Type" => "FontDescriptor",
            "FontName" => Object::Name(self.variant.base_name().into_bytes()),
            "Flags" => if self.variant.italic() { 96 } else { 32 },
            "FontBBox" => vec![(bbox.x_min as f64 * k).into(), (bbox.y_min as f64 * k).into(), (bbox.x_max as f64 * k).into(), (bbox.y_max as f64 * k).into()],
            "ItalicAngle" => if self.variant.italic() { -12 } else { 0 },
            "Ascent" => (face.ascender() as f64 * k).round() as i64,
            "Descent" => (face.descender() as f64 * k).round() as i64,
            "CapHeight" => face.capital_height().map(|h| (h as f64 * k).round() as i64).unwrap_or(700),
            "StemV" => if self.variant.bold() { 140 } else { 80 },
            "FontFile2" => ff_id,
        };
        let desc_id = doc.add_object(desc);

        let mut widths: Vec<Object> = vec![];
        let mut by_cid: Vec<(&char, &(u16, u16))> = self.chars.iter().collect();
        by_cid.sort_by_key(|(_, (_, cid))| *cid);
        for (_, (gid, cid)) in &by_cid {
            let w = face
                .glyph_hor_advance(ttf_parser::GlyphId(*gid))
                .unwrap_or(0) as f64
                * k;
            widths.push((*cid as i64).into());
            widths.push(Object::Array(vec![Object::Real(w as f32)]));
        }
        let cid_font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "CIDFontType2",
            "BaseFont" => Object::Name(self.variant.base_name().into_bytes()),
            "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
            "FontDescriptor" => desc_id,
            "DW" => 1000,
            "W" => widths,
            "CIDToGIDMap" => "Identity",
        });

        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n",
        );
        for chunk in by_cid.chunks(100) {
            cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for (ch, (_, cid)) in chunk {
                let mut buf = [0u16; 2];
                let hex: String = ch
                    .encode_utf16(&mut buf)
                    .iter()
                    .map(|u| format!("{u:04X}"))
                    .collect();
                cmap.push_str(&format!("<{cid:04X}> <{hex}>\n"));
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
        let mut tu = Stream::new(Dictionary::new(), cmap.into_bytes());
        let _ = tu.compress();
        let tu_id = doc.add_object(tu);

        let type0 = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type0",
            "BaseFont" => Object::Name(self.variant.base_name().into_bytes()),
            "Encoding" => "Identity-H",
            "DescendantFonts" => vec![Object::Reference(cid_font)],
            "ToUnicode" => tu_id,
        });

        for page in &self.pages {
            register_page_font(doc, *page, name, type0).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

fn register_page_font(
    doc: &mut Document,
    page: ObjectId,
    name: &str,
    font: ObjectId,
) -> lopdf::Result<()> {
    // Se le risorse sono un oggetto indiretto potenzialmente condiviso, si aggiunge comunque la
    // voce: un nome nuovo non può entrare in conflitto.
    let res = doc.get_or_create_resources(page)?.as_dict_mut()?;
    let font_ref = res.get(b"Font").ok().and_then(|o| o.as_reference().ok());
    match font_ref {
        Some(id) => doc.get_dictionary_mut(id)?.set(name, font),
        None => {
            let res = doc.get_or_create_resources(page)?.as_dict_mut()?;
            if !res.has(b"Font") {
                res.set("Font", Dictionary::new());
            }
            res.get_mut(b"Font")?
                .as_dict_mut()?
                .set(name, Object::Reference(font));
        }
    }
    Ok(())
}

pub fn pdf_string(bytes: Vec<u8>) -> Object {
    Object::String(bytes, StringFormat::Hexadecimal)
}
