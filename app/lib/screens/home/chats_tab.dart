import 'package:material_ui/material_ui.dart';

import '../../models/ui_models.dart';
import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';
import '../../widgets/chat_list_tile.dart';

enum ChatsBulkAction {
  mute,
  enableTwin,
  disableTwin,
  delete,
}

class ChatsTab extends StatelessWidget {
  const ChatsTab({
    super.key,
    required this.headerTitle,
    required this.chats,
    required this.selectedChatIds,
    required this.onChatTap,
    required this.onChatLongPress,
    required this.onBulkAction,
    required this.onExitSelection,
    this.activeChatId,
    this.onOpenHeaderMenu,
    this.onOpenSearch,
    this.onCreateChat,
    this.bottomPadding = AppSpacing.xxl + AppSpacing.xl,
  });

  final String headerTitle;
  final List<ChatListItemModel> chats;
  final Set<String> selectedChatIds;
  final String? activeChatId;
  final ValueChanged<ChatListItemModel> onChatTap;
  final ValueChanged<ChatListItemModel> onChatLongPress;
  final ValueChanged<ChatsBulkAction> onBulkAction;
  final VoidCallback onExitSelection;
  final VoidCallback? onOpenHeaderMenu;
  final VoidCallback? onOpenSearch;
  final VoidCallback? onCreateChat;
  final double bottomPadding;

  bool get _isSelectionMode => selectedChatIds.isNotEmpty;

  bool get _allSelectedHaveTwin {
    final selected =
        chats.where((c) => selectedChatIds.contains(c.id)).toList();
    return selected.isNotEmpty && selected.every((c) => c.isTwinActive);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;
    final allTwinActive = _allSelectedHaveTwin;

    return Scaffold(
      appBar: _isSelectionMode
          ? AppBar(
        leading: IconButton(
          onPressed: onExitSelection,
          icon: const Icon(Icons.close_rounded),
          tooltip: 'Отменить выбор',
        ),
        title: Text(
          'Выбрано: ${selectedChatIds.length}',
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        actions: [
          IconButton(
            onPressed: () => onBulkAction(ChatsBulkAction.mute),
            icon: const Icon(Icons.notifications_off_outlined),
            tooltip: 'Без звука',
          ),
          IconButton(
            key: const Key('chats_bulk_twin_toggle'),
            onPressed: () => onBulkAction(
              allTwinActive
                  ? ChatsBulkAction.disableTwin
                  : ChatsBulkAction.enableTwin,
            ),
            icon: Icon(
              allTwinActive
                  ? Icons.auto_awesome_rounded
                  : Icons.auto_awesome_outlined,
              color: allTwinActive ? ext.twinIndicator : null,
            ),
            tooltip: allTwinActive
                ? 'Выключить цифрового двойника'
                : 'Включить цифрового двойника',
          ),
          IconButton(
            onPressed: () => onBulkAction(ChatsBulkAction.delete),
            icon: Icon(Icons.delete_outline_rounded, color: scheme.error),
            tooltip: 'Удалить выбранные',
          ),
        ],
      )
          : AppBar(
        titleSpacing: AppSpacing.md,
        title: InkWell(
          onTap: onOpenHeaderMenu,
          borderRadius: AppRadii.chipRadius,
          child: Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: AppSpacing.xs,
              vertical: AppSpacing.xxs,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Flexible(
                  child: Text(
                    headerTitle,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: textTheme.headlineSmall,
                  ),
                ),
                if (onOpenHeaderMenu != null) ...[
                  const SizedBox(width: 4),
                  Icon(
                    Icons.keyboard_arrow_down_rounded,
                    size: 20,
                    color: scheme.onSurfaceVariant,
                  ),
                ],
              ],
            ),
          ),
        ),
        actions: [
          if (onOpenSearch != null)
            IconButton(
              onPressed: onOpenSearch,
              icon: const Icon(Icons.search_rounded),
              tooltip: 'Поиск',
            ),
          if (onCreateChat != null)
            IconButton(
              onPressed: onCreateChat,
              icon: const Icon(Icons.edit_square),
              tooltip: 'Новый чат',
            ),
        ],
      ),
      body: chats.isEmpty
          ? Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 280),
          child: Padding(
            padding: const EdgeInsets.all(AppSpacing.lg),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(
                  Icons.forum_outlined,
                  size: 30,
                  color: scheme.onSurfaceVariant,
                ),
                const SizedBox(height: AppSpacing.sm),
                Text(
                  'Список чатов пуст',
                  textAlign: TextAlign.center,
                  style: textTheme.titleSmall,
                ),
                const SizedBox(height: 4),
                Text(
                  'Выберите контакт или начните новый диалог.',
                  textAlign: TextAlign.center,
                  style: textTheme.bodySmall,
                ),
                if (onCreateChat != null) ...[
                  const SizedBox(height: AppSpacing.md),
                  FilledButton.tonal(
                    onPressed: onCreateChat,
                    child: const Text('Новый чат'),
                  ),
                ],
              ],
            ),
          ),
        ),
      )
          : ListView.separated(
        padding: EdgeInsets.only(
          top: AppSpacing.xs,
          bottom: bottomPadding,
        ),
        itemCount: chats.length,
        separatorBuilder: (_, _) => Padding(
          padding: const EdgeInsets.only(
            left: 76,
            right: AppSpacing.md,
          ),
          child: Divider(height: 1, color: ext.hairlineBorder),
        ),
        itemBuilder: (context, index) {
          final chat = chats[index];
          final isSelected = selectedChatIds.contains(chat.id);
          final isActive = activeChatId == chat.id;
          return ChatListTile(
            item: chat,
            isSelected: isSelected,
            isActiveInSplit: isActive,
            onTap: () => onChatTap(chat),
            onLongPress: () => onChatLongPress(chat),
          );
        },
      ),
    );
  }
}