ThisBuild / scalaVersion := "2.12.18"
ThisBuild / organization := "com.demo.telemetry"

lazy val root = (project in file("."))
  .settings(
    name := "telemetry-legacy-jobs",
    libraryDependencies ++= Seq(
      "org.apache.spark" %% "spark-sql"            % "3.5.1",
      "org.apache.spark" %% "spark-sql-kafka-0-10" % "3.5.1"
    ),
    fork := true,
    javaOptions ++= Seq(
      "-Xmx2g",
      "--add-opens=java.base/java.lang=ALL-UNNAMED",
      "--add-opens=java.base/java.lang.invoke=ALL-UNNAMED",
      "--add-opens=java.base/java.lang.reflect=ALL-UNNAMED",
      "--add-opens=java.base/java.io=ALL-UNNAMED",
      "--add-opens=java.base/java.net=ALL-UNNAMED",
      "--add-opens=java.base/java.nio=ALL-UNNAMED",
      "--add-opens=java.base/java.util=ALL-UNNAMED",
      "--add-opens=java.base/java.util.concurrent=ALL-UNNAMED",
      "--add-opens=java.base/java.util.concurrent.atomic=ALL-UNNAMED",
      "--add-opens=java.base/sun.nio.ch=ALL-UNNAMED",
      "--add-opens=java.base/sun.nio.cs=ALL-UNNAMED",
      "--add-opens=java.base/sun.security.action=ALL-UNNAMED",
      "--add-opens=java.base/sun.util.calendar=ALL-UNNAMED"
    ),
    Compile / run / connectInput := false,
    outputStrategy := Some(StdoutOutput)
  )
