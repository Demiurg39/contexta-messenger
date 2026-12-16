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
  });

  final String id;
  final String displayName;
  final String username;
  final String? statusText;
  final String? avatarUrl;
  final bool isTwinEnabled;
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
    final filtered = q.isEmpty
        ? widget.contacts
        : widget.contacts.where((c) {
      return c.displayName.toLowerCase().contains(q) ||
          c.username.toLowerCase().contains(q);
    }).toList();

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
              child: Text(
                'Контакты не найдены',
                style: textTheme.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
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
                return ListTile(
                  onTap: () => widget.onContactTap(contact),
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: AppSpacing.md,
                    vertical: AppSpacing.xxs + 2,
                  ),
                  leading: CircleAvatar(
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
                      if (contact.isTwinEnabled) ...[
                        const SizedBox(width: 5),
                        Icon(
                          Icons.auto_awesome_rounded,
                          size: 14,
                          color: ext.twinIndicator,
                        ),
                      ],
                    ],
                  ),
                  subtitle: Text(
                    contact.statusText ?? contact.username,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: textTheme.bodySmall,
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