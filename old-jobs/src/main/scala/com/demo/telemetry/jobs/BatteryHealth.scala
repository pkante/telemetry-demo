package com.demo.telemetry.jobs

import com.demo.telemetry.common.{Privacy, TelemetryEvents}
import org.apache.spark.sql.DataFrame
import org.apache.spark.sql.functions._

/**
 * Averages battery readings per car in 5-minute tumbling windows (by event time)
 * and flags unhealthy batteries. Feeds warranty and service.
 */
object BatteryHealth extends TelemetryJob {
  val name = "battery_health"
  val keyColumns = Seq("vin", "window_start")

  val WindowMs: Long = 5 * 60 * 1000L
  val MinHealthySohPct: Double = 80.0
  val MaxSafeCellTempC: Double = 55.0

  def transform(events: DataFrame): DataFrame = {
    val battery = TelemetryEvents.ofType(events, "battery", Seq("soh_pct", "soc_pct", "cell_temp_c"))
    val clean = TelemetryEvents.dropLate(TelemetryEvents.dedup(battery))

    clean
      .withColumn("window_start", col("event_ts") - pmod(col("event_ts"), lit(WindowMs)))
      .groupBy("vin", "window_start")
      .agg(
        count(lit(1)).as("reading_count"),
        avg("soh_pct").as("avg_soh_pct"),
        min("soh_pct").as("min_soh_pct"),
        avg("soc_pct").as("avg_soc_pct"),
        max("cell_temp_c").as("max_cell_temp_c"),
        // Last known position in the window, for routing to the nearest service center.
        max(struct(col("event_ts"), col("event_id"), col("lat"), col("lon"))).as("last")
      )
      .select(
        col("vin"),
        col("window_start"),
        (col("window_start") + lit(WindowMs)).as("window_end"),
        col("reading_count"),
        col("avg_soh_pct"),
        col("min_soh_pct"),
        col("avg_soc_pct"),
        col("max_cell_temp_c"),
        (col("min_soh_pct") < lit(MinHealthySohPct) || col("max_cell_temp_c") >= lit(MaxSafeCellTempC)).as("unhealthy"),
        Privacy.coarse(col("last.lat")).as("lat"),
        Privacy.coarse(col("last.lon")).as("lon")
      )
  }
}
