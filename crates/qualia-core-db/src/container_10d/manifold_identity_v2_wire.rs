// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Field-record validation and little-endian wire helpers for `MID2` v2 manifests.

use super::{
    ManifestV2Error, TypedFieldRecord, BUILTIN_FIELD_KINDS, MANIFOLD_IDENTITY_V2_FIELD_RECORD_SIZE,
    MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};

pub(super) fn validate_fields(
    fields: &[TypedFieldRecord],
    supported_extension_kinds: &[u16],
) -> Result<(), ManifestV2Error> {
    if fields.len() > MANIFOLD_IDENTITY_V2_MAX_FIELDS {
        return Err(ManifestV2Error::TooManyFields {
            got: fields.len(),
            max: MANIFOLD_IDENTITY_V2_MAX_FIELDS,
        });
    }
    let mut previous = 0u64;
    for (index, field) in fields.iter().enumerate() {
        if field.field_id == 0 {
            return Err(ManifestV2Error::InvalidFieldId);
        }
        if index != 0 && field.field_id <= previous {
            return Err(ManifestV2Error::FieldsNotStrictlySorted);
        }
        previous = field.field_id;
        if field.kind == 0 {
            return Err(ManifestV2Error::InvalidFieldKind);
        }
        if !is_known_kind(field.kind, supported_extension_kinds) {
            return Err(ManifestV2Error::UnsupportedFieldKind(field.kind));
        }
        if field.flags != 0 {
            return Err(ManifestV2Error::InvalidFieldFlags(field.flags));
        }
        validate_payload_reference(field, index)?;
    }
    Ok(())
}

pub(super) fn validate_encoded_fields(
    records: &[u8],
    field_count: usize,
    extensions: &[u16],
) -> Result<(), ManifestV2Error> {
    let mut previous = 0u64;
    for index in 0..field_count {
        let start = index * MANIFOLD_IDENTITY_V2_FIELD_RECORD_SIZE;
        let record = &records[start..start + MANIFOLD_IDENTITY_V2_FIELD_RECORD_SIZE];
        let field = decode_field_record(record);
        if field.field_id == 0 {
            return Err(ManifestV2Error::InvalidFieldId);
        }
        if index != 0 && field.field_id <= previous {
            return Err(ManifestV2Error::FieldsNotStrictlySorted);
        }
        previous = field.field_id;
        if field.kind == 0 {
            return Err(ManifestV2Error::InvalidFieldKind);
        }
        if !is_known_kind(field.kind, extensions) {
            return Err(ManifestV2Error::UnsupportedFieldKind(field.kind));
        }
        if field.flags != 0 {
            return Err(ManifestV2Error::InvalidFieldFlags(field.flags));
        }
        if get_u32(record, 24) != 0 || get_u32(record, 44) != 0 {
            return Err(ManifestV2Error::NonZeroReserved { field_index: index });
        }
        validate_payload_reference(&field, index)?;
    }
    Ok(())
}

pub(super) fn validate_payload_reference(
    field: &TypedFieldRecord,
    index: usize,
) -> Result<(), ManifestV2Error> {
    if field.payload_section_id == 0 {
        if field.payload_offset != 0 || field.payload_length != 0 {
            return Err(ManifestV2Error::InvalidPayloadReference { field_index: index });
        }
    } else if field
        .payload_offset
        .checked_add(field.payload_length)
        .is_none()
    {
        return Err(ManifestV2Error::PayloadRangeOverflow { field_index: index });
    }
    Ok(())
}

pub(super) fn is_known_kind(kind: u16, extensions: &[u16]) -> bool {
    BUILTIN_FIELD_KINDS.contains(&kind) || extensions.contains(&kind)
}

pub(super) fn encode_field_record(field: &TypedFieldRecord, out: &mut [u8]) {
    put_u64(out, 0, field.field_id);
    put_u16(out, 8, field.kind);
    put_u16(out, 10, field.flags);
    put_u64(out, 12, field.unit_id);
    put_u32(out, 20, field.payload_section_id);
    put_u32(out, 24, 0);
    put_u64(out, 28, field.payload_offset);
    put_u64(out, 36, field.payload_length);
    put_u32(out, 44, 0);
}

pub(super) fn decode_field_record(bytes: &[u8]) -> TypedFieldRecord {
    TypedFieldRecord {
        field_id: get_u64(bytes, 0),
        kind: get_u16(bytes, 8),
        flags: get_u16(bytes, 10),
        unit_id: get_u64(bytes, 12),
        payload_section_id: get_u32(bytes, 20),
        payload_offset: get_u64(bytes, 28),
        payload_length: get_u64(bytes, 36),
    }
}

pub(super) fn put_u16(out: &mut [u8], offset: usize, value: u16) {
    out[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

pub(super) fn put_u32(out: &mut [u8], offset: usize, value: u32) {
    out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

pub(super) fn put_u64(out: &mut [u8], offset: usize, value: u64) {
    out[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

pub(super) fn get_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

pub(super) fn get_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

pub(super) fn get_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}
