//! Font installati nel computer: letti da una cartella di prova indicata con `DOCBUILDER_FONT_DIRS`.
use docbuilder_pdf::fonts::Variant;

fn font_file(name: &str) -> Vec<u8> {
    std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/").to_owned() + name).unwrap()
}

/// Imposta il campo `fsType` di OS/2 (permessi di incorporazione).
fn with_fs_type(mut data: Vec<u8>, fs_type: u16) -> Vec<u8> {
    let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
    for i in 0..tables {
        let rec = 12 + i * 16;
        if &data[rec..rec + 4] == b"OS/2" {
            let off = u32::from_be_bytes(data[rec + 8..rec + 12].try_into().unwrap()) as usize;
            data[off + 8..off + 10].copy_from_slice(&fs_type.to_be_bytes());
            return data;
        }
    }
    panic!("manca la tabella OS/2");
}

#[test]
fn usa_i_font_installati_solo_se_si_possono_incorporare() {
    let dir = std::env::temp_dir().join(format!("docbuilder-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Carlito normale e grassetto sono liberi; il corsivo ha il permesso "incorporazione vietata"
    std::fs::write(dir.join("a.ttf"), font_file("Carlito-Regular.ttf")).unwrap();
    std::fs::write(dir.join("b.ttf"), font_file("Carlito-Bold.ttf")).unwrap();
    std::fs::write(
        dir.join("c.ttf"),
        with_fs_type(font_file("Carlito-Italic.ttf"), 2),
    )
    .unwrap();
    // e uno con il sottoinsieme vietato (bit 8)
    std::fs::write(
        dir.join("d.ttf"),
        with_fs_type(font_file("Carlito-BoldItalic.ttf"), 0x0100),
    )
    .unwrap();
    // un file che non è un font non deve dare problemi
    std::fs::write(dir.join("e.ttf"), b"non e un font").unwrap();
    // SAFETY: questo è l'unico test del file e nessun altro thread legge l'ambiente prima.
    unsafe { std::env::set_var("DOCBUILDER_FONT_DIRS", &dir) };

    let regular = Variant::candidates("ABCDEF+Carlito", None, None)[0].0;
    assert!(regular.is_installed());
    assert!(!regular.bold());
    // lo stile richiesto: stessa famiglia, grassetto
    let bold = Variant::candidates("Carlito", Some(true), None)[0].0;
    assert!(bold.is_installed() && bold.bold());
    assert_ne!(bold, regular);
    // lo stesso font si riconosce una volta sola
    assert_eq!(Variant::candidates("Carlito", Some(true), None)[0].0, bold);
    // corsivo e grassetto corsivo non si possono incorporare: resta la famiglia libera inclusa
    for (b, i) in [(false, true), (true, true)] {
        let v = Variant::candidates("Carlito", Some(b), Some(i))[0].0;
        assert!(!v.is_installed(), "stile {b} {i}");
        assert_eq!((v.bold(), v.italic()), (b, i));
    }
    // un font che non c'è: famiglia libera
    assert!(
        !Variant::candidates("Sconosciuto-Bold", None, None)[0]
            .0
            .is_installed()
    );
    // il font si legge davvero
    assert!(bold.face().unwrap().glyph_index('è').is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
