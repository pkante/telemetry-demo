package com.demo.telemetry.jobs

import com.demo.telemetry.common.{Privacy, TelemetryEvents}
import org.apache.spark.sql.DataFrame
import org.apache.spark.sql.functions._

/** Flags cars reporting critical trouble codes. Feeds proactive service outreach. */
object DiagnosticsAlerts extends TelemetryJob {
  val name = "diagnostics_alerts"
  val keyColumns = Seq("vin", "dtc_code")

  val CriticalSeverity: Int = 4
  /** High-voltage and drive-unit codes that are critical at any severity. */
  val AlwaysCriticalCodes: Seq[String] = Seq("P0AA6", "P0A80", "P1E00")

  def transform(events: DataFrame): DataFrame = {
    val diag = TelemetryEvents.ofType(events, "diag", Seq("dtc_code", "severity", "ecu"))
    val clean = TelemetryEvents.dropLate(TelemetryEvents.dedup(diag))

    clean
      .where(col("severity") >= lit(CriticalSeverity) || col("dtc_code").isin(AlwaysCriticalCodes: _*))
      .groupBy("vin", "dtc_code")
      .agg(
        min("event_ts").as("first_seen_ts"),
        max("event_ts").as("last_seen_ts"),
        count(lit(1)).as("occurrences"),
        max("severity").as("max_severity"),
        min(struct(col("event_ts"), col("event_id"), col("ecu"), col("lat"), col("lon"))).as("first")
      )
      .select(
        col("vin"),
        col("dtc_code"),
        col("first.ecu").as("ecu"),
        col("first_seen_ts"),
        col("last_seen_ts"),
        col("occurrences"),
        col("max_severity"),
        Privacy.coarse(col("first.lat")).as("lat"),
        Privacy.coarse(col("first.lon")).as("lon")
      )
  }
}
