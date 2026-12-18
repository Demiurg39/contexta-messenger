import 'package:material_ui/material_ui.dart';

import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';

@immutable
class SearchMatchItemModel {
  const SearchMatchItemModel({
    required this.id,
    required this.title,
    required this.chatTitle,
    required this.snippet,
    required this.timeLabel,
    this.messageId,
  });

  final String id;
  final String title;
  final String chatTitle;
  final String snippet;
  final String timeLabel;
  final String? messageId;
}

@immutable
class SearchCitationModel {
  const SearchCitationModel({
    required this.messageId,
    required this.label,
    required this.snippet,
  });

  final String messageId;
  final String label;
  final String snippet;
}

class SearchScreen extends StatefulWidget {
  const SearchScreen({
    super.key,
    required this.onSearchSubmitted,
    required this.onSelectMatch,
    this.onClear,
    this.hasSubmitted = false,
    this.matches = const [],
    this.aiAnswerText,
    this.citations = const [],
    this.onSelectCitation,
    this.scopeLabel,
    this.showFirstOpenTooltip = false,
    this.onDismissTooltip,
    this.isLoading = false,
  });

  final ValueChanged<String> onSearchSubmitted;
  final VoidCallback? onClear;
  final bool hasSubmitted;
  final ValueChanged<SearchMatchItemModel> onSelectMatch;
  final List<SearchMatchItemModel> matches;
  final String? aiAnswerText;
  final List<SearchCitationModel> citations;
  final ValueChanged<String>? onSelectCitation;
  final String? scopeLabel;
  final bool showFirstOpenTooltip;
  final VoidCallback? onDismissTooltip;
  final bool isLoading;

  @override
  State<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends State<SearchScreen> {
  final TextEditingController _controller = TextEditingController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  bool get _isExactPhraseQuery {
    final trimmed = _controller.text.trim();
    return trimmed.length >= 2 &&
        trimmed.startsWith('"') &&
        trimmed.endsWith('"');
  }

  void _submitSearch() {
    final query = _controller.text.trim();
    if (query.isEmpty) {
      widget.onClear?.call();
      return;
    }
    widget.onSearchSubmitted(query);
  }

  void _clearSearch() {
    _controller.clear();
    setState(() {});
    widget.onClear?.call();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;
    final hasQuery = _controller.text.trim().isNotEmpty;

    return Scaffold(
      appBar: AppBar(
        titleSpacing: 0,
        title: Padding(
          padding: const EdgeInsets.only(right: AppSpacing.sm),
          child: TextField(
            controller: _controller,
            autofocus: true,
            textInputAction: TextInputAction.search,
            onChanged: (_) => setState(() {}),
            onSubmitted: (_) => _submitSearch(),
            decoration: InputDecoration(
              hintText: widget.scopeLabel != null
                  ? 'Поиск в «${widget.scopeLabel}»...'
                  : 'Смысл или "точная фраза"...',
              isDense: true,
              prefixIcon: const Icon(Icons.search_rounded, size: 20),
              suffixIcon: hasQuery
                  ? Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        IconButton(
                          key: const Key('search_clear_button'),
                          onPressed: _clearSearch,
                          icon: const Icon(Icons.close_rounded, size: 18),
                          tooltip: 'Очистить',
                        ),
                        IconButton(
                          key: const Key('search_submit_button'),
                          onPressed: widget.isLoading ? null : _submitSearch,
                          icon: Icon(
                            Icons.arrow_forward_rounded,
                            size: 18,
                            color: scheme.primary,
                          ),
                          tooltip: 'Искать',
                        ),
                      ],
                    )
                  : null,
            ),
          ),
        ),
      ),
      body: ListView(
        padding: const EdgeInsets.fromLTRB(
          AppSpacing.md,
          AppSpacing.sm,
          AppSpacing.md,
          AppSpacing.xxl,
        ),
        children: [
          if (widget.showFirstOpenTooltip) ...[
            Container(
              padding: const EdgeInsets.all(AppSpacing.sm + 2),
              margin: const EdgeInsets.only(bottom: AppSpacing.md),
              decoration: BoxDecoration(
                color: scheme.secondaryContainer.withValues(alpha: 0.7),
                borderRadius: AppRadii.cardRadius,
                border: Border.all(color: ext.hairlineBorder),
              ),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Icon(
                    Icons.auto_awesome_rounded,
                    size: 18,
                    color: scheme.onSecondaryContainer,
                  ),
                  const SizedBox(width: AppSpacing.sm),
                  Expanded(
                    child: Text(
                      'Обычный запрос ищет по смыслу с помощью ИИ. '
                          'Возьмите текст в "кавычки", чтобы найти точное совпадение.',
                      style: textTheme.bodySmall?.copyWith(
                        color: scheme.onSecondaryContainer,
                      ),
                    ),
                  ),
                  if (widget.onDismissTooltip != null)
                    InkWell(
                      onTap: widget.onDismissTooltip,
                      borderRadius: AppRadii.chipRadius,
                      child: Padding(
                        padding: const EdgeInsets.all(2),
                        child: Icon(
                          Icons.close_rounded,
                          size: 16,
                          color: scheme.onSecondaryContainer,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
          Row(
            children: [
              Icon(
                _isExactPhraseQuery
                    ? Icons.format_quote_rounded
                    : Icons.auto_awesome_rounded,
                size: 15,
                color: scheme.primary,
              ),
              const SizedBox(width: 6),
              Flexible(
                child: Text(
                  _isExactPhraseQuery
                      ? 'Режим точного совпадения слов'
                      : 'ИИ-поиск по смыслу переписки',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: textTheme.labelMedium?.copyWith(
                    color: scheme.primary,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.sm),
          if (widget.isLoading) ...[
            const Padding(
              padding: EdgeInsets.symmetric(vertical: AppSpacing.xl),
              child: Center(child: CircularProgressIndicator(strokeWidth: 2)),
            ),
          ] else if (!hasQuery || !widget.hasSubmitted) ...[
            _SearchHintCard(
              title: 'Смысловой ИИ-поиск',
              subtitle:
              'Спросите о договорённостях, задачах или решениях — например: «когда демо MVP».',
              icon: Icons.auto_awesome_rounded,
            ),
            const SizedBox(height: AppSpacing.sm),
            _SearchHintCard(
              title: 'Точный поиск по тексту',
              subtitle:
              'Введите фразу в кавычках, например: "flutter_rust_bridge".',
              icon: Icons.format_quote_rounded,
            ),
          ] else ...[
            if (!_isExactPhraseQuery &&
                widget.aiAnswerText != null &&
                widget.aiAnswerText!.trim().isNotEmpty) ...[
              Container(
                padding: const EdgeInsets.all(AppSpacing.md),
                margin: const EdgeInsets.only(bottom: AppSpacing.md),
                decoration: BoxDecoration(
                  color: scheme.surfaceContainerLow,
                  borderRadius: AppRadii.cardRadius,
                  border: Border.all(color: ext.hairlineBorder),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Icon(
                          Icons.auto_awesome_rounded,
                          size: 16,
                          color: scheme.primary,
                        ),
                        const SizedBox(width: 6),
                        Text(
                          'Ответ ИИ',
                          style: textTheme.labelLarge?.copyWith(
                            color: scheme.primary,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: AppSpacing.xs),
                    Text(
                      widget.aiAnswerText!,
                      style: textTheme.bodyMedium,
                    ),
                    if (widget.citations.isNotEmpty) ...[
                      const SizedBox(height: AppSpacing.sm),
                      Wrap(
                        spacing: AppSpacing.xs,
                        runSpacing: AppSpacing.xs,
                        children: widget.citations.map((cit) {
                          return ActionChip(
                            onPressed: widget.onSelectCitation == null
                                ? null
                                : () =>
                                widget.onSelectCitation!(cit.messageId),
                            label: Text(
                              cit.label,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.labelSmall,
                            ),
                            backgroundColor: scheme.surface,
                            side: BorderSide(color: ext.hairlineBorder),
                          );
                        }).toList(),
                      ),
                    ],
                  ],
                ),
              ),
            ],
            if (widget.matches.isEmpty)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: AppSpacing.xl),
                child: Center(
                  child: Text(
                    'Ничего не найдено по запросу',
                    textAlign: TextAlign.center,
                    style: textTheme.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ),
              )
            else
              ...widget.matches.map((item) {
                return Padding(
                  padding: const EdgeInsets.only(bottom: AppSpacing.xs + 2),
                  child: Material(
                    color: scheme.surfaceContainerLow,
                    borderRadius: AppRadii.cardRadius,
                    child: InkWell(
                      onTap: () => widget.onSelectMatch(item),
                      borderRadius: AppRadii.cardRadius,
                      child: Container(
                        padding: const EdgeInsets.all(AppSpacing.sm + 2),
                        decoration: BoxDecoration(
                          borderRadius: AppRadii.cardRadius,
                          border: Border.all(color: ext.hairlineBorder),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Row(
                              children: [
                                Expanded(
                                  child: Text(
                                    item.title.trim().isNotEmpty &&
                                            item.title.trim() !=
                                                item.chatTitle.trim()
                                        ? '${item.title} · ${item.chatTitle}'
                                        : (item.title.trim().isNotEmpty
                                            ? item.title
                                            : item.chatTitle),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: textTheme.labelMedium?.copyWith(
                                      color: scheme.primary,
                                      fontWeight: FontWeight.w600,
                                    ),
                                  ),
                                ),
                                const SizedBox(width: AppSpacing.xs),
                                Text(
                                  item.timeLabel,
                                  style: textTheme.labelSmall,
                                ),
                              ],
                            ),
                            const SizedBox(height: 4),
                            Text(
                              item.snippet,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.bodyMedium,
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                );
              }),
          ],
        ],
      ),
    );
  }
}

class _SearchHintCard extends StatelessWidget {
  const _SearchHintCard({
    required this.title,
    required this.subtitle,
    required this.icon,
  });

  final String title;
  final String subtitle;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    return Container(
      padding: const EdgeInsets.all(AppSpacing.md),
      decoration: BoxDecoration(
        color: scheme.surfaceContainerLow,
        borderRadius: AppRadii.cardRadius,
        border: Border.all(color: ext.hairlineBorder),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(icon, size: 18, color: scheme.onSurfaceVariant),
          const SizedBox(width: AppSpacing.sm),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(title, style: textTheme.titleSmall),
                const SizedBox(height: 2),
                Text(subtitle, style: textTheme.bodySmall),
              ],
            ),
          ),
        ],
      ),
    );
  }
}