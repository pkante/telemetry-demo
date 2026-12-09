package com.demo.telemetry.jobs

import org.apache.spark.sql.DataFrame

/** A legacy telemetry job: a pure transformation from parsed events to results. */
trait TelemetryJob {
  def name: String
  /** Columns that uniquely identify an output row. */
  def keyColumns: Seq[String]
  def transform(events: DataFrame): DataFrame
}

object TelemetryJob {
  val all: Seq[TelemetryJob] = Seq(ChargingSessions, BatteryHealth, OtaStatus, DiagnosticsAlerts, CabinClimate)

  def byName(name: String): TelemetryJob =
    all.find(_.name == name).getOrElse(sys.error(s"unknown job '$name', expected one of ${all.map(_.name).mkString(", ")}"))
}
