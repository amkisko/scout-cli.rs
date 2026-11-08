#!/usr/bin/env ruby
# frozen_string_literal: true

require "json"
require "fileutils"
require "open3"
require "time"
require_relative "lib/pressure_bench"

ROOT = File.expand_path("..", __dir__)
CEILINGS_PATH = ENV.fetch(
  "PRESSURE_CEILINGS",
  File.join(ROOT, "benchmarks/ceilings.json")
)
LOADS = ENV.fetch("PRESSURE_LOADS", "10,50,200").split(",").map { |part| Integer(part) }
SAMPLES = Integer(ENV.fetch("PRESSURE_SAMPLES", "3"))
HEADROOM = Float(ENV.fetch("PRESSURE_HEADROOM", "1.15"))
ITERATIONS = Integer(ENV.fetch("PRESSURE_ITERS", "40"))
WARMUP = Integer(ENV.fetch("PRESSURE_WARMUP", "5"))
PACKAGE = ENV.fetch("PRESSURE_PACKAGE", "scoutapm-cli")
EXAMPLE = ENV.fetch("PRESSURE_EXAMPLE", "pressure_bench")
OUTPUT_DIR = File.join(ROOT, "benchmarks/output")

PROPOSE_BASIS = {
  "wall_ms" => "max",
  "cpu_ms" => "max",
  "peak_rss_bytes" => "median",
  "parse_p95_us" => "max",
  "resolve_p95_us" => "max",
  "render_p95_us" => "max",
  "lock_p95_us" => "max"
}.freeze

gate = ARGV.include?("--gate")
propose = ARGV.include?("--propose")
write = ARGV.include?("--write")
self_test = ARGV.include?("--self-test") || ARGV.include?("--calibrate") || ENV["SCENARIO"] == "calibrate"

if self_test
  sample = <<~TEXT
    parse p50_us=9.0 p95_us=11.0
    resolve p50_us=1000.0 p95_us=1500.5
    render p50_us=20.0 p95_us=25.0
    lock p50_us=30.0 p95_us=40.0
    fixture ops=10 output_sha256=sha256:abc
    resources wall_ms=3.5 cpu_ms=2.25 peak_rss_bytes=4096000 iterations=40 warmup=5
  TEXT
  parsed = PressureBench.parse_probe_output(sample)
  abort("calibrate: resolve mismatch") unless parsed["resolve_p95_us"] == 1500.5
  abort("calibrate: parse mismatch") unless parsed["parse_p95_us"] == 11.0
  abort("calibrate: render mismatch") unless parsed["render_p95_us"] == 25.0
  abort("calibrate: lock mismatch") unless parsed["lock_p95_us"] == 40.0
  abort("calibrate: wall mismatch") unless parsed["wall_ms"] == 3.5
  summary = PressureBench.summarize([parsed, parsed.merge("wall_ms" => 4.5)])
  abort("calibrate: median failed") unless summary["wall_ms"]["median"] == 4.0

  # One live harness sample proves stage lines parse separately from wall.
  live_out, live_err, live_status = Open3.capture3(
    {"PRESSURE_OPS" => "5", "PRESSURE_ITERS" => "3", "PRESSURE_WARMUP" => "1"},
    "cargo", "run", "--release", "-q", "-p", PACKAGE, "--example", EXAMPLE,
    chdir: ROOT
  )
  warn(live_err) unless live_err.empty?
  abort("calibrate: live probe failed") unless live_status.success?
  live = PressureBench.parse_probe_output(live_out)
  abort("calibrate: live stages not distinct") if [
    live["parse_p95_us"], live["resolve_p95_us"], live["render_p95_us"], live["lock_p95_us"]
  ].uniq.length < 2 && live["wall_ms"] <= 0
  puts "pressure-bench calibrate ok stages_distinct=true order_ok=true live_wall_ms=#{live['wall_ms']}"
  exit 0
end

def run_probe!(ops)
  env = {
    "PRESSURE_OPS" => ops.to_s,
    "PRESSURE_ITERS" => ITERATIONS.to_s,
    "PRESSURE_WARMUP" => WARMUP.to_s
  }
  output, error, status = Open3.capture3(
    env,
    "cargo", "run", "--release", "-q", "-p", PACKAGE, "--example", EXAMPLE,
    chdir: ROOT
  )
  warn(error) unless error.empty?
  abort("probe failed at ops=#{ops}\n#{output}") unless status.success?
  PressureBench.parse_probe_output(output)
end

started_at = Time.now.utc.iso8601
summaries = {}
LOADS.each do |load|
  samples = Array.new(SAMPLES) { run_probe!(load) }
  summaries[load] = PressureBench.summarize(samples)
  median = summaries[load]
  puts(
    "load=#{load} wall_ms=#{median['wall_ms']['median']} " \
    "cpu_ms=#{median['cpu_ms']['median']} " \
    "peak_rss_bytes=#{median['peak_rss_bytes']['median']} " \
    "resolve_p95_us=#{median['resolve_p95_us']['median']} " \
    "parse_p95_us=#{median['parse_p95_us']['median']} " \
    "render_p95_us=#{median['render_p95_us']['median']} " \
    "lock_p95_us=#{median['lock_p95_us']['median']} " \
    "network=not_in_scope n=#{SAMPLES}"
  )
end

previous = File.file?(CEILINGS_PATH) ? JSON.parse(File.read(CEILINGS_PATH)) : nil
proposed = if propose
  PressureBench.propose_ceilings(
    summaries,
    headroom: HEADROOM,
    previous: previous,
    basis: PROPOSE_BASIS
  )
end

if write
  abort("--write requires --propose") unless proposed
  File.write(CEILINGS_PATH, JSON.pretty_generate(proposed) + "\n")
  puts "wrote #{CEILINGS_PATH}"
end

failures = []
if gate
  abort("--gate requires #{CEILINGS_PATH}") unless previous
  failures = PressureBench.gate_failures(summaries, previous)
  failures.each do |failure|
    warn(
      "GATE FAIL load=#{failure['load']} series=#{failure['series']} " \
      "measured=#{failure['measured']} ceiling=#{failure['ceiling']}"
    )
  end
end

FileUtils.mkdir_p(OUTPUT_DIR)
stamp = Time.now.utc.strftime("%Y%m%d%H%M%S")
report = {
  "started_at" => started_at,
  "finished_at" => Time.now.utc.iso8601,
  "loads" => LOADS,
  "samples" => SAMPLES,
  "summaries" => summaries,
  "proposed" => proposed,
  "gate_failures" => failures,
  "pass" => failures.empty?
}
path = File.join(OUTPUT_DIR, "#{stamp}_pressure.json")
File.write(path, JSON.pretty_generate(report) + "\n")
puts "report=#{path} pass=#{failures.empty?}"
exit(failures.empty? ? 0 : 1)
