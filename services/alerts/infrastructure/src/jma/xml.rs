//! Walks an XML document by the local names of its elements, so `jmx_eb:Magnitude` and `Magnitude` are the same and
//! JMA's namespaces never get in the way. A reader picks out the few fields it needs by their path.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

/// What a reader is told while the document streams past. A path is the local names from the root, joined by `/`,
/// such as `Report/Body/Intensity/Observation/Pref/Name`.
pub(super) trait Visitor {
    /// An element opened, with its attributes by local name.
    fn start(&mut self, path: &str, attributes: &[(String, String)]);
    /// An element closed with this text, entities resolved. Only called when the text is not empty.
    fn text(&mut self, path: &str, text: &str);
}

#[derive(Debug, thiserror::Error)]
pub enum XmlError {
    #[error("the XML is malformed")]
    Malformed(#[source] quick_xml::Error),
    #[error("the XML has an unreadable attribute")]
    Attribute(#[source] quick_xml::events::attributes::AttrError),
    #[error("the XML has an entity that is not defined")]
    UnknownEntity,
    #[error("the XML ends before its elements close")]
    Unclosed,
}

/// Streams the document through the visitor.
pub(super) fn walk(data: &[u8], visitor: &mut impl Visitor) -> Result<(), XmlError> {
    let mut reader = Reader::from_reader(data);
    let mut path = String::new();
    // For each open element: the path's length before it, and the text gathered inside it.
    let mut open: Vec<(usize, String)> = Vec::new();
    loop {
        match reader.read_event().map_err(XmlError::Malformed)? {
            Event::Start(element) => {
                let before = enter(&mut path, &element);
                visitor.start(&path, &attributes(&element)?);
                open.push((before, String::new()));
            }
            Event::Empty(element) => {
                let before = enter(&mut path, &element);
                visitor.start(&path, &attributes(&element)?);
                path.truncate(before);
            }
            Event::Text(text) => gather(&mut open, &text.xml10_content()),
            Event::CData(text) => gather(&mut open, &text.xml10_content()),
            Event::GeneralRef(reference) => {
                let resolved = resolve(&reference)?;
                gather(&mut open, resolved.encode_utf8(&mut [0; 4]));
            }
            Event::End(_) => {
                let (before, text) = open.pop().ok_or(XmlError::Unclosed)?;
                if !text.is_empty() {
                    visitor.text(&path, &text);
                }
                path.truncate(before);
            }
            Event::Eof => {
                return if open.is_empty() {
                    Ok(())
                } else {
                    Err(XmlError::Unclosed)
                };
            }
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) | Event::DocType(_) => {}
        }
    }
}

fn enter(path: &mut String, element: &BytesStart<'_>) -> usize {
    let before = path.len();
    if !path.is_empty() {
        path.push('/');
    }
    path.push_str(element.local_name().as_ref());
    before
}

fn gather(open: &mut [(usize, String)], text: &str) {
    if let Some((_, gathered)) = open.last_mut() {
        gathered.push_str(text);
    }
}

fn attributes(element: &BytesStart<'_>) -> Result<Vec<(String, String)>, XmlError> {
    element
        .attributes()
        .map(|attribute| {
            let attribute = attribute.map_err(XmlError::Attribute)?;
            let name = attribute.key.local_name().as_ref().to_owned();
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(XmlError::Malformed)?
                .into_owned();
            Ok((name, value))
        })
        .collect()
}

/// The five entities XML defines, and character references such as `&#12354;`.
fn resolve(reference: &quick_xml::events::BytesRef<'_>) -> Result<char, XmlError> {
    if let Some(character) = reference.resolve_char_ref().map_err(XmlError::Malformed)? {
        return Ok(character);
    }
    match reference.xml10_content().as_ref() {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => Err(XmlError::UnknownEntity),
    }
}
