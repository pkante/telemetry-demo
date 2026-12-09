//! OTA status: latest over-the-air update status per car and campaign.
//!
//! Port of `old-jobs/.../jobs/OtaStatus.scala`. Feeds OTA rollout decisions.
//!
//! Unlike most jobs, late status reports are kept: a delayed "failed" or "rolled_back" must
//! still reach the rollout dashboard. Picking the latest status by event time keeps the
//! result correct regardless of when a report arrives.

use std::collections::BTreeMap;

use serde::Serialize;
use telemetry_core::{Dedup, Job, RawEvent};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CampaignStatus {
    pub vin: String,
    pub campaign_id: String,
    pub target_version: String,
    pub status: String,
    pub status_ts: i64,
    pub event_count: i64,
}

#[derive(Debug)]
struct CampaignState {
    event_count: i64,
    /// (event_ts, event_id, status, target_version) of the latest event; ties broken by event id.
    latest: (i64, String, String, String),
}

#[derive(Debug, Default)]
pub struct OtaStatus {
    dedup: Dedup,
    campaigns: BTreeMap<(String, String), CampaignState>,
}

impl Job for OtaStatus {
    type Output = CampaignStatus;
    const NAME: &'static str = "ota_status";

    fn accept(&mut self, event: &RawEvent) {
        let Some(env) = event.envelope_of_type("ota") else {
            return;
        };
        let (Some(campaign_id), Some(target_version), Some(status)) = (
            event.campaign_id.as_deref(),
            event.target_version.as_deref(),
            event.status.as_deref(),
        ) else {
            return;
        };
        if !self.dedup.first_seen(env.event_id) {
            return;
        }

        let latest = (
            env.event_ts,
            env.event_id.to_owned(),
            status.to_owned(),
            target_version.to_owned(),
        );
        let state = self
            .campaigns
            .entry((env.vin.to_owned(), campaign_id.to_owned()))
            .or_insert_with(|| CampaignState {
                event_count: 0,
                latest: latest.clone(),
            });
        state.event_count += 1;
        if latest > state.latest {
            state.latest = latest;
        }
    }

    fn finish(self) -> Vec<CampaignStatus> {
        self.campaigns
            .into_iter()
            .map(|((vin, campaign_id), s)| {
                let (status_ts, _, status, target_version) = s.latest;
                CampaignStatus {
                    vin,
                    campaign_id,
                    target_version,
                    status,
                    status_ts,
                    event_count: s.event_count,
                }
            })
            .collect()
    }
}
