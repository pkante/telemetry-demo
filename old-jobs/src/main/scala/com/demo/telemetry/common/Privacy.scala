package com.demo.telemetry.common

import org.apache.spark.sql.Column
import org.apache.spark.sql.functions._

/**
 * Location is personal data when tied to a VIN. Outputs may only carry coarse
 * locations: coordinates floored to a 0.01 degree grid (~1 km).
 */
object Privacy {
  val GridScale: Double = 100.0

  def coarse(c: Column): Column = floor(c * lit(GridScale)) / lit(GridScale)
}
