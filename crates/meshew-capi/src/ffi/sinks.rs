// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The capi console sinks (issue #131: split out of ffi.rs): the
//! pass-through HostStderrSink of the femm path and the CaptureSink of
//! the triangulate path (ADR 0031), plus the console-capture tests.

use meshew_io::console::{ConsoleSink, LineEvent, render_line};

/// The capi pass-through console sink (issue #124, ADR 0031): renders
/// each event and writes it to the host stderr, exactly where the core's
/// eprintln! wrote before. This is the femm path sink (issue #128):
/// tangle_mesh_fem sets quiet but does not capture, so pass-through is
/// byte-identical there. The triangulate path uses CaptureSink.
pub(super) struct HostStderrSink;

impl ConsoleSink for HostStderrSink {
    fn emit(&mut self, event: LineEvent<'_>) {
        eprintln!("{}", render_line(&event));
    }
}

/// The capi console sink for the triangulate path (issue #128, ADR 0031
/// amendment): captures every event line into a buffer, mirroring the
/// ConsoleCapture rdbuf redirect in vendor/tangle/tangle_c.cpp. The buffer
/// is discarded on success and on the ApiError paths (the vendor
/// catch(ApiError) discards the capture too); on a pipeline failure it
/// prefixes the reason line in the failure message.
#[derive(Default)]
pub(super) struct CaptureSink {
    pub(super) buffer: String,
}

impl ConsoleSink for CaptureSink {
    fn emit(&mut self, event: LineEvent<'_>) {
        self.buffer.push_str(&render_line(&event));
        self.buffer.push('\n');
    }
}

#[cfg(test)]
mod console_capture_tests {
    //! The compat-rung console capture (issue #128, ADR 0031 amendment):
    //! the triangulate path captures every event line like the vendor
    //! ConsoleCapture, and the failure message assembles from the buffer.

    use super::super::inner::pipeline_failure_message;
    use super::*;
    use meshew_io::mesh::TangleError;

    #[test]
    fn capture_sink_buffers_rendered_lines_in_order() {
        let mut sink = CaptureSink::default();
        sink.emit(LineEvent::MinAngleClamped {
            requested: 61.0,
            limit: 33.8,
        });
        sink.emit(LineEvent::PointsNotInserted { count: 1 });
        assert_eq!(
            sink.buffer,
            "Warning: requested minimum angle 61 exceeds the 33.8 deg termination limit; clamping to 33.8.\nWarning: 1 point could not be inserted (duplicate or unlocatable); left unconnected.\n"
        );
    }

    #[test]
    fn failure_message_prefixes_the_captured_lines() {
        let error = TangleError::Mesh("Error: no mesh was generated.".to_string());
        assert_eq!(
            pipeline_failure_message("Warning: x.\n".to_string(), &error),
            "Warning: x.\nError: no mesh was generated.\n"
        );
    }

    #[test]
    fn failure_message_does_not_duplicate_a_pre_reported_reason() {
        let error = TangleError::QualityLimit("Error: quality refinement stopped.".to_string());
        assert_eq!(
            pipeline_failure_message("Error: quality refinement stopped.\n".to_string(), &error),
            "Error: quality refinement stopped.\n"
        );
    }

    #[test]
    fn failure_message_falls_back_only_when_nothing_was_captured() {
        let silent = TangleError::Mesh(String::new());
        assert_eq!(
            pipeline_failure_message(String::new(), &silent),
            "Error: meshing failed.\n"
        );
        assert_eq!(
            pipeline_failure_message("Warning: x.\n".to_string(), &silent),
            "Warning: x.\n"
        );
    }
}
