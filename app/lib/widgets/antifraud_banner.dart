import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';

class AntifraudBanner extends StatelessWidget {
  const AntifraudBanner({
    super.key,
    required this.alert,
    required this.onBlock,
    required this.onDismiss,
  });

  final FraudAlertModel alert;
  final VoidCallback onBlock;
  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    final bgColor = alert.severity == FraudSeverity.danger
        ? scheme.errorContainer
        : ext.fraudBannerBg;
    final fgColor = alert.severity == FraudSeverity.danger
        ? scheme.onErrorContainer
        : ext.fraudBannerFg;

    return Container(
      margin: const EdgeInsets.fromLTRB(
        AppSpacing.md,
        AppSpacing.xs,
        AppSpacing.md,
        AppSpacing.xxs,
      ),
      padding: const EdgeInsets.all(AppSpacing.sm + 2),
      decoration: BoxDecoration(
        color: bgColor,
        borderRadius: AppRadii.cardRadius,
        border: Border.all(color: ext.fraudBannerBorder),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(
                Icons.shield_rounded,
                size: 20,
                color: scheme.error,
              ),
              const SizedBox(width: AppSpacing.xs + 2),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      alert.title,
                      style: textTheme.titleSmall?.copyWith(color: fgColor),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      alert.description,
                      style: textTheme.bodySmall?.copyWith(
                        color: fgColor.withValues(alpha: 0.9),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.sm),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              TextButton(
                onPressed: onDismiss,
                style: TextButton.styleFrom(
                  foregroundColor: fgColor,
                  padding: const EdgeInsets.symmetric(
                    horizontal: AppSpacing.sm,
                    vertical: AppSpacing.xxs + 2,
                  ),
                  minimumSize: const Size(0, 36),
                ),
                child: const Text('Скрыть'),
              ),
              const SizedBox(width: AppSpacing.xs),
              FilledButton.tonal(
                onPressed: onBlock,
                style: FilledButton.styleFrom(
                  backgroundColor: scheme.error,
                  foregroundColor: scheme.onError,
                  padding: const EdgeInsets.symmetric(
                    horizontal: AppSpacing.md,
                    vertical: AppSpacing.xxs + 2,
                  ),
                  minimumSize: const Size(0, 36),
                ),
                child: const Text('Заблокировать'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}