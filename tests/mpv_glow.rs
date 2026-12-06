// Standalone test harness: no running mpv or native host symbols required.
#![allow(dead_code)]
mod mpv {
    #[derive(Clone, Copy)]
    pub struct NodeRef<'a>(pub &'a [u8]);
    pub struct OwnedNode;
    impl OwnedNode { pub fn value(&self) -> NodeRef<'_> { NodeRef(&[]) } }
    impl<'a> NodeRef<'a> {
        pub fn field(&self, _: &str) -> Option<Self> { None }
        pub fn integer(&self) -> Option<i64> { None }
        pub fn text(&self) -> Option<&'a str> { None }
        pub fn bytes(&self) -> Option<&'a [u8]> { None }
    }
}
#[path = "../mpv/rust/src/glow.rs"]
mod glow;
