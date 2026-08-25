use std::{
    fmt::{self, Display, Formatter},
    ops::{Add, Sub},
};

use nonmax::NonMaxU32;

/// Convert a `usize` index to the typed index stored in bytecode. The target
/// type is inferred from the use site.
#[must_use]
#[inline]
pub fn idx<T>(v: usize) -> T
where
    T: TryFrom<usize>,
    T::Error: fmt::Debug,
{
    if cfg!(debug_assertions) {
        T::try_from(v).expect("indices fit in the target type")
    } else {
        // SAFETY: All indices come from the compiler that is considered
        // infallible by the VM
        unsafe { T::try_from(v).unwrap_unchecked() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct StackIndex(pub u32);

impl StackIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0 as usize
    }

    #[inline]
    pub fn checked_sub(self, rhs: u32) -> Option<Self> {
        self.0.checked_sub(rhs).map(Self)
    }
}

impl TryFrom<usize> for StackIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        u32::try_from(value).map_or(Err(()), |v| Ok(Self(v)))
    }
}

impl Add<u32> for StackIndex {
    type Output = Self;

    fn add(self, rhs: u32) -> Self::Output {
        Self(self.0 + rhs)
    }
}

impl Sub<u32> for StackIndex {
    type Output = Self;

    fn sub(self, rhs: u32) -> Self::Output {
        Self(self.0 - rhs)
    }
}

impl Add<LocalIndex> for StackIndex {
    type Output = Self;

    fn add(self, rhs: LocalIndex) -> Self::Output {
        Self(self.0 + rhs.0)
    }
}

impl Display for StackIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ConstantIndex(pub u32);

impl ConstantIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<usize> for ConstantIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        u32::try_from(value).map_or(Err(()), |v| Ok(Self(v)))
    }
}

impl Display for ConstantIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LocalIndex(pub u32);

impl LocalIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<usize> for LocalIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        u32::try_from(value).map_or(Err(()), |v| Ok(Self(v)))
    }
}

impl Sub for LocalIndex {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0 - rhs.0)
    }
}

impl Display for LocalIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct UpvalueIndex(pub u32);

impl UpvalueIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<usize> for UpvalueIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        u32::try_from(value).map_or(Err(()), |v| Ok(Self(v)))
    }
}

impl Display for UpvalueIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ChunkId(pub u32);

impl ChunkId {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<usize> for ChunkId {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        u32::try_from(value).map_or(Err(()), |v| Ok(Self(v)))
    }
}

impl Display for ChunkId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CodeOffset(pub u32);

impl CodeOffset {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<usize> for CodeOffset {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        u32::try_from(value).map_or(Err(()), |v| Ok(Self(v)))
    }
}

impl Display for CodeOffset {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ---------------------------------------------------------------------------
// Sentinel-based optional indices (u32::MAX == None)
// ---------------------------------------------------------------------------
//
// These are 4-byte niche-optimized replacements for `Option<Index>` (which is
// 8 bytes because the inner `u32` has no niche). The `nonmax` crate is used
// as the sentinel implementation: `NonMaxU32` cannot hold `u32::MAX`, so
// `Option<NonMaxU32>` is 4 bytes. We expose typed wrappers for ergonomics
// and to keep `LocalIndex` itself as a plain `u32` (preserving existing call
// sites and `idx()`).

macro_rules! define_optional {
    ($opt_name:ident, $inner:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(transparent)]
        pub struct $opt_name(pub u32);

        impl $opt_name {
            pub const NONE: Self = Self(u32::MAX);

            #[inline]
            #[must_use]
            pub const fn none() -> Self {
                Self::NONE
            }

            #[inline]
            #[must_use]
            pub fn some(idx: $inner) -> Self {
                debug_assert!(
                    idx.0 != u32::MAX,
                    "index value u32::MAX is reserved for None"
                );
                Self(idx.0)
            }

            #[inline]
            #[must_use]
            pub const fn is_none(self) -> bool {
                self.0 == u32::MAX
            }

            #[inline]
            #[must_use]
            pub const fn is_some(self) -> bool {
                !self.is_none()
            }

            #[inline]
            #[must_use]
            pub fn into_option(self) -> Option<$inner> {
                if self.is_none() {
                    None
                } else {
                    Some($inner(self.0))
                }
            }

            #[inline]
            #[must_use]
            pub fn from_option(opt: Option<$inner>) -> Self {
                match opt {
                    Some(v) => Self::some(v),
                    None => Self::none(),
                }
            }

            #[inline]
            #[must_use]
            pub fn and_then<U>(self, f: impl FnOnce($inner) -> Option<U>) -> Option<U> {
                self.into_option().and_then(f)
            }

            #[inline]
            #[must_use]
            pub fn map<U>(self, f: impl FnOnce($inner) -> U) -> Option<U> {
                self.into_option().map(f)
            }

            #[inline]
            #[must_use]
            pub fn unwrap_or(self, default: $inner) -> $inner {
                self.into_option().unwrap_or(default)
            }

            /// View as `Option<NonMaxU32>` for niche verification.
            #[inline]
            #[must_use]
            pub fn as_nonmax(self) -> Option<NonMaxU32> {
                NonMaxU32::new(self.0)
            }
        }

        impl Default for $opt_name {
            fn default() -> Self {
                Self::NONE
            }
        }

        impl From<Option<$inner>> for $opt_name {
            fn from(opt: Option<$inner>) -> Self {
                Self::from_option(opt)
            }
        }

        impl From<$opt_name> for Option<$inner> {
            fn from(opt: $opt_name) -> Self {
                opt.into_option()
            }
        }

        impl Display for $opt_name {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                if let Some(v) = self.into_option() {
                    write!(f, "{}", v.0)
                } else {
                    write!(f, "none")
                }
            }
        }

        impl TryFrom<usize> for $opt_name {
            type Error = ();

            fn try_from(value: usize) -> Result<Self, Self::Error> {
                if value == u32::MAX as usize {
                    Ok(Self::NONE)
                } else {
                    Ok(Self::some(<$inner>::try_from(value)?))
                }
            }
        }
    };
}

define_optional!(OptionalLocalIndex, LocalIndex);
define_optional!(OptionalConstantIndex, ConstantIndex);
define_optional!(OptionalStackIndex, StackIndex);
define_optional!(OptionalUpvalueIndex, UpvalueIndex);
define_optional!(OptionalChunkId, ChunkId);
define_optional!(OptionalCodeOffset, CodeOffset);

#[cfg(test)]
mod sentinel_tests {
    use super::*;

    #[test]
    fn optional_local_is_four_bytes() {
        assert_eq!(std::mem::size_of::<OptionalLocalIndex>(), 4);
        assert_eq!(std::mem::size_of::<Option<LocalIndex>>(), 8);
    }

    #[test]
    fn sentinel_roundtrip() {
        let some = OptionalLocalIndex::some(LocalIndex(42));
        assert_eq!(some.into_option(), Some(LocalIndex(42)));
        assert_eq!(OptionalLocalIndex::none().into_option(), None);
        assert_eq!(
            OptionalLocalIndex::from_option(None),
            OptionalLocalIndex::none()
        );
        assert_eq!(
            OptionalLocalIndex::from_option(Some(LocalIndex(1))),
            OptionalLocalIndex::some(LocalIndex(1))
        );
    }

    #[test]
    fn nonmax_niche_matches_sentinel() {
        // Verify our sentinel matches `nonmax`'s niche: `Option<NonMaxU32>` is 4 bytes.
        assert_eq!(std::mem::size_of::<Option<NonMaxU32>>(), 4);
        assert_eq!(OptionalLocalIndex::none().as_nonmax(), None);
        assert_eq!(
            OptionalLocalIndex::some(LocalIndex(0)).as_nonmax(),
            NonMaxU32::new(0)
        );
    }
}
