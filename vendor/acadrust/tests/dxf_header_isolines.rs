//! Proposed acadrust integration probes. NOT compiled or run in this review.
//! Writer assertions inspect typed wire groups independently of DxfReader.
use acadrust::{CadDocument, DwgReader, DwgWriter, DxfReader, DxfWriter};
use acadrust::types::DxfVersion;
use std::io::Cursor;

const VERSIONS: [DxfVersion; 3] = [DxfVersion::AC1014, DxfVersion::AC1015, DxfVersion::AC1027];
const VALUES: [i16; 2] = [4, 8];
const BINARY_SIGNATURE: &[u8] = b"AutoCAD Binary DXF\r\n\x1a\0";

fn source(version: DxfVersion, value: i16) -> CadDocument {
    let mut doc = CadDocument::with_version(version);
    doc.header.isolines = value;
    doc
}

// Explicit code/value pairs, independent of either library's writer. The
// optional field also characterizes the existing absent-header default.
fn ascii_fixture(value: Option<i16>) -> Vec<u8> {
    let mut text = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1027\n".to_owned();
    if let Some(value) = value {
        text.push_str(&format!("9\n$ISOLINES\n70\n{value}\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text.into_bytes()
}

fn binary_string(bytes: &mut Vec<u8>, code: u16, value: &[u8]) {
    bytes.extend_from_slice(&code.to_le_bytes());
    bytes.extend_from_slice(value);
    bytes.push(0);
}

// R2013 binary DXF uses a u16 group code and a little-endian i16 for group 70.
// This fixture builder does not call DxfWriter or DxfStreamWriter.
fn binary_fixture(value: Option<i16>) -> Vec<u8> {
    let mut bytes = BINARY_SIGNATURE.to_vec();
    binary_string(&mut bytes, 0, b"SECTION");
    binary_string(&mut bytes, 2, b"HEADER");
    binary_string(&mut bytes, 9, b"$ACADVER");
    binary_string(&mut bytes, 1, b"AC1027");
    if let Some(value) = value {
        binary_string(&mut bytes, 9, b"$ISOLINES");
        bytes.extend_from_slice(&70u16.to_le_bytes());
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    binary_string(&mut bytes, 0, b"ENDSEC");
    binary_string(&mut bytes, 0, b"EOF");
    bytes
}

fn read_dxf(bytes: Vec<u8>) -> CadDocument {
    DxfReader::from_reader(Cursor::new(bytes)).expect("open DXF")
        .read().expect("read DXF")
}

#[test]
fn ascii_writer_emits_one_typed_isolines_group() {
    for version in VERSIONS {
        for value in VALUES {
            let doc = source(version, value);
            let bytes = DxfWriter::new(&doc).write_to_vec().expect("write ASCII DXF");
            let text = std::str::from_utf8(&bytes).expect("ASCII empty document");
            let lines: Vec<_> = text.lines().map(str::trim).collect();
            assert_eq!(lines.len() % 2, 0, "complete code/value pairs");
            let pairs: Vec<_> = lines.chunks_exact(2)
                .map(|p| (p[0].parse::<i32>().expect("group code"), p[1])).collect();
            let start = pairs.windows(2).position(|p| p == [(0,"SECTION"),(2,"HEADER")])
                .expect("HEADER start") + 2;
            let end = start + pairs[start..].iter().position(|p| *p == (0,"ENDSEC"))
                .expect("HEADER end");
            let field: Vec<_> = (start..end).filter(|&i| pairs[i] == (9,"$ISOLINES")).collect();
            assert_eq!(field.len(), 1, "{version:?}: emit field exactly once, including default");
            let group = pairs.get(field[0] + 1).expect("ISOLINES value");
            assert_eq!(group.0, 70, "{version:?}: i16 header group");
            assert_eq!(group.1.parse::<i16>().unwrap(), value, "{version:?}");
            assert_eq!(doc.header.isolines, value, "writer must not mutate source");
        }
    }
}

#[test]
fn binary_writer_emits_one_typed_isolines_group() {
    let marker = b"\x09\0$ISOLINES\0";
    let header_start = b"\0\0SECTION\0\x02\0HEADER\0";
    let header_end = b"\0\0ENDSEC\0";
    for version in VERSIONS {
        for value in VALUES {
            let doc = source(version, value);
            let bytes = DxfWriter::new_binary(&doc).write_to_vec().expect("write binary DXF");
            assert!(bytes.starts_with(BINARY_SIGNATURE));
            let start = bytes.windows(header_start.len()).position(|p| p == header_start)
                .expect("binary HEADER start") + header_start.len();
            let end = start + bytes[start..].windows(header_end.len()).position(|p| p == header_end)
                .expect("binary HEADER end");
            // Raw framing assertion on a generated empty document, not a
            // general binary DXF parser and never a production byte rewriter.
            let field: Vec<_> = bytes[start..end].windows(marker.len()).enumerate()
                .filter_map(|(n,p)| (p == marker).then_some(start+n)).collect();
            assert_eq!(field.len(), 1, "{version:?}: one ISOLINES field");
            let at = field[0] + marker.len();
            assert_eq!(&bytes[at..at+2], &70u16.to_le_bytes(), "typed group 70");
            assert_eq!(&bytes[at+2..at+4], &value.to_le_bytes(), "{version:?}");
            assert_eq!(doc.header.isolines, value);
        }
    }
}

#[test]
fn existing_ascii_reader_accepts_explicit_default_and_nondefault_literals() {
    for value in VALUES {
        assert_eq!(read_dxf(ascii_fixture(Some(value))).header.isolines, value);
    }
}

#[test]
fn existing_binary_reader_accepts_explicit_default_and_nondefault_literals() {
    for value in VALUES {
        assert_eq!(read_dxf(binary_fixture(Some(value))).header.isolines, value);
    }
}

#[test]
fn absent_isolines_keeps_the_existing_default_four() {
    assert_eq!(CadDocument::new().header.isolines, 4);
    assert_eq!(read_dxf(ascii_fixture(None)).header.isolines, 4);
    assert_eq!(read_dxf(binary_fixture(None)).header.isolines, 4);
}

#[test]
fn ascii_roundtrip_keeps_isolines() {
    for version in VERSIONS {
        for value in VALUES {
            let bytes = DxfWriter::new(&source(version, value)).write_to_vec().unwrap();
            assert_eq!(read_dxf(bytes).header.isolines, value, "{version:?}");
        }
    }
}

#[test]
fn binary_roundtrip_keeps_isolines() {
    for version in VERSIONS {
        for value in VALUES {
            let bytes = DxfWriter::new_binary(&source(version, value)).write_to_vec().unwrap();
            assert_eq!(read_dxf(bytes).header.isolines, value, "{version:?}");
        }
    }
}

#[test]
fn dwg_roundtrip_is_a_separate_unchanged_control() {
    for version in VERSIONS {
        for value in VALUES {
            let bytes = DwgWriter::write_to_vec(&source(version, value)).expect("write DWG");
            let doc = DwgReader::from_stream(Cursor::new(bytes)).read().expect("read DWG");
            assert_eq!(doc.header.isolines, value, "DWG {version:?}");
        }
    }
}
