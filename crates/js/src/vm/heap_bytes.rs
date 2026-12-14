//! Byte-backed storage (ArrayBuffer roots and TypedArray views) for
//! `Heap` (split from `heap` for the per-file size cap).

use super::heap::Heap;
use super::value::ObjId;

impl Heap {
    /// Allocates an `ArrayBuffer` or `TypedArray` backed by contiguous raw bytes.
    pub fn alloc_bytes(&mut self, bytes: Vec<u8>, bytes_kind: u8) -> ObjId {
        self.alloc_bytes_raw(Some(bytes), bytes_kind, None, None)
    }

    /// TypedArray view (kind) over `buffer`'s storage at `offset`/`len`
    /// (ECMA-262 23.2.2); registered in `views` so GC keeps both alive.
    pub fn alloc_typed_view(
        &mut self,
        buffer: ObjId,
        offset: usize,
        len: usize,
        kind: u8,
    ) -> ObjId {
        let view = self.alloc_bytes_raw(None, kind, None, None);
        if let Some(obj) = self.object_mut(view) {
            obj.view_of = Some(buffer);
            obj.view_offset = offset;
            obj.view_len = len;
        }
        self.views.push((view, buffer, offset, len));
        view
    }

    /// Resolves a byte-backed object (ArrayBuffer root or TypedArray view,
    /// possibly nested) to `(root id, byte offset in root storage, this
    /// object's window length in bytes)`.
    #[must_use]
    pub fn byte_view(&self, id: ObjId) -> Option<(ObjId, usize, usize)> {
        let first = self.object(id)?;
        let view_len = match first.view_of {
            Some(_) => first.view_len,
            None => first.bytes.as_ref()?.len(),
        };
        let mut root = id;
        let mut offset = 0_usize;
        loop {
            let obj = self.object(root)?;
            match obj.view_of {
                Some(parent) => {
                    offset += obj.view_offset;
                    root = parent;
                }
                None => return obj.bytes.is_some().then_some((root, offset, view_len)),
            }
        }
    }

    /// Whether `id` is byte-backed (an ArrayBuffer root or a TypedArray view).
    #[must_use]
    pub fn is_byte_backed(&self, id: ObjId) -> bool {
        self.byte_view(id).is_some()
    }

    /// Resolved byte window of a byte-backed object, with root and offset.
    #[must_use]
    pub fn typed_window(&self, id: ObjId) -> Option<(ObjId, usize, &[u8])> {
        let (root, offset, len) = self.byte_view(id)?;
        let bytes = self.object(root)?.bytes.as_deref()?;
        let window = bytes.get(offset..offset + len)?;
        Some((root, offset, window))
    }

    /// Mutable resolved byte window (see [`Self::typed_window`]).
    pub fn typed_window_mut(&mut self, id: ObjId) -> Option<(ObjId, usize, &mut [u8])> {
        let (root, offset, len) = self.byte_view(id)?;
        let bytes = self.object_mut(root)?.bytes.as_mut()?;
        let window = bytes.get_mut(offset..offset + len)?;
        Some((root, offset, window))
    }
}
