import 'package:dynamic_color/dynamic_color.dart';
import 'package:flutter/material.dart';

import 'models/ui_models.dart';
import 'screens/auth/create_profile_screen.dart';
import 'screens/auth/otp_screen.dart';
import 'screens/auth/phone_screen.dart';
import 'screens/chat/chat_profile_screen.dart';
import 'screens/chat/chat_screen.dart';
import 'screens/home/chats_tab.dart';
import 'screens/home/contacts_tab.dart';
import 'screens/home/home_screen.dart';
import 'screens/home/settings_tab.dart';
import 'screens/profile/digital_twin_settings_screen.dart';
import 'screens/profile/edit_profile_screen.dart';
import 'screens/search/search_screen.dart';
import 'theme/app_theme.dart';
import 'theme/app_tokens.dart';

void main() {
  runApp(const ContextaPreviewApp());
}

enum _AuthStage {
  authenticated,
  phone,
  otp,
  createProfile,
}

class ContextaPreviewApp extends StatefulWidget {
  const ContextaPreviewApp({super.key});

  @override
  State<ContextaPreviewApp> createState() => _ContextaPreviewAppState();
}

class _ContextaPreviewAppState extends State<ContextaPreviewApp> {
  AppThemeVariant _themeVariant = AppThemeVariant.light;
  bool _useDynamicColor = false;
  bool _showUsernameInHeader = true;

  _AuthStage _authStage = _AuthStage.authenticated;
  String _pendingPhone = '+996555123456';

  MainNavTab _currentTab = MainNavTab.chats;
  String? _activeChatId = 'chat_design';
  final Set<String> _selectedChatIds = <String>{};

  bool _twinGlobalEnabled = true;
  TwinResponseMode _twinMode = TwinResponseMode.ghostTextOnly;
  bool _searchTooltipSeen = false;

  ProfileFormData _myProfile = const ProfileFormData(
    firstName: 'Ангелина',
    lastName: 'Клеймович',
    username: '@angelina_dev',
    bio: 'Frontend · Flutter & TypeScript',
    birthDate: '05.08.2007',
  );

  late List<ChatListItemModel> _chats;
  late Map<String, List<ChatMessageItemModel>> _messagesByChat;
  late Map<String, List<ChatThreadChip>> _threadsByChat;
  late Map<String, FraudAlertModel?> _fraudByChat;
  late Map<String, String?> _ghostByChat;
  late List<MemoryEntryModel> _memories;

  @override
  void initState() {
    super.initState();
    _seedMockData();
  }

  void _seedMockData() {
    _chats = const [
      ChatListItemModel(
        id: 'chat_design',
        title: 'Contexta · UI & Core',
        initials: 'CU',
        lastMessagePreview:
        'Ответил цифровой двойник: Скину макеты до 18:00',
        timeLabel: '20:14',
        unreadCount: 2,
        isPinned: true,
        isTwinActive: true,
        isOutgoingLast: true,
        deliveryStatus: DeliveryStatus.read,
      ),
      ChatListItemModel(
        id: 'chat_alex',
        title: 'Алексей (Rust Core)',
        initials: 'АР',
        lastMessagePreview: 'Голосовое сообщение · 0:18',
        timeLabel: '19:42',
        unreadCount: 1,
        isTwinActive: true,
      ),
      ChatListItemModel(
        id: 'chat_unknown',
        title: '+996 700 918 273',
        initials: '?',
        lastMessagePreview:
        'Срочно проверьте перевод во вложении payment_invoice.apk',
        timeLabel: '18:05',
        unreadCount: 1,
      ),
      ChatListItemModel(
        id: 'chat_study',
        title: 'Немецкий B2 · Группа',
        initials: 'B2',
        lastMessagePreview: 'Завтра разбор Leseverstehen Teil 2',
        timeLabel: 'Вчера',
        isMuted: true,
      ),
    ];

    _threadsByChat = {
      'chat_design': const [
        ChatThreadChip(
          id: 't_ui',
          title: 'Дизайн-система',
          colorIdx: 0,
          messageCount: 3,
        ),
        ChatThreadChip(
          id: 't_api',
          title: 'Контракты API',
          colorIdx: 1,
          messageCount: 2,
        ),
        ChatThreadChip(
          id: 't_rel',
          title: 'Релиз MVP',
          colorIdx: 3,
          messageCount: 1,
        ),
      ],
      'chat_alex': const [
        ChatThreadChip(
          id: 't_frb',
          title: 'flutter_rust_bridge',
          colorIdx: 4,
          messageCount: 2,
        ),
      ],
      'chat_unknown': const [],
      'chat_study': const [],
    };

    _messagesByChat = {
      'chat_design': const [
        ChatMessageItemModel(
          id: 'm5',
          isOutgoing: true,
          timeLabel: '20:14',
          text:
          'Соберу светлую, тёмную и AMOLED-темы с кэшированием вне build().',
          threadId: 't_ui',
          threadTitle: 'Дизайн-система',
          threadColorIdx: 0,
          isAutoTwinReply: true,
          deliveryStatus: DeliveryStatus.read,
        ),
        ChatMessageItemModel(
          id: 'm4',
          isOutgoing: false,
          senderName: 'Тимур',
          timeLabel: '20:11',
          text:
          'Главное — не тянуть в widgets/ и screens/ прямые вызовы Rust API.',
          threadId: 't_api',
          threadTitle: 'Контракты API',
          threadColorIdx: 1,
        ),
        ChatMessageItemModel(
          id: 'm3',
          isOutgoing: false,
          senderName: 'Тимур',
          timeLabel: '20:10',
          groupWithNext: true,
          voice: VoiceAttachmentModel(
            duration: Duration(seconds: 14),
            position: Duration.zero,
            waveform: [
              0.3,
              0.7,
              0.5,
              0.9,
              0.6,
              0.8,
              0.4,
              0.75,
              0.5,
              0.85,
              0.4,
              0.6,
            ],
            transcript:
            'Давай заложим 8 контрастных цветов для веток Auto-Threading.',
          ),
          threadId: 't_ui',
          threadTitle: 'Дизайн-система',
          threadColorIdx: 0,
        ),
        ChatMessageItemModel(
          id: 'm2',
          isOutgoing: true,
          timeLabel: '19:55',
          text: 'Палитру и токены отступов уже вынесла в app/lib/theme/.',
          threadId: 't_ui',
          threadTitle: 'Дизайн-система',
          threadColorIdx: 0,
          deliveryStatus: DeliveryStatus.read,
        ),
        ChatMessageItemModel(
          id: 'm1',
          isOutgoing: false,
          senderName: 'Мария',
          timeLabel: '19:30',
          text: 'Демо MVP показываем в пятницу вечером.',
          threadId: 't_rel',
          threadTitle: 'Релиз MVP',
          threadColorIdx: 3,
        ),
      ],
      'chat_alex': const [
        ChatMessageItemModel(
          id: 'a2',
          isOutgoing: false,
          senderName: 'Алексей',
          timeLabel: '19:42',
          voice: VoiceAttachmentModel(
            duration: Duration(seconds: 18),
            position: Duration(seconds: 6),
            isPlaying: false,
            waveform: [
              0.4,
              0.8,
              0.6,
              0.95,
              0.5,
              0.7,
              0.35,
              0.9,
              0.65,
              0.5,
              0.8,
              0.45,
            ],
            transcript:
            'События TwinDraftSuggested и FraudAlertRaised уже идут из стрима.',
          ),
          threadId: 't_frb',
          threadTitle: 'flutter_rust_bridge',
          threadColorIdx: 4,
        ),
        ChatMessageItemModel(
          id: 'a1',
          isOutgoing: true,
          timeLabel: '19:35',
          text:
          'Отлично, тогда верстаю UI поверх чистых конструкторов и коллбэков.',
          threadId: 't_frb',
          threadTitle: 'flutter_rust_bridge',
          threadColorIdx: 4,
          deliveryStatus: DeliveryStatus.delivered,
        ),
      ],
      'chat_unknown': const [
        ChatMessageItemModel(
          id: 'u1',
          isOutgoing: false,
          senderName: '+996 700 918 273',
          timeLabel: '18:05',
          attachmentName: 'payment_invoice.apk (2.4 МБ)',
          text: 'Срочно установите квитанцию для подтверждения перевода.',
        ),
      ],
      'chat_study': const [
        ChatMessageItemModel(
          id: 's1',
          isOutgoing: false,
          senderName: 'Лена',
          timeLabel: 'Вчера',
          text: 'Завтра разбор Leseverstehen Teil 2 в 19:00.',
        ),
      ],
    };

    _fraudByChat = {
      'chat_unknown': const FraudAlertModel(
        id: 'fraud_1',
        title: 'Подозрительный файл от незнакомого контакта',
        description:
        'Обнаружен установочный файл .apk и признаки социальной инженерии. Не открывайте вложение.',
        severity: FraudSeverity.danger,
      ),
    };

    _ghostByChat = {
      'chat_design':
      'Хорошо, проверю все экраны в мок-режиме сегодня вечером.',
      'chat_alex': 'Супер, спасибо! Как закончу — напишу.',
    };

    _memories = const [
      MemoryEntryModel(
        id: 'mem_1',
        kind: MemoryEntryKind.task,
        title: 'Собрать экраны на мок-данных',
        subtitle: 'Дедлайн: пятница, 18:00',
        isCompleted: false,
        sourceMessageId: 'm1',
      ),
      MemoryEntryModel(
        id: 'mem_2',
        kind: MemoryEntryKind.decision,
        title: 'Использовать 8 контрастных цветов для веток Auto-Threading',
        subtitle: 'Согласовано в чате',
        sourceMessageId: 'm3',
      ),
      MemoryEntryModel(
        id: 'mem_3',
        kind: MemoryEntryKind.fact,
        title: 'Презентационный слой не зависит от Rust API напрямую',
        sourceMessageId: 'm4',
      ),
    ];
  }

  void _sendMessage(String chatId, String text) {
    final current =
    List<ChatMessageItemModel>.from(_messagesByChat[chatId] ?? const []);
    current.insert(
      0,
      ChatMessageItemModel(
        id: 'msg_${DateTime.now().millisecondsSinceEpoch}',
        isOutgoing: true,
        timeLabel: 'Сейчас',
        text: text,
        deliveryStatus: DeliveryStatus.sent,
      ),
    );
    setState(() {
      _messagesByChat[chatId] = current;
      _ghostByChat[chatId] = null;
      _chats = _chats.map((c) {
        if (c.id != chatId) return c;
        return ChatListItemModel(
          id: c.id,
          title: c.title,
          initials: c.initials,
          avatarUrl: c.avatarUrl,
          lastMessagePreview: text,
          timeLabel: 'Сейчас',
          unreadCount: 0,
          isMuted: c.isMuted,
          isPinned: c.isPinned,
          isTwinActive: c.isTwinActive,
          isOutgoingLast: true,
          deliveryStatus: DeliveryStatus.sent,
        );
      }).toList();
    });
  }

  void _sendVoice(String chatId, Duration duration) {
    final sec = duration.inSeconds.clamp(1, 59);
    final current =
    List<ChatMessageItemModel>.from(_messagesByChat[chatId] ?? const []);
    current.insert(
      0,
      ChatMessageItemModel(
        id: 'voice_${DateTime.now().millisecondsSinceEpoch}',
        isOutgoing: true,
        timeLabel: 'Сейчас',
        deliveryStatus: DeliveryStatus.sent,
        voice: VoiceAttachmentModel(
          duration: Duration(seconds: sec),
          position: Duration.zero,
          waveform: const [
            0.35,
            0.7,
            0.55,
            0.85,
            0.45,
            0.75,
            0.6,
            0.9,
            0.4,
            0.65,
          ],
          transcript:
          'Голосовое сообщение ($sec сек) — ожидает расшифровки…',
        ),
      ),
    );
    setState(() {
      _messagesByChat[chatId] = current;
    });
  }

  void _toggleVoicePlay(String chatId, String messageId) {
    final list = _messagesByChat[chatId];
    if (list == null) return;
    setState(() {
      _messagesByChat[chatId] = list.map((m) {
        if (m.id != messageId || m.voice == null) return m;
        final v = m.voice!;
        return ChatMessageItemModel(
          id: m.id,
          isOutgoing: m.isOutgoing,
          timeLabel: m.timeLabel,
          text: m.text,
          senderName: m.senderName,
          threadId: m.threadId,
          threadTitle: m.threadTitle,
          threadColorIdx: m.threadColorIdx,
          isAutoTwinReply: m.isAutoTwinReply,
          deliveryStatus: m.deliveryStatus,
          groupWithPrevious: m.groupWithPrevious,
          groupWithNext: m.groupWithNext,
          attachmentName: m.attachmentName,
          voice: VoiceAttachmentModel(
            duration: v.duration,
            position:
            v.isPlaying ? v.position : const Duration(seconds: 4),
            waveform: v.waveform,
            isPlaying: !v.isPlaying,
            transcript: v.transcript,
          ),
        );
      }).toList();
    });
  }

  void _applyBulkAction(ChatsBulkAction action) {
    setState(() {
      if (action == ChatsBulkAction.delete) {
        _chats =
            _chats.where((c) => !_selectedChatIds.contains(c.id)).toList();
      } else {
        _chats = _chats.map((c) {
          if (!_selectedChatIds.contains(c.id)) return c;
          return ChatListItemModel(
            id: c.id,
            title: c.title,
            initials: c.initials,
            avatarUrl: c.avatarUrl,
            lastMessagePreview: c.lastMessagePreview,
            timeLabel: c.timeLabel,
            unreadCount: c.unreadCount,
            isPinned: c.isPinned,
            isMuted:
            action == ChatsBulkAction.mute ? !c.isMuted : c.isMuted,
            isTwinActive: action == ChatsBulkAction.enableTwin
                ? true
                : action == ChatsBulkAction.disableTwin
                ? false
                : c.isTwinActive,
            isOutgoingLast: c.isOutgoingLast,
            deliveryStatus: c.deliveryStatus,
          );
        }).toList();
      }
      _selectedChatIds.clear();
    });
  }

  void _openSearch(BuildContext context, {String? scopeLabel}) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (ctx) {
          var currentQuery = '';
          return StatefulBuilder(
            builder: (ctx, setModalState) {
              final q = currentQuery.trim();
              final isExact =
                  q.length >= 2 && q.startsWith('"') && q.endsWith('"');
              final cleanQ = isExact
                  ? q.substring(1, q.length - 1).toLowerCase()
                  : q.toLowerCase();

              final matches = cleanQ.isEmpty
                  ? const <SearchMatchItemModel>[]
                  : [
                const SearchMatchItemModel(
                  id: 'sr_1',
                  title: 'Мария',
                  chatTitle: 'Contexta · UI & Core',
                  snippet: 'Демо MVP показываем в пятницу вечером.',
                  timeLabel: '19:30',
                  messageId: 'm1',
                ),
                const SearchMatchItemModel(
                  id: 'sr_2',
                  title: 'Тимур',
                  chatTitle: 'Contexta · UI & Core',
                  snippet:
                  'Давай заложим 8 контрастных цветов для веток Auto-Threading.',
                  timeLabel: '20:10',
                  messageId: 'm3',
                ),
              ]
                  .where(
                    (m) =>
                m.snippet.toLowerCase().contains(cleanQ) ||
                    !isExact,
              )
                  .toList();

              return SearchScreen(
                scopeLabel: scopeLabel,
                showFirstOpenTooltip: !_searchTooltipSeen,
                onDismissTooltip: () =>
                    setState(() => _searchTooltipSeen = true),
                aiAnswerText: !isExact && cleanQ.isNotEmpty
                    ? 'По переписке демо MVP запланировано на пятницу вечером, а для веток Auto-Threading выбрана палитра из 8 цветов.'
                    : null,
                citations: !isExact && cleanQ.isNotEmpty
                    ? const [
                  SearchCitationModel(
                    messageId: 'm1',
                    label: 'Мария · 19:30',
                    snippet: 'Демо MVP показываем в пятницу вечером.',
                  ),
                  SearchCitationModel(
                    messageId: 'm3',
                    label: 'Тимур · 20:10',
                    snippet:
                    '8 контрастных цветов для веток Auto-Threading',
                  ),
                ]
                    : const [],
                matches: matches,
                onQueryChanged: (val) =>
                    setModalState(() => currentQuery = val),
                onSelectMatch: (_) => Navigator.of(ctx).pop(),
                onSelectCitation: (_) => Navigator.of(ctx).pop(),
              );
            },
          );
        },
      ),
    );
  }

  void _openChatProfile(BuildContext context, ChatListItemModel chat) {
    final isStudyChat = chat.id == 'chat_study';
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (ctx) => StatefulBuilder(
          builder: (ctx, setProfileState) => ChatProfileScreen(
            title: chat.title,
            initials: chat.initials,
            subtitle: chat.isTwinActive
                ? 'в сети · цифровой двойник активен'
                : 'был(а) недавно',
            phone: '+996 555 240 810',
            username: '@contexta_team',
            bio: 'Рабочий чат по фронтенду и клиентскому ядру Contexta.',
            birthDate: '05.08.2007',
            memories: isStudyChat ? const [] : _memories,
            media: isStudyChat
                ? const []
                : const [
              MediaEntryModel(
                id: 'md1',
                label: 'light_theme.png',
                isVideo: false,
              ),
              MediaEntryModel(
                id: 'md2',
                label: 'amoled_chat.png',
                isVideo: false,
              ),
              MediaEntryModel(
                id: 'md3',
                label: 'demo_flow.mp4',
                isVideo: true,
              ),
            ],
            files: isStudyChat
                ? const []
                : const [
              FileEntryModel(
                id: 'f1',
                fileName: 'flutter_design.md',
                sizeLabel: '14 КБ',
                dateLabel: 'Сегодня',
              ),
            ],
            links: isStudyChat
                ? const []
                : const [
              LinkEntryModel(
                id: 'l1',
                title: 'Material 3 Color System',
                url: 'https://m3.material.io/styles/color/system',
                domain: 'm3.material.io',
              ),
            ],
            groups: isStudyChat
                ? const []
                : const [
              SharedGroupEntryModel(
                id: 'g1',
                title: 'Contexta · UI & Core',
                membersCount: 5,
              ),
            ],
            onToggleMemoryDone: (memId, done) {
              setState(() {
                _memories = _memories.map((m) {
                  if (m.id != memId) return m;
                  return MemoryEntryModel(
                    id: m.id,
                    kind: m.kind,
                    title: m.title,
                    subtitle: m.subtitle,
                    isCompleted: done,
                    sourceMessageId: m.sourceMessageId,
                  );
                }).toList();
              });
              setProfileState(() {});
            },
            onJumpToMessage: (_) => Navigator.of(ctx).pop(),
          ),
        ),
      ),
    );
  }

  void _openTwinSettings(BuildContext context) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (ctx) => StatefulBuilder(
          builder: (ctx, setTwinState) => DigitalTwinSettingsScreen(
            isEnabled: _twinGlobalEnabled,
            onToggleEnabled: (v) {
              setState(() => _twinGlobalEnabled = v);
              setTwinState(() {});
            },
            mode: _twinMode,
            onChangeMode: (m) {
              setState(() => _twinMode = m);
              setTwinState(() {});
            },
            whitelistChats: _chats
                .map(
                  (c) => TwinWhitelistChatModel(
                chatId: c.id,
                title: c.title,
                subtitle: c.lastMessagePreview,
                isWhitelisted: c.isTwinActive,
              ),
            )
                .toList(),
            onToggleChatWhitelist: (chatId, whitelisted) {
              setState(() {
                _chats = _chats.map((c) {
                  if (c.id != chatId) return c;
                  return ChatListItemModel(
                    id: c.id,
                    title: c.title,
                    initials: c.initials,
                    avatarUrl: c.avatarUrl,
                    lastMessagePreview: c.lastMessagePreview,
                    timeLabel: c.timeLabel,
                    unreadCount: c.unreadCount,
                    isMuted: c.isMuted,
                    isPinned: c.isPinned,
                    isTwinActive: whitelisted,
                    isOutgoingLast: c.isOutgoingLast,
                    deliveryStatus: c.deliveryStatus,
                  );
                }).toList();
              });
              setTwinState(() {});
            },
          ),
        ),
      ),
    );
  }

  void _openEditProfile(BuildContext context) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (ctx) => EditProfileScreen(
          initialData: _myProfile,
          onSave: (updated) {
            setState(() => _myProfile = updated);
            Navigator.of(ctx).pop();
          },
        ),
      ),
    );
  }

  Widget _buildChatDetail(
      BuildContext context,
      ChatListItemModel chat, {
        required bool showBackButton,
      }) {
    final messages = _messagesByChat[chat.id] ?? const [];
    final threads = _threadsByChat[chat.id] ?? const [];
    final fraud = _fraudByChat[chat.id];
    final ghost = _twinGlobalEnabled &&
        chat.isTwinActive &&
        _twinMode == TwinResponseMode.ghostTextOnly
        ? _ghostByChat[chat.id]
        : null;

    return ChatScreen(
      chatTitle: chat.title,
      initials: chat.initials,
      chatSubtitle: chat.isTwinActive
          ? 'в сети · цифровой двойник активен'
          : 'в сети',
      messages: messages,
      threads: threads,
      isTwinActive: chat.isTwinActive,
      isMuted: chat.isMuted,
      fraudAlert: fraud,
      ghostText: ghost,
      showBackButton: showBackButton,
      onSendText: (text) => _sendMessage(chat.id, text),
      onVoiceRecorded: (dur) => _sendVoice(chat.id, dur),
      onAttachPressed: () {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Выбор вложения (фото, файл, аудио)'),
          ),
        );
      },
      onToggleVoicePlay: (msgId) => _toggleVoicePlay(chat.id, msgId),
      onBlockFraud: () {
        setState(() {
          _fraudByChat[chat.id] = null;
          _chats = _chats.where((c) => c.id != chat.id).toList();
          if (_activeChatId == chat.id) {
            _activeChatId = _chats.isNotEmpty ? _chats.first.id : null;
          }
        });
      },
      onDismissFraud: () => setState(() => _fraudByChat[chat.id] = null),
      onOpenProfile: () => _openChatProfile(context, chat),
      onMenuAction: (action) {
        switch (action) {
          case ChatHeaderMenuAction.search:
            _openSearch(context, scopeLabel: chat.title);
          case ChatHeaderMenuAction.toggleTwin:
            setState(() {
              _chats = _chats.map((c) {
                if (c.id != chat.id) return c;
                return ChatListItemModel(
                  id: c.id,
                  title: c.title,
                  initials: c.initials,
                  avatarUrl: c.avatarUrl,
                  lastMessagePreview: c.lastMessagePreview,
                  timeLabel: c.timeLabel,
                  unreadCount: c.unreadCount,
                  isMuted: c.isMuted,
                  isPinned: c.isPinned,
                  isTwinActive: !c.isTwinActive,
                  isOutgoingLast: c.isOutgoingLast,
                  deliveryStatus: c.deliveryStatus,
                );
              }).toList();
            });
          case ChatHeaderMenuAction.notifications:
            setState(() {
              _chats = _chats.map((c) {
                if (c.id != chat.id) return c;
                return ChatListItemModel(
                  id: c.id,
                  title: c.title,
                  initials: c.initials,
                  avatarUrl: c.avatarUrl,
                  lastMessagePreview: c.lastMessagePreview,
                  timeLabel: c.timeLabel,
                  unreadCount: c.unreadCount,
                  isMuted: !c.isMuted,
                  isPinned: c.isPinned,
                  isTwinActive: c.isTwinActive,
                  isOutgoingLast: c.isOutgoingLast,
                  deliveryStatus: c.deliveryStatus,
                );
              }).toList();
            });
          case ChatHeaderMenuAction.clearHistory:
            setState(() => _messagesByChat[chat.id] = const []);
          case ChatHeaderMenuAction.deleteChat:
            setState(() {
              _chats = _chats.where((c) => c.id != chat.id).toList();
              if (_activeChatId == chat.id) {
                _activeChatId = _chats.isNotEmpty ? _chats.first.id : null;
              }
            });
            if (showBackButton) Navigator.of(context).maybePop();
        }
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    return DynamicColorBuilder(
      builder: (ColorScheme? lightDynamic, ColorScheme? darkDynamic) {
        final theme = AppThemeCache.resolve(
          variant: _themeVariant,
          useDynamicColor: _useDynamicColor,
          dynamicLight: lightDynamic,
          dynamicDark: darkDynamic,
        );

        return MaterialApp(
          title: 'Contexta',
          debugShowCheckedModeBanner: false,
          theme: theme,
          home: Builder(
            builder: (context) => _buildRoot(context),
          ),
        );
      },
    );
  }

  Widget _buildRoot(BuildContext context) {
    switch (_authStage) {
      case _AuthStage.phone:
        return PhoneScreen(
          onSubmitPhone: (phone) {
            setState(() {
              _pendingPhone = phone;
              _authStage = _AuthStage.otp;
            });
          },
        );
      case _AuthStage.otp:
        return OtpScreen(
          phoneNumber: _pendingPhone,
          onChangePhone: () => setState(() => _authStage = _AuthStage.phone),
          onResendCode: () {},
          onVerifyCode: (_) {
            setState(() => _authStage = _AuthStage.createProfile);
          },
        );
      case _AuthStage.createProfile:
        return CreateProfileScreen(
          onCompleteProfile: (submission) {
            setState(() {
              _myProfile = ProfileFormData(
                firstName: submission.firstName,
                lastName: submission.lastName,
                username: submission.username.isEmpty
                    ? '@new_user'
                    : submission.username,
                bio: _myProfile.bio,
                birthDate: _myProfile.birthDate,
              );
              _authStage = _AuthStage.authenticated;
            });
          },
        );
      case _AuthStage.authenticated:
        final unreadChatsCount =
            _chats.where((c) => c.unreadCount > 0).length;
        final isDesktop = MediaQuery.sizeOf(context).width >=
            AppSpacing.desktopSplitBreakpoint;
        final activeChat = _chats.cast<ChatListItemModel?>().firstWhere(
              (c) => c?.id == _activeChatId,
          orElse: () => _chats.isNotEmpty ? _chats.first : null,
        );

        final headerTitle =
        _showUsernameInHeader && _myProfile.username.isNotEmpty
            ? _myProfile.username
            : _myProfile.firstName;

        final Widget tabBody = switch (_currentTab) {
          MainNavTab.chats => ChatsTab(
            headerTitle: headerTitle,
            chats: _chats,
            selectedChatIds: _selectedChatIds,
            activeChatId: isDesktop ? activeChat?.id : null,
            onOpenHeaderMenu: () {
              setState(() => _authStage = _AuthStage.phone);
            },
            onOpenSearch: () => _openSearch(context),
            onCreateChat: () {
              setState(() => _currentTab = MainNavTab.contacts);
            },
            onBulkAction: _applyBulkAction,
            onExitSelection: () => setState(_selectedChatIds.clear),
            onChatLongPress: (chat) {
              setState(() {
                if (_selectedChatIds.contains(chat.id)) {
                  _selectedChatIds.remove(chat.id);
                } else {
                  _selectedChatIds.add(chat.id);
                }
              });
            },
            onChatTap: (chat) {
              if (_selectedChatIds.isNotEmpty) {
                setState(() {
                  if (_selectedChatIds.contains(chat.id)) {
                    _selectedChatIds.remove(chat.id);
                  } else {
                    _selectedChatIds.add(chat.id);
                  }
                });
                return;
              }

              setState(() {
                _activeChatId = chat.id;
                _chats = _chats.map((c) {
                  if (c.id != chat.id) return c;
                  return ChatListItemModel(
                    id: c.id,
                    title: c.title,
                    initials: c.initials,
                    avatarUrl: c.avatarUrl,
                    lastMessagePreview: c.lastMessagePreview,
                    timeLabel: c.timeLabel,
                    unreadCount: 0,
                    isMuted: c.isMuted,
                    isPinned: c.isPinned,
                    isTwinActive: c.isTwinActive,
                    isOutgoingLast: c.isOutgoingLast,
                    deliveryStatus: c.deliveryStatus,
                  );
                }).toList();
              });

              if (!isDesktop) {
                Navigator.of(context).push(
                  MaterialPageRoute<void>(
                    builder: (_) => StatefulBuilder(
                      builder: (ctx, _) => _buildChatDetail(
                        ctx,
                        chat,
                        showBackButton: true,
                      ),
                    ),
                  ),
                );
              }
            },
          ),
          MainNavTab.contacts => ContactsTab(
            contacts: const [
              ContactItemModel(
                id: 'c1',
                displayName: 'Алексей (Rust Core)',
                username: '@alex_rust',
                statusText: 'в сети',
                isTwinEnabled: true,
              ),
              ContactItemModel(
                id: 'c2',
                displayName: 'Мария',
                username: '@maria_pm',
                statusText: 'была 15 мин назад',
              ),
              ContactItemModel(
                id: 'c3',
                displayName: 'Тимур',
                username: '@timur_arch',
                statusText: 'в сети',
                isTwinEnabled: true,
              ),
            ],
            onContactTap: (_) {
              setState(() => _currentTab = MainNavTab.chats);
            },
          ),
          MainNavTab.settings => SettingsTab(
            themeVariant: _themeVariant,
            onChangeThemeVariant: (v) =>
                setState(() => _themeVariant = v),
            useDynamicColor: _useDynamicColor,
            onToggleDynamicColor: (v) =>
                setState(() => _useDynamicColor = v),
            showUsernameInHeader: _showUsernameInHeader,
            onToggleHeaderDisplay: (v) =>
                setState(() => _showUsernameInHeader = v),
            onOpenTwinSettings: () => _openTwinSettings(context),
            onOpenEditProfile: () => _openEditProfile(context),
          ),
          MainNavTab.profile => EditProfileScreen(
            initialData: _myProfile,
            onBack: () => setState(() => _currentTab = MainNavTab.chats),
            onSave: (updated) {
              setState(() {
                _myProfile = updated;
                _currentTab = MainNavTab.chats;
              });
            },
          ),
        };

        return HomeScreen(
          currentTab: _currentTab,
          unreadChatsCount: unreadChatsCount,
          onSelectTab: (tab) => setState(() => _currentTab = tab),
          tabBody: tabBody,
          detailPane: isDesktop && activeChat != null
              ? _buildChatDetail(
            context,
            activeChat,
            showBackButton: false,
          )
              : null,
        );
    }
  }
}