# Documentation index

Use this page to find the current source of truth. User-facing overview and install steps are in the bilingual README; engineering requirements and evidence are separated below.

## Start here

| Need | Authoritative page |
| --- | --- |
| Repository rules | [`AGENTS.md`](../AGENTS.md) |
| Workflow, source-of-truth order, worktrees, status vocabulary | [`PROJECT_SYSTEM.md`](PROJECT_SYSTEM.md) |
| Branch roles, PR review, merge and release gates | [`BRANCH_AND_PR.md`](BRANCH_AND_PR.md) |
| Feature specs and acceptance proof | [`specs/INDEX.md`](../specs/INDEX.md) |
| Next project priority | [`ROADMAP.md`](../ROADMAP.md) |
| Resume after interruption | [`HANDOFF.md`](../HANDOFF.md) |
| Contribution and translation rules | [`CONTRIBUTING.md`](../CONTRIBUTING.md) |
| Earlier roadmap/handoff history | [`history/ROADMAP_HISTORY.md`](history/ROADMAP_HISTORY.md), [`history/HANDOFF_HISTORY.md`](history/HANDOFF_HISTORY.md) (reference only) |

## Technical references

| Area | Documents |
| --- | --- |
| Architecture and design | [`INTEGRATION_BLUEPRINT.md`](INTEGRATION_BLUEPRINT.md), [`DECISIONS.md`](DECISIONS.md) |
| Kerosene feature work | [`KEROSENE_PARITY.md`](KEROSENE_PARITY.md), [`KEROSENE_0135_ECOSYSTEM_CROSSWALK.md`](KEROSENE_0135_ECOSYSTEM_CROSSWALK.md), [`KEROSENE_GAP_MAP.md`](KEROSENE_GAP_MAP.md) (historical comparison) |
| Chiev VI feature work | [`CHIEV_VI_GAP_MAP.md`](CHIEV_VI_GAP_MAP.md), [`CHIEV_VI_STATIC_CROSSWALK.md`](CHIEV_VI_STATIC_CROSSWALK.md), [`CHIEV_VI_ORDER_CROSSWALK.md`](CHIEV_VI_ORDER_CROSSWALK.md) |
| Catalogs and menu order | [`DYNAMIC_CATALOG_AUDIT.md`](DYNAMIC_CATALOG_AUDIT.md), [`MENU_ORDER_AUDIT.md`](MENU_ORDER_AUDIT.md) |
| Safety and conflict review | [`CONFLICT_AUDIT.md`](CONFLICT_AUDIT.md) |
| Runtime proof | [`VEHICLE_AUTODRIVE_VERIFICATION.md`](VEHICLE_AUTODRIVE_VERIFICATION.md), [`VIDI_VICE_MENU_VISUALS.md`](VIDI_VICE_MENU_VISUALS.md) |
| Installation, packaging, optional host | [`INSTALL.md`](INSTALL.md), [`SPOTIFY_RADIO.md`](SPOTIFY_RADIO.md) |
| Attribution and license | [`NOTICE.md`](../NOTICE.md), [`LICENSE`](../LICENSE) |

## Evidence boundary

Crosswalks state what was found in a named upstream source. Source maps state what is wired here. Automated checks state what passed on a named revision. Only a runtime record proves behavior in the target build. These are separate claims; use the spec status vocabulary and do not convert mapped rows or test counts into an unqualified completion percentage.
