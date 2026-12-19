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

  /// Remaining suffix rendered inline after the already-typed text (preserving leading spaces).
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
///   preserving the user's exact typed casing and NEVER stripping leading space
///   from the suffix (preventing glued words like `What willyou`).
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

String _normalizeUnicode(String raw) => raw.toLowerCase().replaceAll('ё', 'е');

String? _matchPrefixSuffix(String typed, String candidate) {
  if (candidate.length <= typed.length) return null;
  final typedNorm = _normalizeUnicode(typed);
  final candidateNorm = _normalizeUnicode(candidate);
  if (!candidateNorm.startsWith(typedNorm)) return null;
  // Preserve leading whitespace in `suffix` strictly so inline rendering never glues words.
  final suffix = candidate.substring(typed.length);
  return suffix.trim().isEmpty ? null : suffix;
}

/// Formats boundary spaces as non-breaking spaces (`\u00A0`) ONLY for the visual
/// inline `Text.rich` overlay so Flutter's TextPainter never collapses or drops
/// the space between the transparent typed prefix and the visible ghost suffix.
({String typedOverlay, String suffixOverlay}) formatInlineOverlaySpans(
  String typed,
  String inlineSuffix,
) {
  final typedOverlay = typed.replaceAll(' ', '\u00A0');
  final suffixOverlay = inlineSuffix.startsWith(' ')
      ? '\u00A0${inlineSuffix.substring(1)}'
      : inlineSuffix;
  return (typedOverlay: typedOverlay, suffixOverlay: suffixOverlay);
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
