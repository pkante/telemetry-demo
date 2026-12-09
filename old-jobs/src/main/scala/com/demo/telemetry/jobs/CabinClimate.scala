package com.demo.telemetry.jobs

import com.demo.telemetry.common.{Privacy, TelemetryEvents}
import org.apache.spark.sql.DataFrame
import org.apache.spark.sql.functions._

/**
 * Summarizes cabin climate (HVAC) use per car in 1-hour tumbling windows (by event time) and
 * flags high climate load, which drains range. Feeds range estimation and energy analytics.
 */
object CabinClimate extends TelemetryJob {
  val name = "cabin_climate"
  val keyColumns = Seq("vin", "window_start")

  val WindowMs: Long = 60 * 60 * 1000L
  val HighLoadKw: Double = 6.0
  val ColdOutsideC: Double = -10.0

  def transform(events: DataFrame): DataFrame = {
    val hvac = TelemetryEvents.ofType(events, "hvac", Seq("cabin_temp_c", "outside_temp_c", "hvac_kw"))
    val clean = TelemetryEvents.dropLate(TelemetryEvents.dedup(hvac))

    clean
      .withColumn("window_start", col("event_ts") - pmod(col("event_ts"), lit(WindowMs)))
      .groupBy("vin", "window_start")
      .agg(
        count(lit(1)).as("reading_count"),
        avg("cabin_temp_c").as("avg_cabin_temp_c"),
        min("outside_temp_c").as("min_outside_temp_c"),
        avg("hvac_kw").as("avg_hvac_kw"),
        max("hvac_kw").as("max_hvac_kw"),
        // Where the car was at the start of the window.
        min(struct(col("event_ts"), col("event_id"), col("lat"), col("lon"))).as("first")
      )
      .select(
        col("vin"),
        col("window_start"),
        (col("window_start") + lit(WindowMs)).as("window_end"),
        col("reading_count"),
        col("avg_cabin_temp_c"),
        col("min_outside_temp_c"),
        col("avg_hvac_kw"),
        col("max_hvac_kw"),
        (col("max_hvac_kw") >= lit(HighLoadKw) || col("min_outside_temp_c") <= lit(ColdOutsideC)).as("high_load"),
        Privacy.coarse(col("first.lat")).as("lat"),
        Privacy.coarse(col("first.lon")).as("lon")
      )
  }
}
