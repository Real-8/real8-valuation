// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! Shield policy integration for Real8:Valuation - step 5 is the only gate.

/// Evaluate the live policy decision for one request.
pub use sentin8::shield::runtime::require_policy as require;
/// The Shield engine used by the service state.
pub use sentin8::shield::PolicyEngine as Engine;
