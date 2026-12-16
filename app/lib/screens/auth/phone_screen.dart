import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';

@immutable
class CountryDialCode {
  const CountryDialCode({
    required this.iso,
    required this.name,
    required this.dialCode,
    required this.maxDigits,
    required this.groups,
  });

  final String iso;
  final String name;
  final String dialCode;
  final int maxDigits;
  final List<int> groups;
}

const List<CountryDialCode> defaultCountryDialCodes = [
  CountryDialCode(
    iso: 'KG',
    name: 'Кыргызстан',
    dialCode: '+996',
    maxDigits: 9,
    groups: [3, 3, 3],
  ),
  CountryDialCode(
    iso: 'RU',
    name: 'Россия',
    dialCode: '+7',
    maxDigits: 10,
    groups: [3, 3, 2, 2],
  ),
  CountryDialCode(
    iso: 'KZ',
    name: 'Казахстан',
    dialCode: '+7',
    maxDigits: 10,
    groups: [3, 3, 2, 2],
  ),
  CountryDialCode(
    iso: 'UZ',
    name: 'Узбекистан',
    dialCode: '+998',
    maxDigits: 9,
    groups: [2, 3, 2, 2],
  ),
  CountryDialCode(
    iso: 'DE',
    name: 'Германия',
    dialCode: '+49',
    maxDigits: 11,
    groups: [3, 4, 4],
  ),
  CountryDialCode(
    iso: 'US',
    name: 'США',
    dialCode: '+1',
    maxDigits: 10,
    groups: [3, 3, 4],
  ),
];

class PhoneScreen extends StatefulWidget {
  const PhoneScreen({
    super.key,
    required this.onSubmitPhone,
    this.countries = defaultCountryDialCodes,
    this.initialCountry,
    this.isLoading = false,
    this.errorText,
  });

  final ValueChanged<String> onSubmitPhone;
  final List<CountryDialCode> countries;
  final CountryDialCode? initialCountry;
  final bool isLoading;
  final String? errorText;

  @override
  State<PhoneScreen> createState() => _PhoneScreenState();
}

class _PhoneScreenState extends State<PhoneScreen> {
  final TextEditingController _phoneCtrl = TextEditingController();
  late CountryDialCode _selectedCountry;
  String? _validationError;

  @override
  void initState() {
    super.initState();
    _selectedCountry = widget.initialCountry ?? widget.countries.first;
  }

  @override
  void dispose() {
    _phoneCtrl.dispose();
    super.dispose();
  }

  String _digitsOnly(String value) => value.replaceAll(RegExp(r'\D'), '');

  String _hintForCountry(CountryDialCode country) {
    return country.groups.map((len) => '0' * len).join(' ');
  }

  Future<void> _openCountryPicker() async {
    final chosen = await showModalBottomSheet<CountryDialCode>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      builder: (ctx) => _CountryPickerSheet(countries: widget.countries),
    );
    if (chosen != null && chosen != _selectedCountry) {
      setState(() {
        _selectedCountry = chosen;
        _validationError = null;
        _phoneCtrl.clear();
      });
    }
  }

  void _submit() {
    if (widget.isLoading) return;
    final digits = _digitsOnly(_phoneCtrl.text);
    if (digits.length < _selectedCountry.maxDigits) {
      setState(() {
        _validationError =
        'Введите ${_selectedCountry.maxDigits} цифр номера для ${_selectedCountry.name}';
      });
      return;
    }
    setState(() => _validationError = null);
    widget.onSubmitPhone('${_selectedCountry.dialCode}$digits');
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    final activeError = _validationError ?? widget.errorText;

    return Scaffold(
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 420),
            child: Padding(
              padding: const EdgeInsets.all(AppSpacing.lg),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  const Spacer(),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: Container(
                      width: 52,
                      height: 52,
                      decoration: BoxDecoration(
                        color: scheme.primaryContainer,
                        borderRadius: AppRadii.squircleRadius,
                      ),
                      child: Icon(
                        Icons.chat_bubble_outline_rounded,
                        color: scheme.onPrimaryContainer,
                        size: 26,
                      ),
                    ),
                  ),
                  const SizedBox(height: AppSpacing.lg),
                  Text('Вход по номеру', style: textTheme.headlineSmall),
                  const SizedBox(height: AppSpacing.xs),
                  Text(
                    'Отправим код подтверждения в СМС. Новым пользователям сразу создадим профиль.',
                    style: textTheme.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: AppSpacing.xl),
                  InkWell(
                    onTap: widget.isLoading ? null : _openCountryPicker,
                    borderRadius: AppRadii.composerRadius,
                    child: Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: AppSpacing.md,
                        vertical: AppSpacing.sm + 2,
                      ),
                      decoration: BoxDecoration(
                        color: scheme.surfaceContainerLow,
                        borderRadius: AppRadii.composerRadius,
                        border: Border.all(color: ext.hairlineBorder),
                      ),
                      child: Row(
                        children: [
                          Text(
                            _selectedCountry.iso,
                            style: textTheme.labelLarge?.copyWith(
                              color: scheme.primary,
                            ),
                          ),
                          const SizedBox(width: AppSpacing.sm),
                          Expanded(
                            child: Text(
                              _selectedCountry.name,
                              style: textTheme.bodyLarge,
                            ),
                          ),
                          Text(
                            _selectedCountry.dialCode,
                            style: textTheme.titleSmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                          const SizedBox(width: AppSpacing.xxs),
                          Icon(
                            Icons.expand_more_rounded,
                            color: scheme.onSurfaceVariant,
                          ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: AppSpacing.sm),
                  TextField(
                    controller: _phoneCtrl,
                    enabled: !widget.isLoading,
                    keyboardType: TextInputType.phone,
                    textInputAction: TextInputAction.done,
                    onSubmitted: (_) => _submit(),
                    onChanged: (_) {
                      if (_validationError != null) {
                        setState(() => _validationError = null);
                      }
                    },
                    inputFormatters: [
                      FilteringTextInputFormatter.digitsOnly,
                      LengthLimitingTextInputFormatter(_selectedCountry.maxDigits),
                      _GroupedPhoneFormatter(_selectedCountry.groups),
                    ],
                    decoration: InputDecoration(
                      prefixText: '${_selectedCountry.dialCode} ',
                      prefixStyle: textTheme.bodyLarge?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                      hintText: _hintForCountry(_selectedCountry),
                      errorText: activeError,
                    ),
                  ),
                  const SizedBox(height: AppSpacing.lg),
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
                          : const Text('Получить код'),
                    ),
                  ),
                  const Spacer(flex: 2),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _CountryPickerSheet extends StatefulWidget {
  const _CountryPickerSheet({required this.countries});

  final List<CountryDialCode> countries;

  @override
  State<_CountryPickerSheet> createState() => _CountryPickerSheetState();
}

class _CountryPickerSheetState extends State<_CountryPickerSheet> {
  String _query = '';

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final scheme = Theme.of(context).colorScheme;

    final q = _query.trim().toLowerCase();
    final items = q.isEmpty
        ? widget.countries
        : widget.countries.where((c) {
      return c.name.toLowerCase().contains(q) ||
          c.dialCode.contains(q) ||
          c.iso.toLowerCase().contains(q);
    }).toList();

    return Padding(
      padding: EdgeInsets.only(
        left: AppSpacing.md,
        right: AppSpacing.md,
        top: AppSpacing.md,
        bottom: MediaQuery.of(context).viewInsets.bottom + AppSpacing.md,
      ),
      child: SizedBox(
        height: 440,
        child: Column(
          children: [
            Text('Выберите страну', style: textTheme.titleMedium),
            const SizedBox(height: AppSpacing.sm),
            TextField(
              autofocus: true,
              onChanged: (v) => setState(() => _query = v),
              decoration: const InputDecoration(
                hintText: 'Страна или код (+996)',
                prefixIcon: Icon(Icons.search_rounded, size: 20),
                isDense: true,
              ),
            ),
            const SizedBox(height: AppSpacing.xs),
            Expanded(
              child: ListView.builder(
                itemCount: items.length,
                itemBuilder: (context, index) {
                  final country = items[index];
                  return ListTile(
                    onTap: () => Navigator.of(context).pop(country),
                    leading: Text(
                      country.iso,
                      style: textTheme.labelLarge?.copyWith(color: scheme.primary),
                    ),
                    title: Text(country.name),
                    trailing: Text(
                      country.dialCode,
                      style: textTheme.bodyMedium?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _GroupedPhoneFormatter extends TextInputFormatter {
  const _GroupedPhoneFormatter(this.groups);

  final List<int> groups;

  @override
  TextEditingValue formatEditUpdate(
      TextEditingValue oldValue,
      TextEditingValue newValue,
      ) {
    final digits = newValue.text.replaceAll(RegExp(r'\D'), '');
    if (digits.isEmpty) {
      return const TextEditingValue();
    }

    final buffer = StringBuffer();
    var cursor = 0;
    for (var i = 0; i < groups.length && cursor < digits.length; i++) {
      if (i > 0) buffer.write(' ');
      final end = (cursor + groups[i]).clamp(0, digits.length);
      buffer.write(digits.substring(cursor, end));
      cursor = end;
    }
    if (cursor < digits.length) {
      buffer.write(' ${digits.substring(cursor)}');
    }

    final formatted = buffer.toString();
    return TextEditingValue(
      text: formatted,
      selection: TextSelection.collapsed(offset: formatted.length),
    );
  }
}