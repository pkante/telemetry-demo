package com.demo.telemetry

import com.demo.telemetry.common.{OutputWriter, TelemetryEvents}
import com.demo.telemetry.jobs.TelemetryJob
import org.apache.spark.sql.SparkSession

/**
 * Replays a captured events file through one or all jobs in Spark local mode and writes each
 * job's results as sorted JSON lines. This is how test-data/expected/ is produced.
 *
 * Usage: ReplayRunner <job|all> <events.jsonl> <output-dir>
 */
object ReplayRunner {
  def main(args: Array[String]): Unit = {
    val Array(which, input, outDir) = args
    val spark = SparkSession.builder()
      .appName("telemetry-replay")
      .master("local[4]")
      .config("spark.sql.shuffle.partitions", "8")
      .config("spark.ui.enabled", "false")
      .getOrCreate()
    spark.sparkContext.setLogLevel("WARN")

    val events = TelemetryEvents.readFile(spark, input).cache()
    val jobs = if (which == "all") TelemetryJob.all else Seq(TelemetryJob.byName(which))
    jobs.foreach { job =>
      val n = OutputWriter.writeSortedJsonLines(job.transform(events), job.keyColumns, s"$outDir/${job.name}.jsonl")
      println(s"${job.name}: $n rows -> $outDir/${job.name}.jsonl")
    }
    spark.stop()
  }
}
