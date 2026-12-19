import 'package:material_ui/material_ui.dart';

import '../../src/rust/third_party/contexta_common/models.dart';
import '../../theme/app_tokens.dart';
import '../../utils/formatters.dart';

@immutable
class NewProfileSubmission {
  const NewProfileSubmission({
    required this.firstName,
    this.lastName = '',
    this.username = '',
    this.birthDate = '',
    this.avatarPath,
    this.gender = UserGender.unspecified,
  });

  final String firstName;
  final String lastName;
  final String username;
  final String birthDate;
  final String? avatarPath;
  final UserGender gender;
}

class CreateProfileScreen extends StatefulWidget {
  const CreateProfileScreen({
    super.key,
    required this.onCompleteProfile,
    this.onPickAvatar,
    this.avatarPreviewUrl,
    this.isLoading = false,
    this.errorText,
  });

  final ValueChanged<NewProfileSubmission> onCompleteProfile;
  final VoidCallback? onPickAvatar;
  final String? avatarPreviewUrl;
  final bool isLoading;
  final String? errorText;

  @override
  State<CreateProfileScreen> createState() => _CreateProfileScreenState();
}

class _CreateProfileScreenState extends State<CreateProfileScreen> {
  final GlobalKey<FormState> _formKey = GlobalKey<FormState>();
  final TextEditingController _firstNameCtrl = TextEditingController();
  final TextEditingController _lastNameCtrl = TextEditingController();
  final TextEditingController _usernameCtrl = TextEditingController();
  final TextEditingController _birthDateCtrl = TextEditingController();
  UserGender _selectedGender = UserGender.unspecified;

  @override
  void dispose() {
    _firstNameCtrl.dispose();
    _lastNameCtrl.dispose();
    _usernameCtrl.dispose();
    _birthDateCtrl.dispose();
    super.dispose();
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

  String _normalizeUsername(String raw) {
    final clean = raw.trim().replaceFirst(RegExp(r'^@+'), '');
    if (clean.isEmpty) return '';
    return '@$clean';
  }

  void _submit() {
    if (widget.isLoading) return;
    if (!(_formKey.currentState?.validate() ?? false)) return;
    final normalizedBirthday = normalizeBirthdayToIso(_birthDateCtrl.text) ?? '';
    widget.onCompleteProfile(
      NewProfileSubmission(
        firstName: _firstNameCtrl.text.trim(),
        lastName: _lastNameCtrl.text.trim(),
        username: _normalizeUsername(_usernameCtrl.text),
        birthDate: normalizedBirthday,
        avatarPath: widget.avatarPreviewUrl,
        gender: _selectedGender,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;

    final initials = _firstNameCtrl.text.trim().isNotEmpty
        ? _firstNameCtrl.text.trim().characters.take(2).toString().toUpperCase()
        : '?';

    return Scaffold(
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 420),
            child: Form(
              key: _formKey,
              child: ListView(
                padding: const EdgeInsets.all(AppSpacing.lg),
                children: [
                  const SizedBox(height: AppSpacing.md),
                  Text('Создание профиля', style: textTheme.headlineSmall),
                  const SizedBox(height: AppSpacing.xs),
                  Text(
                    'Укажите имя, чтобы собеседники узнали вас',
                    style: textTheme.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: AppSpacing.xl),
                  Center(
                    child: Stack(
                      clipBehavior: Clip.none,
                      children: [
                        CircleAvatar(
                          radius: 44,
                          backgroundColor: scheme.secondaryContainer,
                          foregroundColor: scheme.onSecondaryContainer,
                          backgroundImage: widget.avatarPreviewUrl != null &&
                              widget.avatarPreviewUrl!.isNotEmpty
                              ? NetworkImage(widget.avatarPreviewUrl!)
                              : null,
                          child: widget.avatarPreviewUrl == null ||
                              widget.avatarPreviewUrl!.isEmpty
                              ? Text(initials, style: textTheme.headlineSmall)
                              : null,
                        ),
                        if (widget.onPickAvatar != null)
                          Positioned(
                            right: -2,
                            bottom: -2,
                            child: SizedBox(
                              width: 34,
                              height: 34,
                              child: FilledButton(
                                onPressed: widget.isLoading
                                    ? null
                                    : widget.onPickAvatar,
                                style: FilledButton.styleFrom(
                                  padding: EdgeInsets.zero,
                                  shape: const CircleBorder(),
                                ),
                                child: const Icon(
                                  Icons.add_a_photo_outlined,
                                  size: 16,
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                  if (widget.errorText != null &&
                      widget.errorText!.isNotEmpty) ...[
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
                  const SizedBox(height: AppSpacing.xl),
                  TextFormField(
                    controller: _firstNameCtrl,
                    enabled: !widget.isLoading,
                    textInputAction: TextInputAction.next,
                    onChanged: (_) => setState(() {}),
                    decoration: const InputDecoration(
                      labelText: 'Имя *',
                      hintText: 'Обязательное поле',
                    ),
                    validator: (v) {
                      if (v == null || v.trim().isEmpty) {
                        return 'Имя обязательно для заполнения';
                      }
                      return null;
                    },
                  ),
                  const SizedBox(height: AppSpacing.sm),
                  TextFormField(
                    controller: _lastNameCtrl,
                    enabled: !widget.isLoading,
                    textInputAction: TextInputAction.next,
                    decoration: const InputDecoration(
                      labelText: 'Фамилия',
                      hintText: 'Опционально',
                    ),
                  ),
                  const SizedBox(height: AppSpacing.sm),
                  TextFormField(
                    controller: _usernameCtrl,
                    enabled: !widget.isLoading,
                    textInputAction: TextInputAction.done,
                    onFieldSubmitted: (_) => _submit(),
                    decoration: const InputDecoration(
                      labelText: '@username',
                      hintText: 'Опционально, например @alex',
                    ),
                    validator: (v) {
                      final raw = (v ?? '').trim();
                      if (raw.isEmpty) return null;
                      final clean = raw.startsWith('@') ? raw.substring(1) : raw;
                      if (!RegExp(r'^[a-zA-Z0-9_]{3,32}$').hasMatch(clean)) {
                        return 'Допустимы латиница, цифры и _ (3–32 символа)';
                      }
                      return null;
                    },
                  ),
                  const SizedBox(height: AppSpacing.sm),
                  TextFormField(
                    controller: _birthDateCtrl,
                    enabled: !widget.isLoading,
                    textInputAction: TextInputAction.done,
                    onFieldSubmitted: (_) => _submit(),
                    decoration: InputDecoration(
                      labelText: 'Дата рождения',
                      hintText: 'ДД.ММ.ГГГГ (например, 05.08.2007)',
                      suffixIcon: IconButton(
                        key: const Key('create_birthday_picker_button'),
                        onPressed: widget.isLoading ? null : _pickBirthday,
                        icon: const Icon(
                          Icons.calendar_today_outlined,
                          size: 18,
                        ),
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
                    key: const Key('create_profile_gender_selector'),
                    spacing: 8,
                    runSpacing: 8,
                    children: [
                      ChoiceChip(
                        label: const Text('Не указан'),
                        selected: _selectedGender == UserGender.unspecified ||
                            _selectedGender == UserGender.other,
                        onSelected: widget.isLoading
                            ? null
                            : (_) => setState(
                                  () => _selectedGender = UserGender.unspecified,
                                ),
                      ),
                      ChoiceChip(
                        label: const Text('Муж.'),
                        selected: _selectedGender == UserGender.male,
                        onSelected: widget.isLoading
                            ? null
                            : (_) => setState(
                                  () => _selectedGender = UserGender.male,
                                ),
                      ),
                      ChoiceChip(
                        label: const Text('Жен.'),
                        selected: _selectedGender == UserGender.female,
                        onSelected: widget.isLoading
                            ? null
                            : (_) => setState(
                                  () => _selectedGender = UserGender.female,
                                ),
                      ),
                    ],
                  ),
                  const SizedBox(height: AppSpacing.xl),
                  SizedBox(
                    height: 50,
                    child: FilledButton(
                      onPressed: widget.isLoading ? null : _submit,
                      style: FilledButton.styleFrom(
                        shape: RoundedRectangleBorder(
                          borderRadius: AppRadii.composerRadius,
                        ),
                      ),
                      child: widget.isLoading
                          ? SizedBox(
                        width: 20,
                        height: 20,
                        child: CircularProgressIndicator(
                          strokeWidth: 2.2,
                          color: scheme.onPrimary,
                        ),
                      )
                          : const Text('Продолжить'),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}