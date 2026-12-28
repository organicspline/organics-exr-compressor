//! The languages of the window.
//!
//! The English text in the code is the key, `TEXTS` holds the translations. `{0}`, `{1}`
//! stand for values. The program always starts in English and only the window can change
//! that, so the command line stays English.

use std::fmt::{Display, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
    Spanish,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::English, Language::German, Language::Spanish];

    /// The name in the language itself.
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::German => "Deutsch",
            Language::Spanish => "Español",
        }
    }
}

/// One setting for the whole program, because the worker threads report text too.
#[cfg(not(test))]
mod current {
    use super::Language;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static CURRENT: AtomicUsize = AtomicUsize::new(0);

    pub fn get() -> Language {
        Language::ALL[CURRENT.load(Ordering::Relaxed)]
    }

    pub fn set(language: Language) {
        CURRENT.store(language as usize, Ordering::Relaxed);
    }
}

/// Tests run side by side in one process, so there each thread has its own language.
#[cfg(test)]
mod current {
    use super::Language;
    use std::cell::Cell;

    thread_local!(static CURRENT: Cell<Language> = const { Cell::new(Language::English) });

    pub fn get() -> Language {
        CURRENT.get()
    }

    pub fn set(language: Language) {
        CURRENT.set(language);
    }
}

pub use current::{get, set};

/// Translates a text and puts in the values: `t!("part {0}: attributes differ", i)`.
macro_rules! t {
    ($text:literal $(, $value:expr)* $(,)?) => {
        $crate::language::fill($text, &[$(&$value as &dyn std::fmt::Display),*])
    };
}
pub(crate) use t;

/// Every value is put in once. A file name that contains `{0}` itself stays as it is.
pub fn fill(english: &str, values: &[&dyn Display]) -> String {
    let mut rest = translate(english, get());
    let mut text = String::new();
    while let Some(start) = rest.find('{') {
        let end = start + rest[start..].find('}').expect("a placeholder is closed");
        let index: usize = rest[start + 1..end].parse().expect("a number in braces");
        text.push_str(&rest[..start]);
        write!(text, "{}", values[index]).expect("writing to a string works");
        rest = &rest[end + 1..];
    }
    text + rest
}

/// A missing translation shows the English text. The tests make sure there is none.
fn translate(english: &str, language: Language) -> &str {
    let found = TEXTS.iter().find(|(key, _, _)| *key == english);
    match (language, found) {
        (Language::German, Some((_, german, _))) => german,
        (Language::Spanish, Some((_, _, spanish))) => spanish,
        _ => english,
    }
}

/// English, German, Spanish.
#[rustfmt::skip]
const TEXTS: &[(&str, &str, &str)] = &[
    // Numbers of things, see `engine::count`.
    ("{0} sequence", "{0} Sequenz", "{0} secuencia"),
    ("{0} sequences", "{0} Sequenzen", "{0} secuencias"),
    ("{0} EXR file", "{0} EXR-Datei", "{0} archivo EXR"),
    ("{0} EXR files", "{0} EXR-Dateien", "{0} archivos EXR"),
    ("{0} other file", "{0} andere Datei", "{0} archivo de otro tipo"),
    ("{0} other files", "{0} andere Dateien", "{0} archivos de otro tipo"),
    ("{0} existing file", "{0} vorhandene Datei", "{0} archivo existente"),
    ("{0} existing files", "{0} vorhandene Dateien", "{0} archivos existentes"),
    ("{0} file", "{0} Datei", "{0} archivo"),
    ("{0} files", "{0} Dateien", "{0} archivos"),
    ("{0} read error", "{0} Lesefehler", "{0} error de lectura"),
    ("{0} read errors", "{0} Lesefehler", "{0} errores de lectura"),
    ("{0} channel", "{0} Kanal", "{0} canal"),
    ("{0} channels", "{0} Kanäle", "{0} canales"),
    ("{0} frame", "{0} Frame", "{0} fotograma"),
    ("{0} frames", "{0} Frames", "{0} fotogramas"),

    // Window
    ("Language", "Sprache", "Idioma"),
    ("Choose a source folder.", "Wähle einen Quellordner.", "Elige una carpeta de origen."),
    ("This is not a folder: {0}", "Das ist kein Ordner: {0}", "Esto no es una carpeta: {0}"),
    ("No EXR files found in this folder.", "In diesem Ordner liegen keine EXR-Dateien.", "No hay archivos EXR en esta carpeta."),
    ("Ready: {0}.", "Bereit: {0}.", "Listo: {0}."),
    ("Choose a source folder with EXR files first.", "Wähle zuerst einen Quellordner mit EXR-Dateien.", "Elige primero una carpeta de origen con archivos EXR."),
    ("No output folder chosen.\n\nChoose one, or tick \"Replace the originals\".", "Kein Ausgabeordner gewählt.\n\nWähle einen oder setz das Häkchen bei \"Originale ersetzen\".", "No has elegido una carpeta de salida.\n\nElige una o marca \"Reemplazar los originales\"."),
    ("This does not work: {0}", "Das geht nicht: {0}", "Esto no es posible: {0}"),
    ("Method: {0}, lossless", "Methode: {0}, verlustfrei", "Método: {0}, sin pérdida"),
    ("The originals in this folder will be REPLACED:", "Die Originale in diesem Ordner werden ERSETZT:", "Los originales de esta carpeta se van a REEMPLAZAR:"),
    ("Each file only after its check passed. Keep a backup.", "Jede Datei erst nach bestandener Prüfung. Behalte ein Backup.", "Cada archivo solo después de superar su comprobación. Guarda una copia de seguridad."),
    ("Output folder:", "Ausgabeordner:", "Carpeta de salida:"),
    ("It is not empty. Files with the same name will be OVERWRITTEN.", "Er ist nicht leer. Dateien mit demselben Namen werden ÜBERSCHRIEBEN.", "No está vacía. Los archivos con el mismo nombre se van a SOBRESCRIBIR."),
    ("The output will NOT be checked. The originals stay as they are.", "Die Ausgabe wird NICHT geprüft. Die Originale bleiben, wie sie sind.", "La salida NO se va a comprobar. Los originales se quedan como están."),
    ("{0} ({1}) will be left alone.", "{0} ({1}): bleibt unangetastet.", "{0} ({1}): se deja como está."),
    ("{0} ({1}) will be copied unchanged.", "{0} ({1}): wird unverändert kopiert.", "{0} ({1}): se copia sin cambios."),
    ("{0} ({1}) will NOT be copied. The output folder will have gaps there.", "{0} ({1}): wird NICHT kopiert. Im Ausgabeordner entstehen dort Lücken.", "{0} ({1}): NO se copia. En la carpeta de salida faltará ese contenido."),
    ("WARNING: {0} entries of the source are left out, see the list.", "WARNUNG: Aus der Quelle ausgelassene Einträge: {0}, siehe Liste.", "AVISO: se omiten entradas del origen: {0}. Consulta la lista."),
    ("Replacing the originals", "Originale werden ersetzt", "Se reemplazan los originales"),
    ("Output folder: {0}", "Ausgabeordner: {0}", "Carpeta de salida: {0}"),
    ("Check: OFF", "Prüfung: AUS", "Comprobación: NO"),
    ("Check: every file is read again and compared", "Prüfung: Jede Datei wird noch einmal gelesen und verglichen", "Comprobación: cada archivo se vuelve a leer y se compara"),
    ("Working ...", "Läuft ...", "En curso ..."),
    ("Cancelling, finishing the current files ...", "Wird abgebrochen, die aktuellen Dateien werden noch fertig ...", "Cancelando, se terminan los archivos en curso ..."),
    ("{0} of {1}", "{0} von {1}", "{0} de {1}"),
    ("{0} elapsed", "{0} vergangen", "{0} transcurridos"),
    ("about {0} left", "noch etwa {0}", "quedan unos {0}"),
    ("The run stopped unexpectedly.", "Der Durchlauf ist unerwartet abgebrochen.", "El proceso se detuvo de forma inesperada."),
    ("Cancelled after {0}.", "Nach {0} abgebrochen.", "Cancelado después de {0}."),
    ("Finished in {0}, but {1} failed and there were {2}.", "Fertig nach {0}, aber mit Fehlern: {1} fehlgeschlagen, {2}.", "Terminado en {0}, pero con errores: {1} con fallo, {2}."),
    ("Finished in {0}, {1}.", "Fertig nach {0}, {1}.", "Terminado en {0}, {1}."),
    ("Start now?", "Jetzt starten?", "¿Empezar ahora?"),
    ("Start", "Starten", "Empezar"),
    ("Go back", "Zurück", "Volver"),
    ("Please check", "Bitte prüfen", "Revisa esto"),
    ("OK", "OK", "Aceptar"),
    ("Files are still being processed", "Es werden noch Dateien verarbeitet", "Todavía se están procesando archivos"),
    ("The current files will be finished, the others stay as they are.", "Die aktuellen Dateien werden fertig, die anderen bleiben, wie sie sind.", "Los archivos en curso se terminan, los demás se quedan como están."),
    ("Then the window closes.", "Danach schließt sich das Fenster.", "Después se cierra la ventana."),
    ("Stop and close", "Abbrechen und schließen", "Detener y cerrar"),
    ("Keep working", "Weiterarbeiten", "Seguir trabajando"),
    ("Compress", "Komprimieren", "Comprimir"),
    ("Cancel", "Abbrechen", "Cancelar"),
    ("Source folder", "Quellordner", "Carpeta de origen"),
    ("Output folder", "Ausgabeordner", "Carpeta de salida"),
    ("Reload", "Neu laden", "Recargar"),
    ("Browse ...", "Auswählen ...", "Examinar ..."),
    ("Replace the originals (no output folder)", "Originale ersetzen (kein Ausgabeordner)", "Reemplazar los originales (sin carpeta de salida)"),
    ("Do not check the output", "Ausgabe nicht prüfen", "No comprobar la salida"),
    ("Include subfolders", "Unterordner einbeziehen", "Incluir subcarpetas"),
    ("Copy other files too", "Andere Dateien mitkopieren", "Copiar también los demás archivos"),
    ("Copies PNG, MOV, JSON and everything else unchanged. Without them the output folder has gaps.", "Kopiert PNG, MOV, JSON und alles andere unverändert. Ohne sie hat der Ausgabeordner Lücken.", "Copia sin cambios PNG, MOV, JSON y todo lo demás. Sin ellos, la carpeta de salida queda incompleta."),
    ("Method", "Methode", "Método"),
    ("Files at once", "Dateien gleichzeitig", "Archivos a la vez"),
    ("automatic", "automatisch", "automático"),
    ("network drive", "Netzlaufwerk", "unidad de red"),
    ("The connection usually sets the pace here. If a run is slow, try another number of files at once.", "Hier bestimmt meist die Verbindung das Tempo. Ist ein Durchlauf langsam, probier eine andere Zahl gleichzeitiger Dateien.", "Aquí la conexión suele marcar el ritmo. Si el proceso va lento, prueba con otro número de archivos a la vez."),
    ("Lossless. The output will NOT be checked.", "Verlustfrei. Die Ausgabe wird NICHT geprüft.", "Sin pérdida. La salida NO se va a comprobar."),
    ("Lossless. Every file is read again and compared with the original.", "Verlustfrei. Jede Datei wird noch einmal gelesen und mit dem Original verglichen.", "Sin pérdida. Cada archivo se vuelve a leer y se compara con el original."),
    ("Sequences", "Sequenzen", "Secuencias"),
    ("Log", "Protokoll", "Registro"),
    ("{0}, not compressed: {1}", "{0}, nicht komprimiert: {1}", "{0}, sin comprimir: {1}"),

    // Methods
    ("no compression", "keine Kompression", "sin compresión"),
    ("run-length encoding, weak, very fast", "Lauflängenkodierung, schwach, sehr schnell", "codificación RLE, débil, muy rápida"),
    ("zip, one line at a time", "zip, jede Zeile einzeln", "zip, línea por línea"),
    ("zip, 16 lines at a time, the usual choice for renders", "zip, je 16 Zeilen zusammen, üblich für Renderings", "zip, en bloques de 16 líneas, lo habitual para renders"),
    ("wavelet, often good for grainy images", "Wavelet, oft gut für körnige Bilder", "wavelet, suele ir bien con imágenes con grano"),

    // List of sequences
    ("READ ERROR: {0}", "LESEFEHLER: {0}", "ERROR DE LECTURA: {0}"),
    ("SKIPPED (symlink or not a regular file): {0}", "AUSGELASSEN (Symlink oder keine normale Datei): {0}", "OMITIDO (enlace simbólico o archivo especial): {0}"),
    ("LEFTOVER of an interrupted run, left alone: {0}", "REST eines unterbrochenen Durchlaufs, unangetastet: {0}", "RESTO de un proceso interrumpido, se deja como está: {0}"),
    ("mixed", "gemischt", "mixta"),
    ("cannot read the first file", "erste Datei nicht lesbar", "no se puede leer el primer archivo"),
    ("DEEP - will not be compressed", "DEEP - wird nicht komprimiert", "DEEP - no se comprime"),
    ("MISSING: {0}", "FEHLT: {0}", "FALTAN: {0}"),
    ("(+{0} more)", "(+{0} weitere)", "(+{0} más)"),
    ("UNUSUAL SIZE: {0}", "UNGEWÖHNLICHE GRÖSSE: {0}", "TAMAÑO INUSUAL: {0}"),
    ("parts: {0}", "Parts: {0}", "partes: {0}"),
    ("(no name)", "(ohne Namen)", "(sin nombre)"),
    ("compression: {0}", "Kompression: {0}", "compresión: {0}"),
    ("channels: {0}", "Kanäle: {0}", "canales: {0}"),
    ("more attributes: {0}", "weitere Attribute: {0}", "más atributos: {0}"),

    // Reasons
    ("cannot write the method {0}. Only lossless methods are possible: {1}", "Methode {0} lässt sich nicht schreiben. Möglich sind nur verlustfreie: {1}", "no se puede escribir el método {0}. Solo son posibles métodos sin pérdida: {1}"),
    ("cannot write the method {0}", "Methode {0} lässt sich nicht schreiben", "no se puede escribir el método {0}"),
    ("originals are only replaced after a check. --no-verify does not work with --in-place.", "Originale werden nur nach einer Prüfung ersetzt. --no-verify geht nicht zusammen mit --in-place.", "los originales solo se reemplazan después de una comprobación. --no-verify no funciona con --in-place."),
    ("originals are only replaced after a check", "Originale werden nur nach einer Prüfung ersetzt", "los originales solo se reemplazan después de una comprobación"),
    ("cannot read the source {0}: {1}", "Quelle {0} nicht lesbar: {1}", "no se puede leer el origen {0}: {1}"),
    ("cannot use the output folder {0}: {1}", "Ausgabeordner {0} nicht nutzbar: {1}", "no se puede usar la carpeta de salida {0}: {1}"),
    ("{0} is not a folder", "{0} ist kein Ordner", "{0} no es una carpeta"),
    ("the output is not a folder: {0}", "die Ausgabe ist kein Ordner: {0}", "la salida no es una carpeta: {0}"),
    ("the output folder is the source folder. To replace the originals, use the in-place option.", "der Ausgabeordner ist der Quellordner. Um die Originale zu ersetzen, nimm die Option dafür.", "la carpeta de salida es la de origen. Para reemplazar los originales, usa la opción correspondiente."),
    ("the output folder is inside the source folder. The two would mix.", "der Ausgabeordner liegt im Quellordner. Beide würden sich vermischen.", "la carpeta de salida está dentro de la de origen. Se mezclarían."),
    ("the source folder is inside the output folder. The two would mix.", "der Quellordner liegt im Ausgabeordner. Beide würden sich vermischen.", "la carpeta de origen está dentro de la de salida. Se mezclarían."),
    ("the output is the same file as the source - left alone", "die Ausgabe ist dieselbe Datei wie die Quelle - unangetastet", "la salida es el mismo archivo que el origen - se deja como está"),
    ("cannot resolve the output folder", "Ausgabeordner lässt sich nicht auflösen", "no se puede resolver la carpeta de salida"),
    ("the output folder leads back into the source - left alone", "der Ausgabeordner führt zurück in die Quelle - unangetastet", "la carpeta de salida lleva de vuelta al origen - se deja como está"),
    ("the source changed while it was being processed - left alone", "die Quelle hat sich während der Verarbeitung geändert - unangetastet", "el origen cambió mientras se procesaba - se deja como está"),
    ("another source file has the same output name - not written", "eine andere Quelldatei hat denselben Ausgabenamen - nicht geschrieben", "otro archivo de origen tiene el mismo nombre de salida - no se escribió"),
    ("could not rename the file: {0}", "Datei ließ sich nicht umbenennen: {0}", "no se pudo renombrar el archivo: {0}"),
    ("could not create the output folder: {0}", "Ausgabeordner ließ sich nicht anlegen: {0}", "no se pudo crear la carpeta de salida: {0}"),
    ("could not copy the file: {0}", "Datei ließ sich nicht kopieren: {0}", "no se pudo copiar el archivo: {0}"),
    ("cannot read the file: {0}", "Datei nicht lesbar: {0}", "no se puede leer el archivo: {0}"),
    ("could not write the file: {0}", "Datei ließ sich nicht schreiben: {0}", "no se pudo escribir el archivo: {0}"),
    ("could not read the output again: {0}", "Ausgabe ließ sich nicht noch einmal lesen: {0}", "no se pudo volver a leer la salida: {0}"),
    ("could not compare the headers: {0}", "Header ließen sich nicht vergleichen: {0}", "no se pudieron comparar las cabeceras: {0}"),
    ("the copy differs from the source - discarded", "die Kopie weicht von der Quelle ab - verworfen", "la copia difiere del origen - descartada"),
    ("copied unchanged", "unverändert kopiert", "copiado sin cambios"),
    ("nothing to do", "nichts zu tun", "nada que hacer"),
    ("cannot be read as EXR ({0})", "nicht als EXR lesbar ({0})", "no se puede leer como EXR ({0})"),
    ("already uses {0}", "nutzt schon {0}", "ya usa {0}"),
    ("the parts have different values for {0}, which rewriting would lose", "die Parts haben verschiedene Werte für {0}, die beim Neuschreiben verloren gingen", "las partes tienen valores distintos para {0}, que se perderían al reescribir"),
    ("other time code or chromaticity attributes", "andere Timecode- oder Chromaticity-Attribute", "otros atributos de código de tiempo o cromaticidad"),
    ("the program crashed on this file", "das Programm ist an dieser Datei abgestürzt", "el programa falló con este archivo"),
    ("number of parts differs ({0} -> {1})", "Zahl der Parts weicht ab ({0} -> {1})", "el número de partes difiere ({0} -> {1})"),
    ("image attributes differ", "Bildattribute weichen ab", "los atributos de la imagen difieren"),
    ("part {0}: attributes differ", "Part {0}: Attribute weichen ab", "parte {0}: los atributos difieren"),
    ("part {0}: size {1} -> {2}", "Part {0}: Größe {1} -> {2}", "parte {0}: tamaño {1} -> {2}"),
    ("part {0}: number of channels {1} -> {2}", "Part {0}: Zahl der Kanäle {1} -> {2}", "parte {0}: número de canales {1} -> {2}"),
    ("part {0}: channel name {1} -> {2}", "Part {0}: Kanalname {1} -> {2}", "parte {0}: nombre de canal {1} -> {2}"),
    ("part {0}, channel {1}: sampling differs", "Part {0}, Kanal {1}: Abtastung weicht ab", "parte {0}, canal {1}: el muestreo difiere"),
    ("part {0}, channel {1}: pixels or bit depth differ", "Part {0}, Kanal {1}: Pixel oder Bittiefe weichen ab", "parte {0}, canal {1}: los píxeles o la profundidad de bits difieren"),
    ("part {0}: attribute {1} would not stay unchanged", "Part {0}: Attribut {1} bliebe nicht unverändert", "parte {0}: el atributo {1} no quedaría sin cambios"),

    // Log. The first word of a line has the same width in every line.
    ("OK     {0}  {1} -> {2}  ({3}%)", "OK      {0}  {1} -> {2}  ({3}%)", "OK     {0}  {1} -> {2}  ({3}%)"),
    ("SKIP   {0}  {1}", "GLEICH  {0}  {1}", "IGUAL  {0}  {1}"),
    ("COPY   {0}  {1}", "KOPIE   {0}  {1}", "COPIA  {0}  {1}"),
    ("ERROR  {0}  {1}", "FEHLER  {0}  {1}", "ERROR  {0}  {1}"),
    ("(overwrote an existing file)", "(vorhandene Datei überschrieben)", "(sobrescribió un archivo existente)"),
    ("done: {0} compressed, {1} unchanged, {2} failed", "fertig: {0} komprimiert, {1} unverändert, {2} fehlgeschlagen", "terminado: {0} comprimidos, {1} sin cambios, {2} con fallo"),
    ("time: {0}   throughput: {1}   ({2})", "Zeit: {0}   Durchsatz: {1}   ({2})", "tiempo: {0}   rendimiento: {1}   ({2})"),
    ("before: {0}   after: {1}   saved: {2} ({3}%)", "vorher: {0}   nachher: {1}   gespart: {2} ({3}%)", "antes: {0}   después: {1}   ahorrado: {2} ({3}%)"),
    ("before: {0}   after: {1}   grown by: {2} ({3}%)", "vorher: {0}   nachher: {1}   gewachsen um: {2} ({3}%)", "antes: {0}   después: {1}   aumento: {2} ({3}%)"),
    ("overwrote {0} in the output folder", "im Ausgabeordner überschrieben: {0}", "sobrescrito en la carpeta de salida: {0}"),
    ("symlinks or special files left out: {0}", "Symlinks oder Sonderdateien ausgelassen: {0}", "enlaces simbólicos o archivos especiales omitidos: {0}"),
    ("{0} failed", "{0} fehlgeschlagen", "{0} con fallo"),
    ("cancelled", "abgebrochen", "cancelado"),
    ("WARNING: the output folder is INCOMPLETE: {0}", "WARNUNG: Der Ausgabeordner ist UNVOLLSTÄNDIG: {0}", "AVISO: la carpeta de salida está INCOMPLETA: {0}"),
    ("WARNING: the run is INCOMPLETE: {0}", "WARNUNG: Der Durchlauf ist UNVOLLSTÄNDIG: {0}", "AVISO: el proceso está INCOMPLETO: {0}"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The string literal at the start of `code`, if there is one.
    fn literal(code: &str) -> Option<String> {
        let mut chars = code.trim_start().strip_prefix('"')?.chars();
        let mut text = String::new();
        loop {
            match chars.next()? {
                '"' => return Some(text),
                '\\' => text.push(match chars.next()? {
                    'n' => '\n',
                    c @ ('"' | '\\') => c,
                    c => panic!("write this text without \\{c}: {text}"),
                }),
                c => text.push(c),
            }
        }
    }

    /// All texts that the code translates.
    fn texts_in_the_code() -> BTreeSet<String> {
        let mut texts = BTreeSet::new();
        for code in [
            include_str!("engine.rs"),
            include_str!("files.rs"),
            include_str!("gui.rs"),
            include_str!("header_bytes.rs"),
            include_str!("main.rs"),
        ] {
            let code = code.split("#[cfg(test)]\nmod tests").next().unwrap();
            for (at, call) in code.match_indices("t!(") {
                if !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    let text = literal(&code[at + call.len()..]);
                    texts.insert(text.expect("t! starts with a text"));
                }
            }
            // `count(n, "file")` needs the singular and the plural.
            for (at, call) in code.match_indices("count(") {
                let rest = &code[at + call.len()..];
                let mut depth = 1;
                let end = rest.find(|c| {
                    depth += i32::from(c == '(') - i32::from(c == ')');
                    depth == 0
                });
                let word = rest[..end.unwrap()]
                    .rsplit_once(',')
                    .and_then(|(_, last)| literal(last));
                if let Some(word) = word {
                    texts.insert(format!("{{0}} {word}"));
                    texts.insert(format!("{{0}} {word}s"));
                }
            }
        }
        texts
    }

    #[test]
    fn every_text_has_a_translation_and_no_translation_is_left_over() {
        let keys: BTreeSet<String> = TEXTS.iter().map(|(key, _, _)| key.to_string()).collect();
        assert_eq!(keys.len(), TEXTS.len(), "a text is listed twice");
        let code = texts_in_the_code();
        let missing: Vec<_> = code.difference(&keys).collect();
        assert!(missing.is_empty(), "not translated: {missing:#?}");
        let unused: Vec<_> = keys.difference(&code).collect();
        assert!(unused.is_empty(), "not in the code: {unused:#?}");
    }

    #[test]
    fn translations_use_the_same_values() {
        let values = |text: &str| -> BTreeSet<String> {
            text.split('{')
                .skip(1)
                .map(|part| part.split('}').next().unwrap().to_string())
                .collect()
        };
        for (english, german, spanish) in TEXTS {
            for text in [german, spanish] {
                assert_eq!(values(english), values(text), "{text}");
                assert!(!text.trim().is_empty(), "empty: {english}");
            }
        }
    }

    #[test]
    fn values_are_put_in_once() {
        assert_eq!(get(), Language::English, "the program starts in English");
        assert_eq!(t!("{0} of {1}", "{1}", 7), "{1} of 7");
        set(Language::German);
        assert_eq!(t!("{0} of {1}", 3, 7), "3 von 7");
        set(Language::Spanish);
        assert_eq!(t!("{0} of {1}", 3, 7), "3 de 7");
    }
}
