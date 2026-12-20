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
    final addMemberCtrl = TextEditingController();
    var isGroupMode = false;
    final contacts =
        ref.read(contactsProvider).asData?.value ?? const <rust.ContactDto>[];
    final selectedMembers = <String, rust.UserProfile>{};
    final extraMembers = <rust.UserProfile>[];
    String? error;
    var isSubmitting = false;

    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) {
          final allCandidates = <rust.UserProfile>[
            for (final c in contacts) c.profile,
            for (final extra in extraMembers)
              if (!contacts.any((c) => c.profile.id == extra.id)) extra,
          ];
          return AlertDialog(
            title: Text(isGroupMode ? 'Создать группу' : 'Новый личный чат'),
            content: SizedBox(
              width: 380,
              child: SingleChildScrollView(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    SegmentedButton<bool>(
                      key: const Key('new_chat_mode_toggle'),
                      segments: const [
                        ButtonSegment<bool>(
                          value: false,
                          label: Text('Личный чат'),
                          icon: Icon(Icons.person_outline_rounded, size: 18),
                        ),
                        ButtonSegment<bool>(
                          value: true,
                          label: Text('Группа'),
                          icon: Icon(Icons.groups_outlined, size: 18),
                        ),
                      ],
                      selected: {isGroupMode},
                      onSelectionChanged: (sel) {
                        setDialogState(() {
                          isGroupMode = sel.first;
                          error = null;
                        });
                      },
                    ),
                    const SizedBox(height: 14),
                    if (!isGroupMode) ...[
                      TextField(
                        key: const Key('direct_chat_lookup_field'),
                        controller: lookupCtrl,
                        decoration: const InputDecoration(
                          labelText: 'Телефон (+996...) или @username',
                        ),
                      ),
                    ] else ...[
                      TextField(
                        key: const Key('group_title_field'),
                        controller: titleCtrl,
                        decoration: const InputDecoration(
                          labelText: 'Название группы',
                          hintText: 'Например, Команда Contexta',
                        ),
                      ),
                      const SizedBox(height: 12),
                      Row(
                        children: [
                          Expanded(
                            child: TextField(
                              key: const Key('group_add_member_field'),
                              controller: addMemberCtrl,
                              decoration: const InputDecoration(
                                labelText: 'Добавить по @username или телефону',
                                isDense: true,
                              ),
                            ),
                          ),
                          const SizedBox(width: 8),
                          IconButton.filledTonal(
                            key: const Key('group_add_member_btn'),
                            tooltip: 'Найти и добавить',
                            onPressed: () async {
                              final q = addMemberCtrl.text.trim();
                              if (q.isEmpty) return;
                              try {
                                final found = await ref
                                    .read(authRepositoryProvider)
                                    .lookupUser(query: q);
                                setDialogState(() {
                                  if (!extraMembers.any((u) => u.id == found.id)) {
                                    extraMembers.add(found);
                                  }
                                  selectedMembers[found.id.uuid] = found;
                                  addMemberCtrl.clear();
                                  error = null;
                                });
                              } catch (e) {
                                setDialogState(() => error = formatUserError(e));
                              }
                            },
                            icon: const Icon(Icons.person_add_alt_1_rounded),
                          ),
                        ],
                      ),
                      const SizedBox(height: 10),
                      Text(
                        'Участники (выбрано: ${selectedMembers.length}, мин. 2):',
                        style: Theme.of(ctx).textTheme.labelMedium,
                      ),
                      const SizedBox(height: 4),
                      if (allCandidates.isEmpty)
                        Padding(
                          padding: const EdgeInsets.symmetric(vertical: 8),
                          child: Text(
                            'Нет сохранённых контактов — добавьте участников выше по @username или телефону.',
                            style: Theme.of(ctx).textTheme.bodySmall,
                          ),
                        )
                      else
                        ConstrainedBox(
                          constraints: const BoxConstraints(maxHeight: 200),
                          child: ListView.builder(
                            shrinkWrap: true,
                            itemCount: allCandidates.length,
                            itemBuilder: (_, idx) {
                              final u = allCandidates[idx];
                              final checked =
                                  selectedMembers.containsKey(u.id.uuid);
                              final name = u.displayName ??
                                  u.firstName ??
                                  u.username ??
                                  u.phone;
                              return CheckboxListTile(
                                dense: true,
                                contentPadding: EdgeInsets.zero,
                                value: checked,
                                title: Text(name),
                                subtitle: u.username != null &&
                                        u.username!.isNotEmpty
                                    ? Text('@${u.username}')
                                    : Text(u.phone),
                                onChanged: (val) {
                                  setDialogState(() {
                                    if (val == true) {
                                      selectedMembers[u.id.uuid] = u;
                                    } else {
                                      selectedMembers.remove(u.id.uuid);
                                    }
                                    error = null;
                                  });
                                },
                              );
                            },
                          ),
                        ),
                    ],
                    if (error != null) ...[
                      const SizedBox(height: 8),
                      Text(
                        error!,
                        style:
                            TextStyle(color: Theme.of(ctx).colorScheme.error),
                      ),
                    ],
                  ],
                ),
              ),
            ),
            actions: [
              TextButton(
                onPressed: isSubmitting ? null : () => Navigator.of(ctx).pop(),
                child: const Text('Отмена'),
              ),
              FilledButton(
                key: const Key('create_chat_submit_btn'),
                onPressed: isSubmitting
                    ? null
                    : () async {
                        setDialogState(() {
                          isSubmitting = true;
                          error = null;
                        });
                        try {
                          late final rust.ChatSummary created;
                          if (!isGroupMode) {
                            final q = lookupCtrl.text.trim();
                            if (q.isEmpty) {
                              setDialogState(() {
                                isSubmitting = false;
                                error = 'Введите телефон или @username';
                              });
                              return;
                            }
                            final peer = await ref
                                .read(authRepositoryProvider)
                                .lookupUser(query: q);
                            created = await ref
                                .read(chatsProvider.notifier)
                                .createChat(
                                  kind: rust.ChatKind.direct,
                                  memberIds: [peer.id],
                                );
                          } else {
                            final groupTitle = titleCtrl.text.trim();
                            if (groupTitle.isEmpty) {
                              setDialogState(() {
                                isSubmitting = false;
                                error = 'Введите название группы';
                              });
                              return;
                            }
                            if (selectedMembers.length < 2) {
                              setDialogState(() {
                                isSubmitting = false;
                                error = 'Выберите минимум 2 участников';
                              });
                              return;
                            }
                            created = await ref
                                .read(chatsProvider.notifier)
                                .createChat(
                                  kind: rust.ChatKind.group,
                                  memberIds: selectedMembers.values
                                      .map((u) => u.id)
                                      .toList(),
                                  title: groupTitle,
                                );
                          }
                          if (!ctx.mounted) return;
                          Navigator.of(ctx).pop();
                          setState(() => _activeChatId = created.id);
                          if (mounted) {
                            context.push(
                              AppRoutes.chatDetailPath(created.id.uuid),
                            );
                          }
                        } catch (e) {
                          setDialogState(() {
                            isSubmitting = false;
                            error = formatUserError(e);
                          });
                        }
                      },
                child: Text(isGroupMode ? 'Создать группу' : 'Создать'),
              ),
            ],
          );
        },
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
