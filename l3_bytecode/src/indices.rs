use std::{
    fmt::{self, Display, Formatter},
    ops::{Add, Sub},
};

use nonmax::NonMaxUsize;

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
pub struct StackIndex(pub NonMaxUsize);

impl StackIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0.get()
    }

    #[inline]
    pub fn checked_sub(self, rhs: usize) -> Option<Self> {
        self.0
            .get()
            .checked_sub(rhs)
            .and_then(NonMaxUsize::new)
            .map(Self)
    }
}

impl TryFrom<usize> for StackIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        NonMaxUsize::new(value).ok_or(()).map(Self)
    }
}

impl Add<usize> for StackIndex {
    type Output = Self;

    fn add(self, rhs: usize) -> Self::Output {
        Self(
            NonMaxUsize::new(self.0.get() + rhs)
                .expect("StackIndex overflow or sentinel collision"),
        )
    }
}

impl Sub<usize> for StackIndex {
    type Output = Self;

    fn sub(self, rhs: usize) -> Self::Output {
        Self(
            NonMaxUsize::new(self.0.get() - rhs)
                .expect("StackIndex underflow or sentinel collision"),
        )
    }
}

impl Add<LocalIndex> for StackIndex {
    type Output = Self;

    fn add(self, rhs: LocalIndex) -> Self::Output {
        Self(
            NonMaxUsize::new(self.0.get() + rhs.0.get())
                .expect("StackIndex overflow or sentinel collision"),
        )
    }
}

impl Display for StackIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ConstantIndex(pub NonMaxUsize);

impl ConstantIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0.get()
    }
}

impl TryFrom<usize> for ConstantIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        NonMaxUsize::new(value).ok_or(()).map(Self)
    }
}

impl Display for ConstantIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LocalIndex(pub NonMaxUsize);

impl LocalIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0.get()
    }
}

impl TryFrom<usize> for LocalIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        NonMaxUsize::new(value).ok_or(()).map(Self)
    }
}

impl Sub for LocalIndex {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self(
            NonMaxUsize::new(self.0.get() - rhs.0.get())
                .expect("LocalIndex underflow or sentinel collision"),
        )
    }
}

impl Display for LocalIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct UpvalueIndex(pub NonMaxUsize);

impl UpvalueIndex {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0.get()
    }
}

impl TryFrom<usize> for UpvalueIndex {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        NonMaxUsize::new(value).ok_or(()).map(Self)
    }
}

impl Display for UpvalueIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ChunkId(pub NonMaxUsize);

impl ChunkId {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0.get()
    }
}

impl TryFrom<usize> for ChunkId {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        NonMaxUsize::new(value).ok_or(()).map(Self)
    }
}

impl Display for ChunkId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CodeOffset(pub NonMaxUsize);

impl CodeOffset {
    #[inline]
    #[must_use]
    pub const fn as_index(&self) -> usize {
        self.0.get()
    }
}

impl TryFrom<usize> for CodeOffset {
    type Error = ();

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        NonMaxUsize::new(value).ok_or(()).map(Self)
    }
}

impl Display for CodeOffset {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.get())
    }
}

// ---------------------------------------------------------------------------
// Sentinel-based optional indices (usize::MAX == None)
// ---------------------------------------------------------------------------
//
// These are niche-optimized replacements for `Option<Index>` using a sentinel
// value. The `nonmax` crate's `NonMaxUsize` cannot hold `usize::MAX`, so
// `Option<NonMaxUsize>` is niche-optimized, but our typed wrappers preserve
// ergonomics and avoid Option's discriminant overhead at the bytecode level
// while keeping the inner index as `NonMaxUsize`.

macro_rules! define_optional {
    ($opt_name:ident, $inner:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(transparent)]
        pub struct $opt_name(pub usize);

        impl $opt_name {
            pub const NONE: Self = Self(usize::MAX);

            #[inline]
            #[must_use]
            pub const fn none() -> Self {
                Self::NONE
            }

            #[inline]
            #[must_use]
            pub fn some(idx: $inner) -> Self {
                debug_assert!(
                    idx.0.get() != usize::MAX,
                    "index value usize::MAX is reserved for None"
                );
                Self(idx.0.get())
            }

            #[inline]
            #[must_use]
            pub const fn is_none(self) -> bool {
                self.0 == usize::MAX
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
                    Some($inner(
                        NonMaxUsize::new(self.0).expect("optional inner value is not sentinel"),
                    ))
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

            /// View as `Option<NonMaxUsize>` for niche verification.
            #[inline]
            #[must_use]
            pub fn as_nonmax(self) -> Option<NonMaxUsize> {
                NonMaxUsize::new(self.0)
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
                    write!(f, "{}", v.0.get())
                } else {
                    write!(f, "none")
                }
            }
        }

        impl TryFrom<usize> for $opt_name {
            type Error = ();

            fn try_from(value: usize) -> Result<Self, Self::Error> {
                if value == usize::MAX as usize {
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
    fn optional_local_is_niche_optimized() {
        // With NonMaxUsize, Optional wrapper stores raw usize sentinel (size == usize)
        // and Option<LocalIndex> is niche-optimized to same size as LocalIndex (which
        // wraps NonMaxUsize). Both should be pointer-sized.
        assert_eq!(
            std::mem::size_of::<OptionalLocalIndex>(),
            std::mem::size_of::<usize>()
        );
        assert_eq!(
            std::mem::size_of::<Option<LocalIndex>>(),
            std::mem::size_of::<LocalIndex>()
        );
        assert_eq!(
            std::mem::size_of::<LocalIndex>(),
            std::mem::size_of::<usize>()
        );
    }

    #[test]
    fn sentinel_roundtrip() {
        let some = OptionalLocalIndex::some(idx(42));
        assert_eq!(some.into_option(), Some(idx(42)));
        assert_eq!(OptionalLocalIndex::none().into_option(), None);
        assert_eq!(
            OptionalLocalIndex::from_option(None),
            OptionalLocalIndex::none()
        );
        assert_eq!(
            OptionalLocalIndex::from_option(Some(idx(1))),
            OptionalLocalIndex::some(idx(1))
        );
    }

    #[test]
    fn nonmax_niche_matches_sentinel() {
        // Verify our sentinel matches `nonmax`'s niche: `Option<NonMaxUsize>` is
        // niche-optimized to size_of::<usize>().
        assert_eq!(
            std::mem::size_of::<Option<NonMaxUsize>>(),
            std::mem::size_of::<usize>()
        );
        assert_eq!(OptionalLocalIndex::none().as_nonmax(), None);
        assert_eq!(
            OptionalLocalIndex::some(idx(0)).as_nonmax(),
            NonMaxUsize::new(0)
        );
    }
}
