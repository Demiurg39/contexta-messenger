import '../src/rust/third_party/contexta_common/models.dart';

/// Resolved active Ghost-Text suggestion for the chat composer.
class GhostSuggestion {
  const GhostSuggestion({
    required this.fullText,
    required this.inlineSuffix,
    required this.isFromServer,
  });

  /// Complete message text inserted when the user accepts the suggestion.
  final String fullText;

  /// Remaining suffix rendered inline after the already-typed text.
  final String inlineSuffix;

  /// `true` for server-provided Digital Twin drafts (WS or on-demand);
  /// `false` for Level 0 local SQLite phrase completions.
  final bool isFromServer;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is GhostSuggestion &&
          other.fullText == fullText &&
          other.inlineSuffix == inlineSuffix &&
          other.isFromServer == isFromServer;

  @override
  int get hashCode => Object.hash(fullText, inlineSuffix, isFromServer);
}

/// Computes the active Ghost-Text suggestion given current composer text,
/// an optional server-provided draft, and an optional Level 0 local completion.
///
/// Rules:
/// - Empty input: shows `serverDraft` if present.
/// - Non-empty input matching `serverDraft` case-insensitively as a strict
///   prefix: returns the remaining suffix inline at 0 ms latency while
///   preserving the user's exact typed casing.
/// - Diverged input: falls back to `localSuggestion` when it strictly extends
///   `typed` case-insensitively.
GhostSuggestion? computeGhostSuggestion({
  required String typed,
  String? serverDraft,
  String? localSuggestion,
}) {
  final cleanServer = serverDraft?.trim();
  if (typed.isEmpty) {
    if (cleanServer != null && cleanServer.isNotEmpty) {
      return GhostSuggestion(
        fullText: cleanServer,
        inlineSuffix: cleanServer,
        isFromServer: true,
      );
    }
    return null;
  }

  if (cleanServer != null && cleanServer.isNotEmpty) {
    final suffix = _matchPrefixSuffix(typed, cleanServer);
    if (suffix != null) {
      return GhostSuggestion(
        fullText: '$typed$suffix',
        inlineSuffix: suffix,
        isFromServer: true,
      );
    }
  }

  final cleanLocal = localSuggestion?.trim();
  if (cleanLocal != null && cleanLocal.isNotEmpty) {
    final suffix = _matchPrefixSuffix(typed, cleanLocal);
    if (suffix != null) {
      return GhostSuggestion(
        fullText: '$typed$suffix',
        inlineSuffix: suffix,
        isFromServer: false,
      );
    }
  }

  return null;
}

String? _matchPrefixSuffix(String typed, String candidate) {
  if (candidate.length <= typed.length) return null;
  final typedLower = typed.toLowerCase();
  final candidateLower = candidate.toLowerCase();
  if (!candidateLower.startsWith(typedLower)) return null;
  final suffix = candidate.substring(typed.length);
  return suffix.isEmpty ? null : suffix;
}

/// Classifies implicit Digital Twin feedback when a user sends a message
/// after receiving a server-generated draft.
///
/// - Accepted via Tab/tap and sent unchanged -> [TwinFeedbackOutcome.accepted]
/// - Accepted and edited before sending, OR ignored the server draft and wrote
///   a custom reply -> [TwinFeedbackOutcome.edited]
TwinFeedbackOutcome classifyTwinFeedback({
  required String serverDraft,
  required String sentText,
  required bool wasAccepted,
}) {
  final normalizedDraft = serverDraft.trim();
  final normalizedSent = sentText.trim();
  if (wasAccepted && normalizedSent == normalizedDraft) {
    return TwinFeedbackOutcome.accepted;
  }
  return TwinFeedbackOutcome.edited;
}
