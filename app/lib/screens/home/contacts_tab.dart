import 'package:material_ui/material_ui.dart';

import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';

@immutable
class ContactItemModel {
  const ContactItemModel({
    required this.id,
    required this.displayName,
    required this.username,
    this.statusText,
    this.avatarUrl,
    this.isTwinEnabled = false,
    this.isOnline = false,
  });

  final String id;
  final String displayName;
  final String username;
  final String? statusText;
  final String? avatarUrl;
  final bool isTwinEnabled;
  final bool isOnline;
}

class ContactsTab extends StatefulWidget {
  const ContactsTab({
    super.key,
    required this.contacts,
    required this.onContactTap,
    this.onInviteContact,
    this.bottomPadding = AppSpacing.xxl + AppSpacing.xl,
  });

  final List<ContactItemModel> contacts;
  final ValueChanged<ContactItemModel> onContactTap;
  final VoidCallback? onInviteContact;
  final double bottomPadding;

  @override
  State<ContactsTab> createState() => _ContactsTabState();
}

class _ContactsTabState extends State<ContactsTab> {
  String _query = '';

  String _initials(String name) {
    final parts = name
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

    final q = _query.trim().toLowerCase();
    final filtered = (q.isEmpty
            ? List<ContactItemModel>.from(widget.contacts)
            : widget.contacts.where((c) {
                return c.displayName.toLowerCase().contains(q) ||
                    c.username.toLowerCase().contains(q);
              }).toList())
      ..sort(
        (a, b) =>
            a.displayName.toLowerCase().compareTo(b.displayName.toLowerCase()),
      );

    return Scaffold(
      appBar: AppBar(
        title: const Text('Контакты'),
        centerTitle: true,
        actions: [
          if (widget.onInviteContact != null)
            IconButton(
              onPressed: widget.onInviteContact,
              icon: const Icon(Icons.person_add_alt_1_rounded),
              tooltip: 'Добавить контакт',
            ),
        ],
      ),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(
              AppSpacing.md,
              AppSpacing.xs,
              AppSpacing.md,
              AppSpacing.sm,
            ),
            child: TextField(
              onChanged: (value) => setState(() => _query = value),
              decoration: const InputDecoration(
                hintText: 'Имя или @username',
                prefixIcon: Icon(Icons.search_rounded, size: 20),
                isDense: true,
              ),
            ),
          ),
          Expanded(
            child: filtered.isEmpty
                ? Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          q.isEmpty ? 'Контактов пока нет' : 'Контакты не найдены',
                          style: textTheme.bodyMedium?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                        if (q.isEmpty && widget.onInviteContact != null) ...[
                          const SizedBox(height: AppSpacing.md),
                          FilledButton.tonalIcon(
                            onPressed: widget.onInviteContact,
                            icon: const Icon(
                              Icons.person_add_alt_1_rounded,
                              size: 18,
                            ),
                            label: const Text('Добавить контакт'),
                          ),
                        ],
                      ],
                    ),
                  )
                : ListView.separated(
                    padding: EdgeInsets.only(bottom: widget.bottomPadding),
                    itemCount: filtered.length,
                    separatorBuilder: (_, _) => Padding(
                      padding: const EdgeInsets.only(
                        left: 76,
                        right: AppSpacing.md,
                      ),
                      child: Divider(height: 1, color: ext.hairlineBorder),
                    ),
                    itemBuilder: (context, index) {
                      final contact = filtered[index];
                      final handle = contact.username.trim();
                      final presenceLabel = contact.isOnline
                          ? 'в сети'
                          : (contact.statusText?.trim().isNotEmpty == true
                              ? contact.statusText!.trim()
                              : null);
                      return ListTile(
                        onTap: () => widget.onContactTap(contact),
                        contentPadding: const EdgeInsets.symmetric(
                          horizontal: AppSpacing.md,
                          vertical: AppSpacing.xxs + 2,
                        ),
                        leading: Stack(
                          clipBehavior: Clip.none,
                          children: [
                            CircleAvatar(
                              radius: 22,
                              backgroundColor: scheme.secondaryContainer,
                              foregroundColor: scheme.onSecondaryContainer,
                              backgroundImage: contact.avatarUrl != null &&
                                      contact.avatarUrl!.isNotEmpty
                                  ? NetworkImage(contact.avatarUrl!)
                                  : null,
                              child: contact.avatarUrl == null ||
                                      contact.avatarUrl!.isEmpty
                                  ? Text(
                                      _initials(contact.displayName),
                                      style: textTheme.titleSmall,
                                    )
                                  : null,
                            ),
                            if (contact.isOnline)
                              Positioned(
                                right: -1,
                                bottom: -1,
                                child: Container(
                                  width: 12,
                                  height: 12,
                                  decoration: BoxDecoration(
                                    color: const Color(0xFF22C55E),
                                    shape: BoxShape.circle,
                                    border: Border.all(
                                      color: scheme.surface,
                                      width: 2,
                                    ),
                                  ),
                                ),
                              ),
                          ],
                        ),
                        title: Row(
                          children: [
                            Flexible(
                              child: Text(
                                contact.displayName,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: textTheme.titleSmall,
                              ),
                            ),
                            if (handle.isNotEmpty) ...[
                              const SizedBox(width: 6),
                              Flexible(
                                child: Text(
                                  handle,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: textTheme.bodySmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                  ),
                                ),
                              ),
                            ],
                          ],
                        ),
                        subtitle: presenceLabel == null
                            ? null
                            : Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  if (contact.isOnline) ...[
                                    Container(
                                      width: 7,
                                      height: 7,
                                      decoration: const BoxDecoration(
                                        color: Color(0xFF22C55E),
                                        shape: BoxShape.circle,
                                      ),
                                    ),
                                    const SizedBox(width: 5),
                                  ],
                                  Flexible(
                                    child: Text(
                                      presenceLabel,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: textTheme.bodySmall?.copyWith(
                                        color: contact.isOnline
                                            ? const Color(0xFF16A34A)
                                            : scheme.onSurfaceVariant,
                                        fontWeight: contact.isOnline
                                            ? FontWeight.w500
                                            : FontWeight.w400,
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }
}