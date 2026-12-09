package com.demo.telemetry.jobs

import com.demo.telemetry.common.{Privacy, TelemetryEvents}
import org.apache.spark.sql.DataFrame
import org.apache.spark.sql.functions._

/** Totals energy and time for each charging session per car. Feeds charging experience and energy reporting. */
object ChargingSessions extends TelemetryJob {
  val name = "charging_sessions"
  val keyColumns = Seq("vin", "session_id")

  def transform(events: DataFrame): DataFrame = {
    val charging = TelemetryEvents.ofType(events, "charging", Seq("session_id", "energy_kwh"))
    val clean = TelemetryEvents.dropLate(TelemetryEvents.dedup(charging))

    clean
      .groupBy("vin", "session_id")
      .agg(
        min("event_ts").as("start_ts"),
        max("event_ts").as("end_ts"),
        sum("energy_kwh").as("total_energy_kwh"),
        count(lit(1)).as("event_count"),
        // Charger location = where the session started.
        min(struct(col("event_ts"), col("event_id"), col("lat"), col("lon"))).as("first")
      )
      .select(
        col("vin"),
        col("session_id"),
        col("start_ts"),
        col("end_ts"),
        expr("(end_ts - start_ts) div 1000").as("duration_s"),
        col("total_energy_kwh"),
        col("event_count"),
        Privacy.coarse(col("first.lat")).as("lat"),
        Privacy.coarse(col("first.lon")).as("lon")
      )
  }
}
