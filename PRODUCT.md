<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
SPDX-License-Identifier: Apache-2.0
-->

# Real8:Valuation - regression model and appraisals

The regression model and appraisals. Regression rows per postal prefix are compared at three tiers; an appraisal returns sale and lease estimates with the accuracy tier of the prefix that matched.

## Use cases

- An appraisal matches the full six-character prefix (tier 3), then the five-character prefix (tier 2), then the four-character prefix (tier 1).
- No matching prefix returns zero with accuracy tier zero, never a fabricated value.
- A postal code must be six characters after normalization.
- The tax, area and tax-per-area bands refuse an implausible input with the band.

## Full documentation

See [architecture](README.md), [detailed design](DESIGN.md), [business
requirements](BUSINESS.md) and the [security model](SECURITY.md).
