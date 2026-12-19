import 'package:material_ui/material_ui.dart';

import '../../src/rust/third_party/contexta_common/models.dart';
import '../../theme/app_tokens.dart';
import '../../utils/formatters.dart';

@immutable
class ProfileFormData {
  const ProfileFormData({
    required this.firstName,
    this.lastName = '',
    this.username = '',
    this.bio = '',
    this.birthDate = '',
    this.avatarUrl,
    this.gender = UserGender.unspecified,
  });

  final String firstName;
  final String lastName;
  final String username;
  final String bio;
  final String birthDate;
  final String? avatarUrl;
  final UserGender gender;
}

class EditProfileScreen extends StatefulWidget {
  const EditProfileScreen({
    super.key,
    required this.initialData,
    required this.onSave,
    this.onPickAvatar,
    this.onBack,
    this.isSaving = false,
    this.errorText,
  });

  final ProfileFormData initialData;
  final ValueChanged<ProfileFormData> onSave;
  final VoidCallback? onPickAvatar;
  final VoidCallback? onBack;
  final bool isSaving;
  final String? errorText;

  @override
  State<EditProfileScreen> createState() => _EditProfileScreenState();
}

class _EditProfileScreenState extends State<EditProfileScreen> {
  final GlobalKey<FormState> _formKey = GlobalKey<FormState>();
  late final TextEditingController _firstNameCtrl;
  late final TextEditingController _lastNameCtrl;
  late final TextEditingController _usernameCtrl;
  late final TextEditingController _bioCtrl;
  late final TextEditingController _birthDateCtrl;
  late UserGender _selectedGender;

  @override
  void initState() {
    super.initState();
    _firstNameCtrl = TextEditingController(text: widget.initialData.firstName);
    _lastNameCtrl = TextEditingController(text: widget.initialData.lastName);
    _usernameCtrl = TextEditingController(text: widget.initialData.username);
    _bioCtrl = TextEditingController(text: widget.initialData.bio);
    _birthDateCtrl = TextEditingController(
      text: formatBirthdayForDisplay(widget.initialData.birthDate),
    );
    _selectedGender = widget.initialData.gender;
  }

  Future<void> _pickBirthday() async {
    final now = DateTime.now();
    final existingIso = normalizeBirthdayToIso(_birthDateCtrl.text);
    final initial = (existingIso != null && existingIso.isNotEmpty)
        ? (DateTime.tryParse(existingIso) ?? DateTime(2000, 1, 1))
        : DateTime(2000, 1, 1);
    final picked = await showDatePicker(
      context: context,
      initialDate: initial.isAfter(now) ? now : initial,
      firstDate: DateTime(1900),
      lastDate: now,
    );
    if (picked != null && mounted) {
      setState(() {
        _birthDateCtrl.text = formatDateTimeDdMmYyyy(picked);
      });
    }
  }

  @override
  void dispose() {
    _firstNameCtrl.dispose();
    _lastNameCtrl.dispose();
    _usernameCtrl.dispose();
    _bioCtrl.dispose();
    _birthDateCtrl.dispose();
    super.dispose();
  }

  String _normalizeUsername(String raw) {
    final clean = raw.trim().replaceFirst(RegExp(r'^@+'), '');
    if (clean.isEmpty) return '';
    return '@$clean';
  }

  void _submit() {
    if (widget.isSaving) return;
    if (!(_formKey.currentState?.validate() ?? false)) return;
    final normalizedBirthday = normalizeBirthdayToIso(_birthDateCtrl.text) ?? '';
    widget.onSave(
      ProfileFormData(
        firstName: _firstNameCtrl.text.trim(),
        lastName: _lastNameCtrl.text.trim(),
        username: _normalizeUsername(_usernameCtrl.text),
        bio: _bioCtrl.text.trim(),
        birthDate: normalizedBirthday,
        avatarUrl: widget.initialData.avatarUrl,
        gender: _selectedGender,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;

    final previewLabel = _firstNameCtrl.text.trim().isNotEmpty
        ? _firstNameCtrl.text.trim().characters.take(2).toString().toUpperCase()
        : 'ME';

    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          onPressed: widget.onBack ?? () => Navigator.of(context).maybePop(),
          icon: const Icon(Icons.arrow_back_rounded),
          tooltip: 'Назад',
        ),
        title: const Text('Редактировать профиль'),
        centerTitle: true,
        actions: [
          TextButton(
            onPressed: widget.isSaving ? null : _submit,
            child: widget.isSaving
                ? const SizedBox(
              width: 18,
              height: 18,
              child: CircularProgressIndicator(strokeWidth: 2),
            )
                : const Text('Сохранить'),
          ),
        ],
      ),
      body: Form(
        key: _formKey,
        child: ListView(
          padding: const EdgeInsets.fromLTRB(
            AppSpacing.md,
            AppSpacing.md,
            AppSpacing.md,
            AppSpacing.xxl,
          ),
          children: [
            Center(
              child: Column(
                children: [
                  Stack(
                    clipBehavior: Clip.none,
                    children: [
                      CircleAvatar(
                        radius: 42,
                        backgroundColor: scheme.secondaryContainer,
                        foregroundColor: scheme.onSecondaryContainer,
                        backgroundImage: widget.initialData.avatarUrl != null &&
                            widget.initialData.avatarUrl!.isNotEmpty
                            ? NetworkImage(widget.initialData.avatarUrl!)
                            : null,
                        child: widget.initialData.avatarUrl == null ||
                            widget.initialData.avatarUrl!.isEmpty
                            ? Text(previewLabel, style: textTheme.headlineSmall)
                            : null,
                      ),
                      if (widget.onPickAvatar != null)
                        Positioned(
                          right: -2,
                          bottom: -2,
                          child: SizedBox(
                            width: 32,
                            height: 32,
                            child: FilledButton(
                              onPressed: widget.isSaving
                                  ? null
                                  : widget.onPickAvatar,
                              style: FilledButton.styleFrom(
                                padding: EdgeInsets.zero,
                                shape: const CircleBorder(),
                              ),
                              child: const Icon(
                                Icons.photo_camera_outlined,
                                size: 16,
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
                ],
              ),
            ),
            if (widget.errorText != null && widget.errorText!.isNotEmpty) ...[
              const SizedBox(height: AppSpacing.md),
              Container(
                padding: const EdgeInsets.all(AppSpacing.sm),
                decoration: BoxDecoration(
                  color: scheme.errorContainer,
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                ),
                child: Text(
                  widget.errorText!,
                  style: textTheme.bodySmall?.copyWith(
                    color: scheme.onErrorContainer,
                  ),
                ),
              ),
            ],
            const SizedBox(height: AppSpacing.lg),
            TextFormField(
              controller: _firstNameCtrl,
              textInputAction: TextInputAction.next,
              onChanged: (_) => setState(() {}),
              decoration: const InputDecoration(
                labelText: 'Имя *',
                hintText: 'Введите имя',
              ),
              validator: (v) {
                if (v == null || v.trim().isEmpty) {
                  return 'Укажите имя';
                }
                return null;
              },
            ),
            const SizedBox(height: AppSpacing.sm),
            TextFormField(
              controller: _lastNameCtrl,
              textInputAction: TextInputAction.next,
              decoration: const InputDecoration(
                labelText: 'Фамилия',
                hintText: 'Необязательно',
              ),
            ),
            const SizedBox(height: AppSpacing.sm),
            TextFormField(
              controller: _usernameCtrl,
              textInputAction: TextInputAction.next,
              decoration: const InputDecoration(
                labelText: '@username',
                hintText: '@nickname',
              ),
              validator: (v) {
                final raw = (v ?? '').trim();
                if (raw.isEmpty) return null;
                final clean = raw.startsWith('@') ? raw.substring(1) : raw;
                if (!RegExp(r'^[a-zA-Z0-9_]{3,32}$').hasMatch(clean)) {
                  return 'Латиница, цифры и _ (3–32 символа)';
                }
                return null;
              },
            ),
            const SizedBox(height: AppSpacing.sm),
            TextFormField(
              controller: _bioCtrl,
              maxLines: 3,
              textInputAction: TextInputAction.next,
              decoration: const InputDecoration(
                labelText: 'О себе (био)',
                hintText: 'Коротко о вас',
              ),
            ),
            const SizedBox(height: AppSpacing.sm),
            TextFormField(
              controller: _birthDateCtrl,
              textInputAction: TextInputAction.done,
              onFieldSubmitted: (_) => _submit(),
              decoration: InputDecoration(
                labelText: 'Дата рождения',
                hintText: 'ДД.ММ.ГГГГ (например, 05.08.2007)',
                suffixIcon: IconButton(
                  key: const Key('birthday_picker_button'),
                  onPressed: widget.isSaving ? null : _pickBirthday,
                  icon: const Icon(Icons.calendar_today_outlined, size: 18),
                  tooltip: 'Выбрать дату',
                ),
              ),
              validator: (v) {
                final raw = (v ?? '').trim();
                if (raw.isEmpty) return null;
                if (normalizeBirthdayToIso(raw) == null) {
                  return 'Формат ДД.ММ.ГГГГ (например, 05.08.2007)';
                }
                return null;
              },
            ),
            const SizedBox(height: AppSpacing.md),
            Text(
              'Пол',
              style: textTheme.labelLarge?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: AppSpacing.xs),
            Wrap(
              key: const Key('edit_profile_gender_selector'),
              spacing: 8,
              runSpacing: 8,
              children: [
                ChoiceChip(
                  label: const Text('Не указан'),
                  selected: _selectedGender == UserGender.unspecified ||
                      _selectedGender == UserGender.other,
                  onSelected: widget.isSaving
                      ? null
                      : (_) => setState(
                            () => _selectedGender = UserGender.unspecified,
                          ),
                ),
                ChoiceChip(
                  label: const Text('Муж.'),
                  selected: _selectedGender == UserGender.male,
                  onSelected: widget.isSaving
                      ? null
                      : (_) => setState(
                            () => _selectedGender = UserGender.male,
                          ),
                ),
                ChoiceChip(
                  label: const Text('Жен.'),
                  selected: _selectedGender == UserGender.female,
                  onSelected: widget.isSaving
                      ? null
                      : (_) => setState(
                            () => _selectedGender = UserGender.female,
                          ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}