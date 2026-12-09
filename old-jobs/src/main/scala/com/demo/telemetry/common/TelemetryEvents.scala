package com.demo.telemetry.common

import org.apache.spark.sql.{Column, DataFrame, SparkSession}
import org.apache.spark.sql.functions._
import org.apache.spark.sql.types._

/** Raw vehicle-to-cloud telemetry envelope shared by every job. */
object TelemetryEvents {

  /** Events that arrive more than this long after they happened are dropped by most jobs. */
  val LateCutoffMs: Long = 10 * 60 * 1000L

  val CorruptRecord = "_corrupt_record"

  val schema: StructType = StructType(Seq(
    StructField("event_id", StringType),
    StructField("vin", StringType),
    StructField("event_type", StringType),
    StructField("event_ts", LongType),
    StructField("ingest_ts", LongType),
    StructField("lat", DoubleType),
    StructField("lon", DoubleType),
    // charging
    StructField("session_id", StringType),
    StructField("energy_kwh", DoubleType),
    // battery
    StructField("soh_pct", DoubleType),
    StructField("soc_pct", DoubleType),
    StructField("cell_temp_c", DoubleType),
    // ota
    StructField("campaign_id", StringType),
    StructField("target_version", StringType),
    StructField("status", StringType),
    // diag
    StructField("dtc_code", StringType),
    StructField("severity", IntegerType),
    StructField("ecu", StringType),
    // hvac
    StructField("cabin_temp_c", DoubleType),
    StructField("outside_temp_c", DoubleType),
    StructField("hvac_kw", DoubleType),
    StructField(CorruptRecord, StringType)
  ))

  val envelopeFields: Seq[String] = Seq("event_id", "vin", "event_type", "event_ts", "ingest_ts", "lat", "lon")

  /** Parses raw JSON lines. Broken lines (bad JSON, wrong types) are dropped. */
  def parse(raw: DataFrame): DataFrame =
    raw
      .select(from_json(col("value"), schema, Map("mode" -> "PERMISSIVE", "columnNameOfCorruptRecord" -> CorruptRecord)).as("e"))
      .select("e.*")
      .where(col(CorruptRecord).isNull)
      .drop(CorruptRecord)

  def readFile(spark: SparkSession, path: String): DataFrame =
    parse(spark.read.text(path))

  /** Keeps events of one type that carry every envelope field plus the job's required fields. */
  def ofType(events: DataFrame, eventType: String, required: Seq[String]): DataFrame =
    (envelopeFields ++ required).foldLeft(events.where(col("event_type") === eventType)) { (df, f) =>
      df.where(col(f).isNotNull)
    }

  /** Kafka delivers at-least-once: the same event can arrive more than once. */
  def dedup(events: DataFrame): DataFrame = events.dropDuplicates("event_id")

  def isOnTime: Column = (col("ingest_ts") - col("event_ts")) <= lit(LateCutoffMs)

  def dropLate(events: DataFrame): DataFrame = events.where(isOnTime)
}
