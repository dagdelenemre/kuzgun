//! İçerik yerleşiminde kullanılan dikdörtgen (fiziksel piksel). Windows'ta Win32 RECT'in kendisi,
//! diğer sistemlerde aynı alan adlarına sahip bir eşi: yerleşim kodu her iki sistemde de aynı kalır.

#[cfg(windows)]
pub use windows::Win32::Foundation::RECT;

#[cfg(not(windows))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::upper_case_acronyms)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
