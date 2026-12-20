import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../models/ui_models.dart' as ui;
import '../../router/app_router.dart';
import '../../src/rust/third_party/contexta_common/models.dart' as rust;
import '../../state/app_providers.dart';
import '../../state/auth_controller.dart';
import '../../state/chat_controller.dart';
import '../../state/theme_notifier.dart';
import '../../state/twin_memory_controller.dart';
import '../../theme/app_tokens.dart';
import '../../utils/formatters.dart';
import '../home/chats_tab.dart';
import '../home/contacts_tab.dart';
import '../home/home_screen.dart';
import '../home/settings_tab.dart';
import '../profile/edit_profile_screen.dart';
import 'connected_chat_screen.dart';
import 'ui_mappers.dart';

class ConnectedHomeScreen extends ConsumerStatefulWidget {
  const ConnectedHomeScreen({
    super.key,
    this.initialTab = ui.MainNavTab.chats,
  });

  final ui.MainNavTab initialTab;

  @override
  ConsumerState<ConnectedHomeScreen> createState() =>
      _ConnectedHomeScreenState();
}

class _ConnectedHomeScreenState extends ConsumerState<ConnectedHomeScreen> {
  late ui.MainNavTab _currentTab = widget.initialTab;
  UuidValue? _activeChatId;
  UuidValue? _lastUserId;

  Future<void> _showCreateChatDialog(BuildContext context) async {
    final lookupCtrl = TextEditingController();
    final titleCtrl = TextEditingController();
    String? error;

    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) => AlertDialog(
          title: const Text('Новый чат'),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                controller: lookupCtrl,
                decoration: const InputDecoration(
                  labelText: 'Телефон (+...) или @username собеседника',
                ),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: titleCtrl,
                decoration: const InputDecoration(
                  labelText: 'Название (опционально, для группы)',
                ),
              ),
              if (error != null) ...[
                const SizedBox(height: 8),
                Text(
                  error!,
                  style: TextStyle(color: Theme.of(ctx).colorScheme.error),
                ),
              ],
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: const Text('Отмена'),
            ),
            FilledButton(
              onPressed: () async {
                final q = lookupCtrl.text.trim();
                if (q.isEmpty) {
                  setDialogState(() => error = 'Введите телефон или @username');
                  return;
                }
                try {
                  final peer = await ref
                      .read(authRepositoryProvider)
                      .lookupUser(query: q);
                  final groupTitle = titleCtrl.text.trim();
                  final created = await ref
                      .read(chatsProvider.notifier)
                      .createChat(
                        kind: groupTitle.isEmpty
                            ? rust.ChatKind.direct
                            : rust.ChatKind.group,
                        memberIds: [peer.id],
                        title: groupTitle.isEmpty ? null : groupTitle,
                      );
                  if (!ctx.mounted) return;
                  Navigator.of(ctx).pop();
                  setState(() => _activeChatId = created.id);
                  if (mounted) {
                    context.push(AppRoutes.chatDetailPath(created.id.uuid));
                  }
                } catch (e) {
                  setDialogState(() => error = formatUserError(e));
                }
              },
              child: const Text('Создать'),
            ),
          ],
        ),
      ),
    );
  }

  Future<void> _showAddContactDialog(BuildContext context) async {
    final lookupCtrl = TextEditingController();
    final nickCtrl = TextEditingController();
    String? error;

    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) => AlertDialog(
          title: const Text('Добавить контакт'),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                controller: lookupCtrl,
                decoration: const InputDecoration(
                  labelText: 'Телефон (+...) или @username',
                ),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: nickCtrl,
                decoration: const InputDecoration(
                  labelText: 'Имя / заметка (опционально)',
                ),
              ),
              if (error != null) ...[
                const SizedBox(height: 8),
                Text(
                  error!,
                  style: TextStyle(color: Theme.of(ctx).colorScheme.error),
                ),
              ],
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: const Text('Отмена'),
            ),
            FilledButton(
              onPressed: () async {
                final q = lookupCtrl.text.trim();
                if (q.isEmpty) {
                  setDialogState(() => error = 'Введите телефон или @username');
                  return;
                }
                try {
                  final peer = await ref
                      .read(authRepositoryProvider)
                      .lookupUser(query: q);
                  await ref.read(contactsProvider.notifier).addContact(
                        contactUserId: peer.id,
                        nickname: nickCtrl.text.trim().isEmpty
                            ? null
                            : nickCtrl.text.trim(),
                      );
                  if (!ctx.mounted) return;
                  Navigator.of(ctx).pop();
                } catch (e) {
                  setDialogState(() => error = formatUserError(e));
                }
              },
              child: const Text('Добавить'),
            ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    // Keep real-time event listeners active across navigation in Riverpod 3.
    final twinState = ref.watch(twinAndFraudProvider);
    ref.watch(chatThreadsProvider);
    ref.watch(wsConnectionStateProvider);
    final presenceState = ref.watch(presenceAndTypingProvider);

    final chatsAsync = ref.watch(chatsProvider);
    final selectedUuids = ref.watch(chatSelectionProvider);
    final themeState = ref.watch(themeNotifierProvider);
    final authState = ref.watch(authControllerProvider);

    final chats = chatsAsync.asData?.value ?? const <rust.ChatSummary>[];
    final currentUserId = authState.profile?.id;
    if (currentUserId != _lastUserId) {
      _lastUserId = currentUserId;
      _activeChatId = null;
    }
    final uiChats = chats
        .map(
          (c) => mapChatSummary(
            c,
            isTyping: presenceState.isAnyoneTyping(
              c.id,
              excludeUserId: currentUserId,
            ),
            needsOwnerAttention:
                (c.needsOwnerReason != null &&
                        c.needsOwnerReason!.trim().isNotEmpty) ||
                    twinState.needsOwnerReasonForChat(c.id) != null,
          ),
        )
        .toList();
    final selectedStrIds = selectedUuids.map((u) => u.uuid).toSet();
    final unreadChatsCount = chats.where((c) => c.unreadCount > 0).length;

    final validActiveChatId = _activeChatId != null &&
            chats.any((c) => c.id == _activeChatId)
        ? _activeChatId
        : null;
    final activeChatId =
        validActiveChatId ?? (chats.isNotEmpty ? chats.first.id : null);

    final profile = authState.profile;
    final headerTitle = themeState.showUsernameInHeader &&
            profile?.username != null &&
            profile!.username!.isNotEmpty
        ? (profile.username!.startsWith('@')
            ? profile.username!
            : '@${profile.username!}')
        : (profile?.displayName ?? profile?.firstName ?? 'Contexta');

    final isDesktop =
        MediaQuery.sizeOf(context).width >= AppSpacing.desktopSplitBreakpoint;

    final contactsAsync = ref.watch(contactsProvider);
    final rawContacts = contactsAsync.asData?.value ?? const <rust.ContactDto>[];
    final uiContacts = rawContacts.map((c) {
      final live = presenceState.presenceForUser(c.contactUserId);
      final isOnline = live?.isOnline ?? c.profile.isOnline;
      final lastSeenAt = latestTimestamp([
        live?.lastSeenAt,
        c.profile.lastSeenAt,
      ]);
      final rawHandle = c.profile.username?.trim() ?? '';
      final formattedHandle = rawHandle.isEmpty
          ? ''
          : (rawHandle.startsWith('@') ? rawHandle : '@$rawHandle');
      final statusText = isOnline
          ? 'в сети'
          : (lastSeenAt != null
              ? 'был(а) в ${formatShortTime(lastSeenAt)}'
              : null);
      return ContactItemModel(
        id: c.contactUserId.uuid,
        displayName: ContactsNotifier.displayNameFor(c),
        username: formattedHandle,
        statusText: statusText,
        avatarUrl: c.profile.avatarUrl,
        isOnline: isOnline,
      );
    }).toList();

    final Widget tabBody = switch (_currentTab) {
      ui.MainNavTab.chats => ChatsTab(
          headerTitle: headerTitle,
          chats: uiChats,
          selectedChatIds: selectedStrIds,
          activeChatId: isDesktop ? activeChatId?.uuid : null,
          onOpenSearch: () => context.push(AppRoutes.search),
          onCreateChat: () => _showCreateChatDialog(context),
          onOpenHeaderMenu: () => ref.read(chatsProvider.notifier).refresh(),
          onExitSelection: () =>
              ref.read(chatSelectionProvider.notifier).clear(),
          onChatLongPress: (item) => ref
              .read(chatSelectionProvider.notifier)
              .toggle(UuidValue.fromString(item.id)),
          onBulkAction: (action) async {
            final ids = ref.read(chatSelectionProvider).toList();
            switch (action) {
              case ChatsBulkAction.enableTwin:
                await ref
                    .read(chatSelectionProvider.notifier)
                    .setTwinForSelected(true);
              case ChatsBulkAction.disableTwin:
                await ref
                    .read(chatSelectionProvider.notifier)
                    .setTwinForSelected(false);
              case ChatsBulkAction.delete:
                for (final id in ids) {
                  await ref.read(chatsProvider.notifier).deleteChat(id);
                }
                ref.read(chatSelectionProvider.notifier).clear();
              case ChatsBulkAction.mute:
                ref.read(chatSelectionProvider.notifier).clear();
            }
          },
          onChatTap: (item) {
            final chatUuid = UuidValue.fromString(item.id);
            if (selectedUuids.isNotEmpty) {
              ref.read(chatSelectionProvider.notifier).toggle(chatUuid);
              return;
            }
            ref.read(chatsProvider.notifier).markChatRead(chatUuid);
            setState(() => _activeChatId = chatUuid);
            if (!isDesktop) {
              context.push(AppRoutes.chatDetailPath(chatUuid.uuid));
            }
          },
        ),
      ui.MainNavTab.contacts => ContactsTab(
          contacts: uiContacts,
          onInviteContact: () => _showAddContactDialog(context),
          onContactTap: (contact) async {
            try {
              final peerUuid = UuidValue.fromString(contact.id);
              final directChat = await ref
                  .read(chatsProvider.notifier)
                  .createChat(
                    kind: rust.ChatKind.direct,
                    memberIds: [peerUuid],
                  );
              if (!mounted) return;
              setState(() {
                _activeChatId = directChat.id;
                _currentTab = ui.MainNavTab.chats;
              });
              if (!isDesktop && context.mounted) {
                context.push(AppRoutes.chatDetailPath(directChat.id.uuid));
              }
            } catch (e) {
              if (!context.mounted) return;
              ScaffoldMessenger.of(context)
                ..hideCurrentSnackBar()
                ..showSnackBar(
                  SnackBar(
                    content: Text(
                      'Не удалось открыть чат: ${formatUserError(e)}',
                    ),
                  ),
                );
            }
          },
        ),
      ui.MainNavTab.settings => SettingsTab(
          themeVariant: themeState.variant,
          onChangeThemeVariant: (v) =>
              ref.read(themeNotifierProvider.notifier).setThemeVariant(v),
          useDynamicColor: themeState.useDynamicColor,
          onToggleDynamicColor: (v) =>
              ref.read(themeNotifierProvider.notifier).setUseDynamicColor(v),
          showUsernameInHeader: themeState.showUsernameInHeader,
          onToggleHeaderDisplay: (v) => ref
              .read(themeNotifierProvider.notifier)
              .setShowUsernameInHeader(v),
          onOpenTwinSettings: () => context.push(AppRoutes.settingsTwin),
          onOpenEditProfile: () =>
              setState(() => _currentTab = ui.MainNavTab.profile),
          onLogout: () {
            ref.read(authControllerProvider.notifier).logout();
            context.go(AppRoutes.authPhone);
          },
        ),
      ui.MainNavTab.profile => EditProfileScreen(
          initialData: mapProfileToFormData(profile),
          isSaving: authState.isLoading,
          errorText:
              authState.error != null ? formatUserError(authState.error) : null,
          onBack: () => setState(() => _currentTab = ui.MainNavTab.chats),
          onSave: (form) async {
            final updated =
                await ref.read(authControllerProvider.notifier).updateProfile(
                      firstName: form.firstName,
                      lastName: form.lastName,
                      username: form.username,
                      bio: form.bio,
                      birthday: form.birthDate,
                      avatarUrl: form.avatarUrl,
                      gender: form.gender,
                    );
            if (mounted && updated != null) {
              setState(() => _currentTab = ui.MainNavTab.chats);
            }
          },
        ),
    };

    return HomeScreen(
      currentTab: _currentTab,
      unreadChatsCount: unreadChatsCount,
      onSelectTab: (tab) => setState(() => _currentTab = tab),
      tabBody: tabBody,
      detailPane: isDesktop && activeChatId != null
          ? ConnectedChatScreen(
              key: ValueKey(activeChatId.uuid),
              chatId: activeChatId,
              showBackButton: false,
            )
          : null,
    );
  }
}
