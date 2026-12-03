#!/usr/bin/env ruby
# frozen_string_literal: true

require "json"
require "rbconfig"
require "time"

root = File.expand_path("../..", __dir__)
target = File.expand_path(ENV.fetch("CARGO_TARGET_DIR", "target"), root)
artifact = File.join(target, "release", "scout")
ceiling_bytes = 5_767_168 # 5.5 MiB
command = [ENV.fetch("CARGO", "cargo"), "build", "--locked", "--release", "-p", "scoutapm-cli", "--bin", "scout"]

sample = {
  repository: ENV.fetch("GITHUB_REPOSITORY", "amkisko/scout-cli.rs"),
  run_id: ENV.fetch("GITHUB_RUN_ID", "local-#{Process.pid}"),
  run_attempt: ENV["GITHUB_RUN_ATTEMPT"],
  revision: ENV["GITHUB_SHA"] || IO.popen(["git", "-C", root, "rev-parse", "HEAD"], &:read).strip,
  workflow: ENV.fetch("GITHUB_WORKFLOW", "local"),
  job: ENV.fetch("GITHUB_JOB", "local"),
  step: "Check default scout delivery budget",
  runner: ENV.fetch("SCOUT_DELIVERY_RUNNER", RbConfig::CONFIG.fetch("host")),
  artifact: "scout",
  profile: "default",
  started_at: Time.now.utc.iso8601
}
started = Process.clock_gettime(Process::CLOCK_MONOTONIC)
built = system(*command, chdir: root)
sample[:finished_at] = Time.now.utc.iso8601

puts JSON.generate(sample.merge(
  metric: "wall_seconds",
  tool: "CLOCK_MONOTONIC",
  value: (Process.clock_gettime(Process::CLOCK_MONOTONIC) - started).round(3),
  command: command,
  success: !!built
))
abort("Default scout release build failed.") unless built

bytes = File.size(artifact)
puts JSON.generate(sample.merge(
  metric: "file_bytes",
  tool: "File.size",
  value: bytes,
  ceiling: ceiling_bytes,
  pass: bytes <= ceiling_bytes
))
abort("Default scout binary is #{bytes} bytes, above the #{ceiling_bytes}-byte ceiling.") if bytes > ceiling_bytes
