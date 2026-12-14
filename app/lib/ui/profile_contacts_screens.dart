import 'package:flutter/widgets.dart' as fw;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' as mui;
import 'package:uuid/uuid.dart';

import '../src/rust/third_party/contexta_common/models.dart';
import '../state/app_providers.dart';
import '../state/auth_controller.dart';
import '../state/chat_controller.dart';

class ProfileScreen extends ConsumerStatefulWidget {
  const ProfileScreen({super.key});

  @override
  ConsumerState<ProfileScreen> createState() => _ProfileScreenState();
}

class _ProfileScreenState extends ConsumerState<ProfileScreen> {
  final _firstNameController = mui.TextEditingController();
  final _lastNameController = mui.TextEditingController();
  final _usernameController = mui.TextEditingController();
  final _bioController = mui.TextEditingController();

  bool _hydrated = false;

  @override
  void initState() {
    super.initState();
    fw.WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      ref.read(authControllerProvider.notifier).refreshProfile();
    });
  }

  @override
  void dispose() {
    _firstNameController.dispose();
    _lastNameController.dispose();
    _usernameController.dispose();
    _bioController.dispose();
    super.dispose();
  }

  void _hydrateOnce(UserProfile? profile) {
    if (_hydrated || profile == null) return;
    _hydrated = true;
    _firstNameController.text = profile.firstName ?? '';
    _lastNameController.text = profile.lastName ?? '';
    _usernameController.text = profile.username ?? '';
    _bioController.text = profile.bio ?? '';
  }

  Future<void> _save() async {
    final firstName = _firstNameController.text.trim();
    if (firstName.isEmpty) return;

    final updated = await ref
        .read(authControllerProvider.notifier)
        .updateProfile(
          firstName: firstName,
          lastName: _lastNameController.text.trim().isEmpty
              ? null
              : _lastNameController.text.trim(),
          username: _usernameController.text.trim().isEmpty
              ? null
              : _usernameController.text.trim(),
          bio: _bioController.text.trim().isEmpty
              ? null
              : _bioController.text.trim(),
        );
    if (!mounted || updated == null) return;
    mui.ScaffoldMessenger.of(context).showSnackBar(
      const mui.SnackBar(content: mui.Text('Профиль обновлён')),
    );
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final authState = ref.watch(authControllerProvider);
    _hydrateOnce(authState.profile);

    final fullName = [
      authState.profile?.firstName,
      authState.profile?.lastName,
    ].whereType<String>().where((e) => e.trim().isNotEmpty).join(' ');

    return mui.Scaffold(
      appBar: mui.AppBar(
        title: const mui.Text('Профиль'),
        actions: [
          mui.IconButton(
            tooltip: 'Обновить',
            icon: const mui.Icon(mui.Icons.refresh),
            onPressed: authState.isLoading
                ? null
                : () =>
                      ref.read(authControllerProvider.notifier).refreshProfile(),
          ),
        ],
      ),
      body: mui.ListView(
        padding: const mui.EdgeInsets.all(16),
        children: [
          if (authState.profile != null) ...[
            mui.Card(
              child: mui.ListTile(
                leading: const mui.CircleAvatar(
                  child: mui.Icon(mui.Icons.person),
                ),
                title: mui.Text(fullName.isEmpty ? 'Без имени' : fullName),
                subtitle: mui.Text(authState.profile!.phone),
              ),
            ),
            const mui.SizedBox(height: 16),
          ],
          mui.TextField(
            controller: _firstNameController,
            decoration: const mui.InputDecoration(
              labelText: 'Имя *',
              border: mui.OutlineInputBorder(),
            ),
          ),
          const mui.SizedBox(height: 12),
          mui.TextField(
            controller: _lastNameController,
            decoration: const mui.InputDecoration(
              labelText: 'Фамилия',
              border: mui.OutlineInputBorder(),
            ),
          ),
          const mui.SizedBox(height: 12),
          mui.TextField(
            controller: _usernameController,
            decoration: const mui.InputDecoration(
              labelText: 'Username',
              border: mui.OutlineInputBorder(),
            ),
          ),
          const mui.SizedBox(height: 12),
          mui.TextField(
            controller: _bioController,
            maxLines: 3,
            decoration: const mui.InputDecoration(
              labelText: 'О себе',
              border: mui.OutlineInputBorder(),
            ),
          ),
          if (authState.error != null) ...[
            const mui.SizedBox(height: 8),
            mui.Text(
              'Ошибка: ${authState.error}',
              style: mui.TextStyle(
                color: mui.Theme.of(context).colorScheme.error,
              ),
            ),
          ],
          const mui.SizedBox(height: 16),
          mui.FilledButton(
            onPressed: authState.isLoading ? null : _save,
            child: authState.isLoading
                ? const mui.SizedBox(
                    width: 18,
                    height: 18,
                    child: mui.CircularProgressIndicator(strokeWidth: 2),
                  )
                : const mui.Text('Сохранить профиль'),
          ),
        ],
      ),
    );
  }
}

class ContactsScreen extends ConsumerStatefulWidget {
  const ContactsScreen({super.key});

  @override
  ConsumerState<ContactsScreen> createState() => _ContactsScreenState();
}

class _ContactsScreenState extends ConsumerState<ContactsScreen> {
  final _userIdController = mui.TextEditingController();
  final _nicknameController = mui.TextEditingController();

  bool _adding = false;
  Object? _error;
  final List<(UuidValue, String?)> _addedContacts = [];

  @override
  void dispose() {
    _userIdController.dispose();
    _nicknameController.dispose();
    super.dispose();
  }

  Future<void> _addContact([UuidValue? presetId, String? presetNickname]) async {
    if (_adding) return;

    UuidValue? targetId = presetId;
    if (targetId == null) {
      final raw = _userIdController.text.trim();
      if (raw.isEmpty) {
        setState(() => _error = 'Введите UUID пользователя');
        return;
      }
      try {
        targetId = UuidValue.fromString(raw);
      } catch (_) {
        setState(() => _error = 'Некорректный формат UUID');
        return;
      }
    }

    setState(() {
      _adding = true;
      _error = null;
    });

    try {
      final nick = presetNickname ?? _nicknameController.text.trim();
      final finalNick = nick.isEmpty ? null : nick;
      await ref
          .read(chatRepositoryProvider)
          .addContact(contactUserId: targetId, nickname: finalNick);
      if (mounted) {
        setState(() {
          if (!_addedContacts.any((c) => c.$1.uuid == targetId!.uuid)) {
            _addedContacts.add((targetId!, finalNick));
          }
          if (presetId == null) {
            _userIdController.clear();
            _nicknameController.clear();
          }
        });
        mui.ScaffoldMessenger.of(context).showSnackBar(
          const mui.SnackBar(content: mui.Text('Контакт добавлен')),
        );
      }
    } catch (e) {
      if (mounted) {
        setState(() => _error = e);
      }
    } finally {
      if (mounted) {
        setState(() => _adding = false);
      }
    }
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final chatsAsync = ref.watch(chatsProvider);

    return mui.Scaffold(
      appBar: mui.AppBar(title: const mui.Text('Контакты')),
      body: mui.ListView(
        padding: const mui.EdgeInsets.all(16),
        children: [
          mui.Text(
            'Добавить контакт по ID пользователя',
            style: mui.Theme.of(context).textTheme.titleMedium,
          ),
          const mui.SizedBox(height: 8),
          mui.TextField(
            controller: _userIdController,
            decoration: const mui.InputDecoration(
              labelText: 'User ID (UUID)',
              hintText: '00000000-0000-0000-0000-000000000001',
              border: mui.OutlineInputBorder(),
            ),
          ),
          const mui.SizedBox(height: 12),
          mui.TextField(
            controller: _nicknameController,
            decoration: const mui.InputDecoration(
              labelText: 'Псевдоним (необязательно)',
              border: mui.OutlineInputBorder(),
            ),
          ),
          if (_error != null) ...[
            const mui.SizedBox(height: 8),
            mui.Text(
              'Ошибка: $_error',
              style: mui.TextStyle(
                color: mui.Theme.of(context).colorScheme.error,
              ),
            ),
          ],
          const mui.SizedBox(height: 12),
          mui.FilledButton(
            onPressed: _adding ? null : () => _addContact(),
            child: _adding
                ? const mui.SizedBox(
                    width: 18,
                    height: 18,
                    child: mui.CircularProgressIndicator(strokeWidth: 2),
                  )
                : const mui.Text('Добавить в контакты'),
          ),
          const mui.Divider(height: 28),
          mui.Text(
            'Быстрое добавление из чатов',
            style: mui.Theme.of(context).textTheme.titleMedium,
          ),
          const mui.SizedBox(height: 8),
          chatsAsync.when(
            loading: () =>
                const mui.Center(child: mui.CircularProgressIndicator()),
            error: (err, _) => mui.Text('Ошибка чатов: $err'),
            data: (chats) {
              if (chats.isEmpty) {
                return const mui.Text('Чатов пока нет');
              }
              return mui.Column(
                children: chats
                    .map(
                      (chat) => mui.Card(
                        child: mui.ListTile(
                          leading: const mui.CircleAvatar(
                            child: mui.Icon(mui.Icons.forum_outlined),
                          ),
                          title: mui.Text(chat.title),
                          subtitle: mui.Text('Chat ID: ${chat.id.uuid}'),
                          trailing: mui.IconButton(
                            tooltip: 'Добавить в контакты',
                            icon: const mui.Icon(mui.Icons.person_add_alt),
                            onPressed: _adding
                                ? null
                                : () => _addContact(chat.id, chat.title),
                          ),
                        ),
                      ),
                    )
                    .toList(),
              );
            },
          ),
          if (_addedContacts.isNotEmpty) ...[
            const mui.SizedBox(height: 24),
            mui.Text(
              'Добавленные контакты (${_addedContacts.length})',
              style: mui.Theme.of(context).textTheme.titleMedium,
            ),
            const mui.SizedBox(height: 8),
            ..._addedContacts.map(
              (c) => mui.Card(
                child: mui.ListTile(
                  leading: const mui.CircleAvatar(
                    child: mui.Icon(mui.Icons.check),
                  ),
                  title: mui.Text(c.$2 ?? c.$1.uuid),
                  subtitle: mui.Text(c.$1.uuid),
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}
