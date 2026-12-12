// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt side of the 3D replay.
//!
//! [`assets`] finds the vendored packs and holds the build-time contract
//! metadata. `backend::replay` adapts it to the `Replay` QML singleton. The
//! contract logic is in `rowplay_viewmodel::replay`, which does not use Qt.

pub(crate) mod assets;
