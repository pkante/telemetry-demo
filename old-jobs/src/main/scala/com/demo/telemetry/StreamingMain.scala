package com.demo.telemetry

import com.demo.telemetry.common.TelemetryEvents
import com.demo.telemetry.jobs.TelemetryJob
import org.apache.spark.sql.{DataFrame, SparkSession}
import org.apache.spark.sql.functions._

/**
 * Production entry point: consumes the vehicle telemetry topic from Kafka and runs one job
 * in micro-batches. Each batch re-aggregates the job's state table (checkpointed), which is
 * what makes these jobs expensive to run at fleet scale.
 *
 * Usage: StreamingMain <job> <bootstrap-servers> <topic> <checkpoint-dir> <output-path>
 */
object StreamingMain {
  def main(args: Array[String]): Unit = {
    val Array(jobName, servers, topic, checkpoint, output) = args
    val job = TelemetryJob.byName(jobName)
    val spark = SparkSession.builder().appName(s"telemetry-${job.name}").getOrCreate()

    val raw = spark.readStream
      .format("kafka")
      .option("kafka.bootstrap.servers", servers)
      .option("subscribe", topic)
      .option("startingOffsets", "earliest")
      .load()
      .select(col("value").cast("string").as("value"))

    raw.writeStream
      .option("checkpointLocation", checkpoint)
      .foreachBatch { (batch: DataFrame, _: Long) =>
        val events = TelemetryEvents.parse(batch)
        job.transform(events).write.mode("overwrite").parquet(s"$output/${job.name}")
      }
      .start()
      .awaitTermination()
  }
}
