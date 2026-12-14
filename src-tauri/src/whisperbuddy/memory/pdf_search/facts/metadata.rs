use super::{contains_field, words};

// Match the requested label separately from its possible values. For
// example, a question written in English or mentioning a PDF does not
// automatically request a language or file format.
pub(super) fn requested(question: &str) -> Option<&'static [&'static str]> {
    type Field = (&'static [&'static str], &'static [&'static str]);
    const TYPES: &[Field] = &[
        (
            &["proveedor", "supplier", "vendor"],
            &["proveedor", "supplier", "vendor", "supplied", "suministr"],
        ),
        (
            &[
                "marca de",
                "marca del",
                "que marca",
                "brand",
                "manufacturer",
                "fabricante",
            ],
            &[
                "marca",
                "brand",
                "manufacturer",
                "fabricante",
                "manufactured by",
                "fabricad",
            ],
        ),
        (
            &[
                "modelo de",
                "model of",
                "model number",
                "que modelo",
                "which model",
                "what model",
                "numero de modelo",
            ],
            &["modelo", "model"],
        ),
        (
            &["lenguaje de programacion", "programming language"],
            &["lenguaje", "language", "programming", "programacion"],
        ),
        (
            &["idioma", "language"],
            &[
                "idioma",
                "language",
                "ingles",
                "english",
                "espanol",
                "spanish",
                "french",
                "frances",
                "bilingual",
                "bilingue",
                "aleman",
                "german",
                "portugues",
                "italian",
            ],
        ),
        (
            &[
                "programa de",
                "que programa",
                "which program",
                "what program",
                "software",
                "programa informatico",
                "aplicacion informatica",
                "computer program",
            ],
            &[
                "software",
                "programa informatico",
                "aplicacion informatica",
                "computer program",
                "app",
                "plataforma",
                "platform",
                "system",
                "sistema",
            ],
        ),
        (
            &[
                "que edad",
                "what age",
                "age limit",
                "edad minima",
                "edad maxima",
            ],
            &["edad", "age", "year", "ano"],
        ),
        (
            &["temperatur"],
            &["temperatur", "celsius", "fahrenheit", "grados", "degrees"],
        ),
        (
            &["peso", "weight"],
            &[
                "peso", "weight", "pounds", "libras", "kilogram", "kilo", "kg", "lbs", "tonelad",
                "tons", "tonnes",
            ],
        ),
        (
            &["velocidad", "speed"],
            &[
                "velocidad",
                "speed",
                "km/h",
                "mph",
                "wpm",
                "ppm",
                "por minuto",
                "per minute",
            ],
        ),
        (
            &["distancia", "distance"],
            &[
                "distancia",
                "distance",
                "kilometr",
                "miles",
                "millas",
                "km",
                "metro",
                "meter",
                "metre",
            ],
        ),
        (
            &["altura", "height"],
            &[
                "altura",
                "height",
                "metres",
                "metros",
                "centimetr",
                "feet",
                "pies",
                "cm",
            ],
        ),
        (
            &["url", "enlace web", "direccion web", "website"],
            &["url", "enlace web", "direccion web", "website", "http"],
        ),
        (
            &[
                "file format",
                "formato de archivo",
                "extension de archivo",
                "file extension",
                "formato de fichero",
            ],
            &[
                "format",
                "extension",
                "jpeg",
                "png",
                "tiff",
                "wav",
                "mp4",
                "csv",
                "json",
                "xml",
            ],
        ),
        (
            &[
                "typeface",
                "font family",
                "font size",
                "tipo de letra",
                "familia tipografica",
                "tipograf",
                "tamano de letra",
            ],
            &["typeface", "font", "letra", "tipograf"],
        ),
    ];
    let lead = words(question).take(7).collect::<Vec<_>>().join(" ");
    TYPES
        .iter()
        .find(|(labels, _)| contains_field(&lead, labels))
        .map(|(_, evidence)| *evidence)
}
