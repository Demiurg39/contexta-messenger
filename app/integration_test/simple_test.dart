import 'package:app/main.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('App starts', (tester) async {
    await tester.pumpWidget(const ProviderScope(child: ContextaApp()));
    await tester.pumpAndSettle();
    expect(find.byType(ContextaApp), findsOneWidget);
    expect(find.text('Чаты'), findsOneWidget);
  });
}
