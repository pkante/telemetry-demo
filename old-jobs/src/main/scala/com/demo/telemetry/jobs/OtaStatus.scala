package com.demo.telemetry.jobs

import com.demo.telemetry.common.TelemetryEvents
import org.apache.spark.sql.DataFrame
import org.apache.spark.sql.functions._

/** Latest over-the-air update status per car and campaign. Feeds OTA rollout decisions. */
object OtaStatus extends TelemetryJob {
  val name = "ota_status"
  val keyColumns = Seq("vin", "campaign_id")

  def transform(events: DataFrame): DataFrame = {
    val ota = TelemetryEvents.ofType(events, "ota", Seq("campaign_id", "target_version", "status"))
    // Late status reports are NOT dropped: a delayed "failed" or "rolled_back" must still
    // be visible to the rollout dashboard. Ordering by event time keeps the latest state correct.
    val clean = TelemetryEvents.dedup(ota)

    clean
      .groupBy("vin", "campaign_id")
      .agg(
        count(lit(1)).as("event_count"),
        max(struct(col("event_ts"), col("event_id"), col("status"), col("target_version"))).as("latest")
      )
      .select(
        col("vin"),
        col("campaign_id"),
        col("latest.target_version").as("target_version"),
        col("latest.status").as("status"),
        col("latest.event_ts").as("status_ts"),
        col("event_count")
      )
  }
}
