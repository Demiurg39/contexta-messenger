import 'package:material_ui/material_ui.dart';

import '../../models/ui_models.dart';
import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';
import '../../widgets/floating_nav_capsule.dart';

class HomeScreen extends StatelessWidget {
  const HomeScreen({
    super.key,
    required this.currentTab,
    required this.unreadChatsCount,
    required this.onSelectTab,
    required this.tabBody,
    this.detailPane,
  });

  final MainNavTab currentTab;
  final int unreadChatsCount;
  final ValueChanged<MainNavTab> onSelectTab;
  final Widget tabBody;
  final Widget? detailPane;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ext = context.messengerExt;

    return LayoutBuilder(
      builder: (context, constraints) {
        final isDesktop =
            constraints.maxWidth >= AppSpacing.desktopSplitBreakpoint;

        if (!isDesktop) {
          return Scaffold(
            body: Stack(
              children: [
                Positioned.fill(child: tabBody),
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: FloatingNavCapsule(
                    currentTab: currentTab,
                    unreadChatsCount: unreadChatsCount,
                    onSelectTab: onSelectTab,
                  ),
                ),
              ],
            ),
          );
        }

        return Scaffold(
          body: Row(
            children: [
              SizedBox(
                width: AppSpacing.desktopChatListWidth,
                child: Stack(
                  children: [
                    Positioned.fill(
                      child: tabBody,
                    ),
                    Positioned(
                      left: 0,
                      right: 0,
                      bottom: 0,
                      child: FloatingNavCapsule(
                        currentTab: currentTab,
                        unreadChatsCount: unreadChatsCount,
                        onSelectTab: onSelectTab,
                      ),
                    ),
                  ],
                ),
              ),
              VerticalDivider(width: 1, thickness: 1, color: ext.hairlineBorder),
              Expanded(
                child: detailPane ??
                    ColoredBox(
                      color: scheme.surfaceContainerLowest,
                      child: Center(
                        child: Text(
                          'Выберите чат или раздел',
                          style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ),
                    ),
              ),
            ],
          ),
        );
      },
    );
  }
}