import 'package:material_ui/material_ui.dart';

import '../../models/ui_models.dart';
import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';
import '../../widgets/voice_message_player.dart';

enum MemoryEntryKind {
  task,
  decision,
  fact,
}

enum MemoryEntryVisibility {
  shareable,
  chatOnly,
  secret,
}

@immutable
class MemoryEntryModel {
  const MemoryEntryModel({
    required this.id,
    required this.kind,
    required this.title,
    this.subtitle,
    this.visibility = MemoryEntryVisibility.chatOnly,
    this.isCompleted = false,
    this.sourceMessageId,
  });

  final String id;
  final MemoryEntryKind kind;
  final String title;
  final String? subtitle;
  final MemoryEntryVisibility visibility;
  final bool isCompleted;
  final String? sourceMessageId;
}

@immutable
class MediaEntryModel {
  const MediaEntryModel({
    required this.id,
    required this.label,
    required this.isVideo,
    this.previewUrl,
  });

  final String id;
  final String label;
  final bool isVideo;
  final String? previewUrl;
}

@immutable
class VoiceEntryModel {
  const VoiceEntryModel({
    required this.messageId,
    required this.senderName,
    required this.dateLabel,
    required this.url,
    required this.mimeType,
    required this.voice,
  });

  final String messageId;
  final String senderName;
  final String dateLabel;
  final String url;
  final String mimeType;
  final VoiceAttachmentModel voice;
}

@immutable
class FileEntryModel {
  const FileEntryModel({
    required this.id,
    required this.fileName,
    required this.sizeLabel,
    this.dateLabel,
  });

  final String id;
  final String fileName;
  final String sizeLabel;
  final String? dateLabel;
}

@immutable
class LinkEntryModel {
  const LinkEntryModel({
    required this.id,
    required this.url,
    required this.title,
    this.domain,
  });

  final String id;
  final String url;
  final String title;
  final String? domain;
}

@immutable
class SharedGroupEntryModel {
  const SharedGroupEntryModel({
    required this.id,
    required this.title,
    required this.membersCount,
  });

  final String id;
  final String title;
  final int membersCount;
}

@immutable
class GroupMemberEntryModel {
  const GroupMemberEntryModel({
    required this.userId,
    required this.displayName,
    this.username,
    this.avatarUrl,
    this.role = 'member',
    this.isOnline = false,
    this.statusLabel,
  });

  final String userId;
  final String displayName;
  final String? username;
  final String? avatarUrl;
  final String role;
  final bool isOnline;
  final String? statusLabel;
}

enum _ProfileSectionTab {
  members('Участники'),
  memory('Память'),
  media('Медиа'),
  voices('Голосовые'),
  files('Файлы'),
  links('Ссылки'),
  groups('Группы');

  const _ProfileSectionTab(this.label);
  final String label;
}

class ChatProfileScreen extends StatefulWidget {
  const ChatProfileScreen({
    super.key,
    required this.title,
    this.subtitle,
    this.avatarUrl,
    this.initials = '',
    this.phone,
    this.username,
    this.bio,
    this.birthDate,
    this.members = const [],
    this.memories = const [],
    this.media = const [],
    this.voices = const [],
    this.files = const [],
    this.links = const [],
    this.groups = const [],
    this.onTapMember,
    this.onToggleMemoryDone,
    this.onDeleteMemory,
    this.onJumpToMessage,
    this.onOpenMedia,
    this.onTogglePlayVoice,
    this.onOpenFile,
    this.onOpenLink,
    this.onOpenGroup,
    this.onBack,
  });

  final String title;
  final String? subtitle;
  final String? avatarUrl;
  final String initials;
  final String? phone;
  final String? username;
  final String? bio;
  final String? birthDate;

  final List<GroupMemberEntryModel> members;
  final List<MemoryEntryModel> memories;
  final List<MediaEntryModel> media;
  final List<VoiceEntryModel> voices;
  final List<FileEntryModel> files;
  final List<LinkEntryModel> links;
  final List<SharedGroupEntryModel> groups;

  final ValueChanged<GroupMemberEntryModel>? onTapMember;
  final void Function(String memoryId, bool done)? onToggleMemoryDone;
  final ValueChanged<String>? onDeleteMemory;
  final ValueChanged<String>? onJumpToMessage;
  final ValueChanged<MediaEntryModel>? onOpenMedia;
  final ValueChanged<VoiceEntryModel>? onTogglePlayVoice;
  final ValueChanged<FileEntryModel>? onOpenFile;
  final ValueChanged<LinkEntryModel>? onOpenLink;
  final ValueChanged<SharedGroupEntryModel>? onOpenGroup;
  final VoidCallback? onBack;

  @override
  State<ChatProfileScreen> createState() => _ChatProfileScreenState();
}

class _ChatProfileScreenState extends State<ChatProfileScreen> {
  int _selectedIndex = 0;

  List<_ProfileSectionTab> get _availableTabs {
    final tabs = <_ProfileSectionTab>[];
    if (widget.members.isNotEmpty) tabs.add(_ProfileSectionTab.members);
    if (widget.memories.isNotEmpty) tabs.add(_ProfileSectionTab.memory);
    if (widget.media.isNotEmpty) tabs.add(_ProfileSectionTab.media);
    if (widget.voices.isNotEmpty) tabs.add(_ProfileSectionTab.voices);
    if (widget.files.isNotEmpty) tabs.add(_ProfileSectionTab.files);
    if (widget.links.isNotEmpty) tabs.add(_ProfileSectionTab.links);
    if (widget.groups.isNotEmpty) tabs.add(_ProfileSectionTab.groups);
    return tabs;
  }

  String _computedInitials() {
    if (widget.initials.trim().isNotEmpty) return widget.initials.trim();
    final parts = widget.title
        .trim()
        .split(RegExp(r'\s+'))
        .where((p) => p.isNotEmpty)
        .toList();
    if (parts.isEmpty) return '?';
    if (parts.length == 1) return parts.first.characters.take(2).toString();
    return '${parts.first.characters.first}${parts.last.characters.first}'
        .toUpperCase();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    final tabs = _availableTabs;
    final safeIndex = tabs.isEmpty ? 0 : _selectedIndex.clamp(0, tabs.length - 1);
    final activeTab = tabs.isEmpty ? null : tabs[safeIndex];

    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          onPressed: widget.onBack ?? () => Navigator.of(context).maybePop(),
          icon: const Icon(Icons.arrow_back_rounded),
          tooltip: 'Назад',
        ),
        title: const Text('Информация'),
        centerTitle: true,
      ),
      body: ListView(
        padding: const EdgeInsets.only(bottom: AppSpacing.xxl),
        children: [
          const SizedBox(height: AppSpacing.md),
          Center(
            child: Column(
              children: [
                CircleAvatar(
                  radius: 40,
                  backgroundColor: scheme.secondaryContainer,
                  foregroundColor: scheme.onSecondaryContainer,
                  backgroundImage:
                  widget.avatarUrl != null && widget.avatarUrl!.isNotEmpty
                      ? NetworkImage(widget.avatarUrl!)
                      : null,
                  child: widget.avatarUrl == null || widget.avatarUrl!.isEmpty
                      ? Text(
                    _computedInitials(),
                    style: textTheme.headlineSmall,
                  )
                      : null,
                ),
                const SizedBox(height: AppSpacing.sm),
                Text(
                  widget.title,
                  style: textTheme.headlineSmall,
                  textAlign: TextAlign.center,
                ),
                if (widget.subtitle != null && widget.subtitle!.isNotEmpty) ...[
                  const SizedBox(height: 2),
                  Text(
                    widget.subtitle!,
                    style: textTheme.bodySmall,
                    textAlign: TextAlign.center,
                  ),
                ],
              ],
            ),
          ),
          const SizedBox(height: AppSpacing.lg),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: AppSpacing.md),
            child: Card(
              child: Column(
                children: [
                  if (widget.phone != null && widget.phone!.isNotEmpty)
                    ListTile(
                      leading: const Icon(Icons.phone_outlined),
                      title: Text(widget.phone!, style: textTheme.bodyMedium),
                      subtitle: const Text('Телефон'),
                    ),
                  if (widget.username != null && widget.username!.isNotEmpty)
                    ListTile(
                      leading: const Icon(Icons.alternate_email_rounded),
                      title: Text(widget.username!, style: textTheme.bodyMedium),
                      subtitle: const Text('Имя пользователя'),
                    ),
                  if (widget.bio != null && widget.bio!.isNotEmpty)
                    ListTile(
                      leading: const Icon(Icons.info_outline_rounded),
                      title: Text(widget.bio!, style: textTheme.bodyMedium),
                      subtitle: const Text('О себе'),
                    ),
                  if (widget.birthDate != null && widget.birthDate!.isNotEmpty)
                    ListTile(
                      leading: const Icon(Icons.cake_outlined),
                      title: Text(widget.birthDate!, style: textTheme.bodyMedium),
                      subtitle: const Text('Дата рождения'),
                    ),
                ],
              ),
            ),
          ),
          if (tabs.isNotEmpty) ...[
            const SizedBox(height: AppSpacing.lg),
            SizedBox(
              height: 40,
              child: ListView.separated(
                scrollDirection: Axis.horizontal,
                padding: const EdgeInsets.symmetric(horizontal: AppSpacing.md),
                itemCount: tabs.length,
                separatorBuilder: (_, _) => const SizedBox(width: AppSpacing.xs),
                itemBuilder: (context, index) {
                  final tab = tabs[index];
                  final selected = index == safeIndex;
                  final chipLabel = tab == _ProfileSectionTab.members
                      ? 'Участники (${widget.members.length})'
                      : tab.label;
                  return ChoiceChip(
                    label: Text(chipLabel),
                    selected: selected,
                    onSelected: (_) => setState(() => _selectedIndex = index),
                  );
                },
              ),
            ),
            const SizedBox(height: AppSpacing.sm),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: AppSpacing.md),
              child: _buildTabContent(context, activeTab!, ext),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildTabContent(
      BuildContext context,
      _ProfileSectionTab tab,
      MessengerThemeExtension ext,
      ) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;

    switch (tab) {
      case _ProfileSectionTab.members:
        return Card(
          child: Column(
            children: [
              for (var i = 0; i < widget.members.length; i++) ...[
                if (i > 0)
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                _MemberRow(
                  member: widget.members[i],
                  onTap: widget.onTapMember == null
                      ? null
                      : () => widget.onTapMember!(widget.members[i]),
                ),
              ],
            ],
          ),
        );

      case _ProfileSectionTab.memory:
        return Card(
          child: Column(
            children: [
              for (var i = 0; i < widget.memories.length; i++) ...[
                if (i > 0)
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                _MemoryRow(
                  entry: widget.memories[i],
                  onToggleDone: widget.onToggleMemoryDone == null
                      ? null
                      : (val) =>
                          widget.onToggleMemoryDone!(widget.memories[i].id, val),
                  onDelete: widget.onDeleteMemory == null
                      ? null
                      : () => widget.onDeleteMemory!(widget.memories[i].id),
                  onJump: widget.onJumpToMessage == null ||
                      widget.memories[i].sourceMessageId == null
                      ? null
                      : () => widget
                          .onJumpToMessage!(widget.memories[i].sourceMessageId!),
                ),
              ],
            ],
          ),
        );

      case _ProfileSectionTab.media:
        return GridView.builder(
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          gridDelegate: const SliverGridDelegateWithFixedCrossAxisCount(
            crossAxisCount: 3,
            mainAxisSpacing: AppSpacing.xs,
            crossAxisSpacing: AppSpacing.xs,
          ),
          itemCount: widget.media.length,
          itemBuilder: (context, index) {
            final item = widget.media[index];
            return InkWell(
              onTap: widget.onOpenMedia == null
                  ? null
                  : () => widget.onOpenMedia!(item),
              borderRadius: BorderRadius.circular(AppRadii.chip),
              child: Container(
                decoration: BoxDecoration(
                  color: scheme.surfaceContainerHigh,
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                  border: Border.all(color: ext.hairlineBorder),
                ),
                padding: const EdgeInsets.all(AppSpacing.xs),
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    Icon(
                      item.isVideo
                          ? Icons.videocam_outlined
                          : Icons.image_outlined,
                      color: scheme.primary,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      item.label,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      textAlign: TextAlign.center,
                      style: textTheme.labelSmall,
                    ),
                  ],
                ),
              ),
            );
          },
        );

      case _ProfileSectionTab.voices:
        return Card(
          child: Column(
            children: [
              for (var i = 0; i < widget.voices.length; i++) ...[
                if (i > 0)
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: AppSpacing.md,
                    vertical: AppSpacing.sm,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          Icon(
                            Icons.mic_none_rounded,
                            size: 16,
                            color: scheme.primary,
                          ),
                          const SizedBox(width: 6),
                          Expanded(
                            child: Text(
                              '${widget.voices[i].senderName} · ${widget.voices[i].dateLabel}',
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.labelMedium?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                            ),
                          ),
                          if (widget.onJumpToMessage != null)
                            IconButton(
                              onPressed: () => widget.onJumpToMessage!(
                                widget.voices[i].messageId,
                              ),
                              icon: const Icon(
                                Icons.north_east_rounded,
                                size: 18,
                              ),
                              tooltip: 'Перейти к сообщению',
                              visualDensity: VisualDensity.compact,
                            ),
                        ],
                      ),
                      const SizedBox(height: AppSpacing.xs),
                      ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 340),
                        child: VoiceMessagePlayer(
                          voice: widget.voices[i].voice,
                          accentColor: scheme.primary,
                          onAccentColor: scheme.onPrimary,
                          secondaryColor: scheme.onSurface,
                          onTogglePlay: () =>
                              widget.onTogglePlayVoice?.call(widget.voices[i]),
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ],
          ),
        );

      case _ProfileSectionTab.files:
        return Card(
          child: Column(
            children: [
              for (var i = 0; i < widget.files.length; i++) ...[
                if (i > 0)
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                ListTile(
                  leading: const Icon(Icons.description_outlined),
                  title: Text(
                    widget.files[i].fileName,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: textTheme.titleSmall,
                  ),
                  subtitle: Text(
                    widget.files[i].dateLabel != null
                        ? '${widget.files[i].sizeLabel} · ${widget.files[i].dateLabel}'
                        : widget.files[i].sizeLabel,
                    style: textTheme.bodySmall,
                  ),
                  onTap: widget.onOpenFile == null
                      ? null
                      : () => widget.onOpenFile!(widget.files[i]),
                ),
              ],
            ],
          ),
        );

      case _ProfileSectionTab.links:
        return Card(
          child: Column(
            children: [
              for (var i = 0; i < widget.links.length; i++) ...[
                if (i > 0)
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                ListTile(
                  leading: const Icon(Icons.link_rounded),
                  title: Text(
                    widget.links[i].title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: textTheme.titleSmall,
                  ),
                  subtitle: Text(
                    widget.links[i].domain ?? widget.links[i].url,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: textTheme.bodySmall,
                  ),
                  onTap: widget.onOpenLink == null
                      ? null
                      : () => widget.onOpenLink!(widget.links[i]),
                ),
              ],
            ],
          ),
        );

      case _ProfileSectionTab.groups:
        return Card(
          child: Column(
            children: [
              for (var i = 0; i < widget.groups.length; i++) ...[
                if (i > 0)
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                ListTile(
                  leading: const Icon(Icons.groups_outlined),
                  title: Text(
                    widget.groups[i].title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: textTheme.titleSmall,
                  ),
                  subtitle: Text(
                    'Участников: ${widget.groups[i].membersCount}',
                    style: textTheme.bodySmall,
                  ),
                  onTap: widget.onOpenGroup == null
                      ? null
                      : () => widget.onOpenGroup!(widget.groups[i]),
                ),
              ],
            ],
          ),
        );
    }
  }
}

class _MemoryRow extends StatelessWidget {
  const _MemoryRow({
    required this.entry,
    this.onToggleDone,
    this.onDelete,
    this.onJump,
  });

  final MemoryEntryModel entry;
  final ValueChanged<bool>? onToggleDone;
  final VoidCallback? onDelete;
  final VoidCallback? onJump;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;

    final kindLabel = switch (entry.kind) {
      MemoryEntryKind.task => 'Задача / дедлайн',
      MemoryEntryKind.decision => 'Решение',
      MemoryEntryKind.fact => 'Факт',
    };

    final (badgeText, badgeBg, badgeFg) = switch (entry.visibility) {
      MemoryEntryVisibility.secret => (
          '🔒 Secret',
          scheme.errorContainer.withValues(alpha: 0.75),
          scheme.onErrorContainer,
        ),
      MemoryEntryVisibility.shareable => (
          '🌐 Shareable',
          scheme.primaryContainer.withValues(alpha: 0.75),
          scheme.onPrimaryContainer,
        ),
      MemoryEntryVisibility.chatOnly => (
          '💬 Chat only',
          scheme.surfaceContainerHighest,
          scheme.onSurfaceVariant,
        ),
    };

    return ListTile(
      leading: entry.kind == MemoryEntryKind.task
          ? Checkbox(
              value: entry.isCompleted,
              onChanged: onToggleDone == null
                  ? null
                  : (v) => onToggleDone!(v ?? false),
            )
          : Icon(
              entry.kind == MemoryEntryKind.decision
                  ? Icons.verified_outlined
                  : Icons.bookmark_border_rounded,
              color: scheme.primary,
            ),
      title: Text(
        entry.title,
        style: textTheme.titleSmall?.copyWith(
          decoration: entry.kind == MemoryEntryKind.task && entry.isCompleted
              ? TextDecoration.lineThrough
              : null,
        ),
      ),
      subtitle: Padding(
        padding: const EdgeInsets.only(top: 4),
        child: Wrap(
          spacing: 6,
          runSpacing: 4,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            Container(
              key: Key('memory_visibility_badge_${entry.id}'),
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              decoration: BoxDecoration(
                color: badgeBg,
                borderRadius: BorderRadius.circular(6),
              ),
              child: Text(
                badgeText,
                style: textTheme.labelSmall?.copyWith(
                  color: badgeFg,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            Text(
              entry.subtitle != null && entry.subtitle!.isNotEmpty
                  ? '$kindLabel · ${entry.subtitle}'
                  : kindLabel,
              style: textTheme.bodySmall,
            ),
          ],
        ),
      ),
      trailing: (onJump != null || onDelete != null)
          ? Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (onJump != null)
                  IconButton(
                    onPressed: onJump,
                    icon: const Icon(Icons.north_east_rounded, size: 18),
                    tooltip: 'К сообщению',
                  ),
                if (onDelete != null)
                  IconButton(
                    key: Key('delete_memory_${entry.id}'),
                    onPressed: onDelete,
                    icon: Icon(
                      Icons.delete_outline_rounded,
                      size: 18,
                      color: scheme.error,
                    ),
                    tooltip: 'Удалить из памяти',
                  ),
              ],
            )
          : null,
    );
  }
}

class _MemberRow extends StatelessWidget {
  const _MemberRow({
    required this.member,
    this.onTap,
  });

  final GroupMemberEntryModel member;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final initials = member.displayName.trim().isEmpty
        ? '?'
        : member.displayName.trim().characters.take(2).toString().toUpperCase();
    final handle = member.username != null && member.username!.isNotEmpty
        ? (member.username!.startsWith('@')
            ? member.username!
            : '@${member.username!}')
        : null;
    final status = member.isOnline
        ? 'в сети'
        : (member.statusLabel ?? 'не в сети');
    final subtitleParts = <String>[
      ?handle,
      status,
    ];

    return ListTile(
      key: Key('group_member_${member.userId}'),
      onTap: onTap,
      leading: Stack(
        clipBehavior: Clip.none,
        children: [
          CircleAvatar(
            radius: 20,
            backgroundColor: scheme.secondaryContainer,
            foregroundColor: scheme.onSecondaryContainer,
            backgroundImage: member.avatarUrl != null &&
                    member.avatarUrl!.isNotEmpty
                ? NetworkImage(member.avatarUrl!)
                : null,
            child: member.avatarUrl == null || member.avatarUrl!.isEmpty
                ? Text(
                    initials,
                    style: textTheme.labelMedium?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
                  )
                : null,
          ),
          if (member.isOnline)
            Positioned(
              right: -1,
              bottom: -1,
              child: Container(
                width: 11,
                height: 11,
                decoration: BoxDecoration(
                  color: const Color(0xFF22C55E),
                  shape: BoxShape.circle,
                  border: Border.all(color: scheme.surface, width: 2),
                ),
              ),
            ),
        ],
      ),
      title: Row(
        children: [
          Expanded(
            child: Text(
              member.displayName,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: textTheme.titleSmall,
            ),
          ),
          if (member.role == 'owner' || member.role == 'admin')
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              decoration: BoxDecoration(
                color: scheme.secondaryContainer,
                borderRadius: BorderRadius.circular(6),
              ),
              child: Text(
                member.role == 'owner' ? 'создатель' : 'админ',
                style: textTheme.labelSmall?.copyWith(
                  color: scheme.onSecondaryContainer,
                ),
              ),
            ),
        ],
      ),
      subtitle: Text(
        subtitleParts.join(' · '),
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: textTheme.bodySmall?.copyWith(
          color: member.isOnline ? const Color(0xFF16A34A) : null,
        ),
      ),
    );
  }
}