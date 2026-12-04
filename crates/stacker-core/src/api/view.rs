//! View-data: plain, owned snapshots of what the screens show (API-01).
//! Nothing here borrows from the session or names a worker type.

/// A color-neutral meaning the UI maps onto its palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformChoice {
    Auto,
    Reposition,
    ScaleTranslation,
    Similarity,
    Perspective,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FusionChoice {
    DepthMap,
    Pyramid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKey {
    SmoothingRadius,
    TransitionWidth,
    PyramidLevels,
    ActivityWindow,
}

/// A quick action on the frames of one group (decodable frames only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramesOp {
    AllOn,
    AllOff,
    Invert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmKind {
    Regroup,
    LeaveDuringBatch,
}

/// A question the user must answer before a command goes ahead.
#[derive(Clone, Debug, PartialEq)]
pub struct Confirmation {
    pub kind: ConfirmKind,
    pub title: String,
    pub body: String,
    pub cancel_label: String,
    pub confirm_label: String,
    pub destructive: bool,
}
