package com.demo.telemetry.common

import java.nio.charset.StandardCharsets
import java.nio.file.{Files, Paths}

import org.apache.spark.sql.DataFrame

/** Writes a small result set as one sorted JSON-lines file (used for replays and reconciliation). */
object OutputWriter {
  def writeSortedJsonLines(result: DataFrame, sortKeys: Seq[String], path: String): Long = {
    val lines = result.orderBy(sortKeys.map(result.col): _*).toJSON.collect()
    val p = Paths.get(path)
    Option(p.getParent).foreach(Files.createDirectories(_))
    Files.write(p, (lines.mkString("\n") + "\n").getBytes(StandardCharsets.UTF_8))
    lines.length.toLong
  }
}
