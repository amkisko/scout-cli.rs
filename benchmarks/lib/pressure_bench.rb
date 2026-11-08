# frozen_string_literal: true

require "json"

module PressureBench
  SAMPLE_KEYS = %w[
    wall_ms cpu_ms peak_rss_bytes
    parse_p95_us resolve_p95_us render_p95_us lock_p95_us
  ].freeze

  module_function

  def parse_fields(line)
    fields = {}
    line.to_s.scan(/(\w+)=([0-9.]+|sha256:[0-9a-f]+|not_in_scope)/) do |key, value|
      fields[key] =
        if value == "not_in_scope" || value.start_with?("sha256:")
          value
        elsif value.include?(".")
          Float(value)
        else
          Integer(value)
        end
    end
    fields
  end

  def parse_probe_output(text)
    stages = {}
    %w[parse resolve render lock].each do |stage|
      fields = parse_fields(text[/^#{stage} ([^\n]+)/, 1])
      raise "missing #{stage} line" if fields.empty?
      stages["#{stage}_p95_us"] = fields.fetch("p95_us")
    end
    resources = parse_fields(text[/^resources ([^\n]+)/, 1])
    raise "missing resources line" if resources.empty?
    fixture = parse_fields(text[/^fixture ([^\n]+)/, 1])

    stages.merge(
      "wall_ms" => resources.fetch("wall_ms"),
      "cpu_ms" => resources.fetch("cpu_ms"),
      "peak_rss_bytes" => resources.fetch("peak_rss_bytes"),
      "output_sha256" => fixture["output_sha256"],
      "ops" => fixture["ops"]
    )
  end

  def median(values)
    ordered = values.sort
    middle = ordered.length / 2
    return ordered[middle] if ordered.length.odd?

    (ordered[middle - 1] + ordered[middle]) / 2.0
  end

  def summarize(samples)
    SAMPLE_KEYS.to_h do |key|
      values = samples.map { |sample| sample.fetch(key) }
      [key, {"n" => values.length, "median" => median(values), "max" => values.max, "raw" => values}]
    end
  end

  def propose_ceilings(summaries, headroom:, previous: nil, basis: {})
    loads = summaries.to_h do |load, summary|
      ceilings = SAMPLE_KEYS.to_h do |key|
        series_basis = basis.fetch(key, key == "peak_rss_bytes" ? "median" : "max")
        raw = summary.fetch(key)
        value = series_basis == "median" ? raw.fetch("median") : raw.fetch("max")
        proposed = (value * headroom).ceil
        if previous && previous.dig("loads", load.to_s, key)
          proposed = [proposed, previous["loads"][load.to_s][key]].min
        end
        [key, proposed]
      end
      [load.to_s, ceilings]
    end
    {
      "version" => 1,
      "headroom" => headroom,
      "propose_basis" => basis,
      "loads" => loads
    }
  end

  def gate_failures(summaries, ceilings)
    failures = []
    ceilings.fetch("loads").each do |load, limits|
      summary = summaries[load] || summaries[load.to_i] || summaries[load.to_s]
      raise "no samples for load #{load}" unless summary

      limits.each do |key, limit|
        measured = summary.fetch(key).fetch("median")
        next if measured <= limit

        failures << {
          "load" => load,
          "series" => key,
          "measured" => measured,
          "ceiling" => limit
        }
      end
    end
    failures
  end
end
