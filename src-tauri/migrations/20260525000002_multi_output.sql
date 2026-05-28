-- Multi-output job support and additional input paths for archive compress.
--
-- output_is_dir: when 1, output_path is a directory containing multiple files
--               (PDF→pages, archive extract). The UI shows "Open folder" CTA.
--
-- additional_inputs: JSON array of extra input paths for archive compress with
--                    multiple source files, e.g. '["a.txt","b.png"]'. Needed
--                    so the retry path can reconstruct the full input set.

ALTER TABLE jobs ADD COLUMN output_is_dir    INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN additional_inputs TEXT;
