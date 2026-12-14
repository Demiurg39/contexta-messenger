import 'package:app/main.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('app boots', (tester) async {
    await tester.pumpWidget(const ContextaPreviewApp());
    await tester.pumpAndSettle();
    expect(find.byType(ContextaPreviewApp), findsOneWidget);
  });
}