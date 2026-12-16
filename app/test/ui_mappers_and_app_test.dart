import 'package:app/main.dart';
import 'package:app/models/ui_models.dart' as ui;
import 'package:app/screens/chat/chat_profile_screen.dart';
import 'package:app/screens/connected/ui_mappers.dart';
import 'package:app/screens/profile/digital_twin_settings_screen.dart';
import 'package:app/src/rust/third_party/contexta_common/models.dart' as rust;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:uuid/uuid.dart';

void main() {
  const uuid = Uuid();

  group('UI mappers for FRB DTOs', () {
    test('buildThreadChips merges known threads and derives fallback chips', () {
      final chatId = UuidValue.fromString(uuid.v4());
      final t1 = UuidValue.fromString(uuid.v4());
      final t2 = UuidValue.fromString(uuid.v4());
      final senderId = UuidValue.fromString(uuid.v4());

      final known = [
        rust.ThreadDto(
          id: t1,
          chatId: chatId,
          title: 'Релиз MVP',
          summary: null,
          colorIdx: 3,
          messageCount: 1,
          lastMessageAt: DateTime.now(),
        ),
      ];

      final msgs = [
        rust.MessageDto(
          id: UuidValue.fromString(uuid.v4()),
          chatId: chatId,
          senderId: senderId,
          threadId: t1,
          kind: rust.MessageKind.text,
          text: 'One',
          sentByTwin: false,
          deliveryStatus: rust.DeliveryStatus.sent,
          createdAt: DateTime(2026, 12, 16, 10, 0),
        ),
        rust.MessageDto(
          id: UuidValue.fromString(uuid.v4()),
          chatId: chatId,
          senderId: senderId,
          threadId: t1,
          kind: rust.MessageKind.text,
          text: 'Two',
          sentByTwin: false,
          deliveryStatus: rust.DeliveryStatus.sent,
          createdAt: DateTime(2026, 12, 16, 10, 1),
        ),
        rust.MessageDto(
          id: UuidValue.fromString(uuid.v4()),
          chatId: chatId,
          senderId: senderId,
          threadId: t2,
          kind: rust.MessageKind.text,
          text: 'Three',
          sentByTwin: false,
          deliveryStatus: rust.DeliveryStatus.sent,
          createdAt: DateTime(2026, 12, 16, 10, 2),
        ),
      ];

      final chips = buildThreadChips(knownThreads: known, messages: msgs);
      expect(chips.length, 2);
      final chip1 = chips.firstWhere((c) => c.id == t1.uuid);
      expect(chip1.title, 'Релиз MVP');
      expect(chip1.colorIdx, 3);
      expect(chip1.messageCount, 2);

      final chip2 = chips.firstWhere((c) => c.id == t2.uuid);
      expect(chip2.messageCount, 1);
    });

    test('mapMessagesForChatScreen orders newest-first with voice & twin metadata', () {
      final chatId = UuidValue.fromString(uuid.v4());
      final meId = UuidValue.fromString(uuid.v4());
      final peerId = UuidValue.fromString(uuid.v4());
      final tid = UuidValue.fromString(uuid.v4());

      final older = rust.MessageDto(
        id: UuidValue.fromString(uuid.v4()),
        chatId: chatId,
        senderId: peerId,
        threadId: tid,
        kind: rust.MessageKind.voice,
        transcript: 'Встреча в пятницу в 18:00',
        sentByTwin: false,
        deliveryStatus: rust.DeliveryStatus.delivered,
        attachment: rust.AttachmentDto(
          url: '/api/v1/attachments/1',
          mimeType: 'audio/ogg',
          fileName: 'note.ogg',
          sizeBytes: BigInt.from(4096),
          durationMs: 12000,
        ),
        createdAt: DateTime(2026, 12, 16, 10, 0),
      );
      final newer = rust.MessageDto(
        id: UuidValue.fromString(uuid.v4()),
        chatId: chatId,
        senderId: meId,
        threadId: tid,
        kind: rust.MessageKind.text,
        text: 'Договорились!',
        sentByTwin: true,
        deliveryStatus: rust.DeliveryStatus.read,
        createdAt: DateTime(2026, 12, 16, 10, 5),
      );

      final mapped = mapMessagesForChatScreen(
        chronologicalMessages: [older, newer],
        currentUserId: meId,
        threads: [
          ui.ChatThreadChip(id: tid.uuid, title: 'Презентация', colorIdx: 2),
        ],
      );

      expect(mapped.length, 2);
      expect(mapped.first.id, newer.id.uuid);
      expect(mapped.first.isOutgoing, isTrue);
      expect(mapped.first.isAutoTwinReply, isTrue);
      expect(mapped.first.threadTitle, 'Презентация');
      expect(mapped.first.threadColorIdx, 2);

      expect(mapped.last.id, older.id.uuid);
      expect(mapped.last.isOutgoing, isFalse);
      expect(mapped.last.voice, isNotNull);
      expect(mapped.last.voice!.transcript, 'Встреча в пятницу в 18:00');
      expect(mapped.last.voice!.duration, const Duration(milliseconds: 12000));
    });

    test('maps twin modes, fraud severity, memory kinds, and byte sizes', () {
      expect(mapTwinMode(rust.TwinMode.autoReply), TwinResponseMode.autoReply);
      expect(mapTwinMode(rust.TwinMode.suggest), TwinResponseMode.ghostTextOnly);
      expect(
        unmapTwinMode(TwinResponseMode.autoReply, enabled: true),
        rust.TwinMode.autoReply,
      );
      expect(
        unmapTwinMode(TwinResponseMode.autoReply, enabled: false),
        rust.TwinMode.off,
      );

      expect(mapFraudSeverity(rust.FraudSeverity.critical), ui.FraudSeverity.danger);
      expect(mapFraudSeverity(rust.FraudSeverity.medium), ui.FraudSeverity.warning);

      expect(mapMemoryKind(rust.MemoryKind.deadline), MemoryEntryKind.task);
      expect(mapMemoryKind(rust.MemoryKind.agreement), MemoryEntryKind.decision);
      expect(mapMemoryKind(rust.MemoryKind.fact), MemoryEntryKind.fact);

      expect(formatBytesLabel(BigInt.from(512)), '512 Б');
      expect(formatBytesLabel(BigInt.from(2048)), '2.0 КБ');
      expect(computeInitials('Contexta Team'), 'CT');
    });
  });

  testWidgets('ContextaApp renders wired polished UI in mock mode', (tester) async {
    SharedPreferences.setMockInitialValues(<String, Object>{});
    await tester.pumpWidget(const ProviderScope(child: ContextaApp()));
    await tester.pumpAndSettle();

    expect(find.byType(ContextaApp), findsOneWidget);
    expect(find.text('Чаты'), findsOneWidget);
    expect(find.text('Команда релиза'), findsOneWidget);
  });
}
