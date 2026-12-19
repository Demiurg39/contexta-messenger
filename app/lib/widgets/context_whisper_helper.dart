import '../src/rust/third_party/contexta_common/models.dart';

const Set<String> _kStopWords = <String>{
  // Russian common stop words & filler
  'этот', 'этого', 'этому', 'этим', 'этой', 'этих', 'быть', 'будет', 'буду',
  'будем', 'была', 'было', 'были', 'когда', 'чтобы', 'потому', 'может',
  'можно', 'нужно', 'просто', 'очень', 'давай', 'давайте', 'привет', 'пока',
  'спасибо', 'хорошо', 'ладно', 'понял', 'поняла', 'сейчас', 'только', 'также',
  'более', 'менее', 'через', 'после', 'перед', 'между', 'меня', 'тебя', 'тебе',
  'него', 'себя', 'свои', 'свой', 'своя', 'свое', 'наши', 'ваши',
  'если', 'хотя', 'либо', 'даже', 'ведь', 'разве', 'нибудь', 'какой', 'какая',
  'какие', 'какого', 'сколько', 'куда', 'откуда', 'почему', 'зачем', 'здесь',
  'туда', 'сюда', 'всегда', 'никогда', 'потом', 'теперь', 'снова', 'опять',
  'вообще', 'конечно', 'кстати', 'вроде', 'типа', 'короче', 'точно', 'скажи',
  // English common stop words & filler
  'this', 'that', 'these', 'those', 'with', 'from', 'into', 'about', 'after',
  'before', 'between', 'under', 'over', 'there', 'their', 'they', 'them',
  'what', 'when', 'where', 'which', 'while', 'whose', 'would', 'could',
  'should', 'have', 'been', 'being', 'will', 'shall', 'were', 'just', 'like',
  'very', 'more', 'most', 'some', 'such', 'only', 'also', 'than', 'then',
  'here', 'your', 'yours', 'ours', 'hello', 'thanks', 'thank', 'okay', 'sure',
  'please', 'maybe', 'really', 'actually',
};

final RegExp _kWordPattern = RegExp(r'[a-zA-Zа-яА-ЯёЁ0-9]+');

/// Extracts meaningful lowercased tokens (length >= 4, excluding stop words).
Set<String> extractMeaningfulWords(String text) {
  final words = <String>{};
  for (final match in _kWordPattern.allMatches(text.toLowerCase())) {
    final token = match.group(0)!.replaceAll('ё', 'е');
    if (token.length < 4) continue;
    if (_kStopWords.contains(token)) continue;
    words.add(token);
  }
  return words;
}

bool _tokensMatch(String a, String b) {
  if (a == b) return true;
  // Light stem overlap for Russian/English inflections (e.g., "презентацию" <-> "презентация")
  if (a.length >= 5 && b.length >= 5) {
    final prefixLen = (a.length < b.length ? a.length : b.length) - 1;
    final stemLen = prefixLen >= 5 ? 5 : prefixLen;
    if (stemLen >= 4 && a.substring(0, stemLen) == b.substring(0, stemLen)) {
      return true;
    }
  }
  return false;
}

/// Zero-API local matcher comparing the latest incoming message's meaningful
/// words against already-loaded [memories]. Returns the best matching memory
/// or `null` if no relevant agreement/fact matches.
MemoryItemDto? matchContextWhisper({
  required String? latestIncomingText,
  required List<MemoryItemDto> memories,
  Set<String> dismissedMemoryIds = const <String>{},
}) {
  final incoming = latestIncomingText?.trim();
  if (incoming == null || incoming.isEmpty || memories.isEmpty) return null;

  final incomingWords = extractMeaningfulWords(incoming);
  if (incomingWords.isEmpty) return null;

  MemoryItemDto? best;
  var bestScore = 0;

  for (final memory in memories) {
    if (dismissedMemoryIds.contains(memory.id.uuid)) continue;
    final memoryWords = extractMeaningfulWords(memory.content);
    if (memoryWords.isEmpty) continue;

    var overlap = 0;
    for (final w in incomingWords) {
      if (memoryWords.any((mw) => _tokensMatch(w, mw))) {
        overlap++;
      }
    }
    if (overlap == 0) continue;

    // Slight boost for open/active tasks/agreements so unresolved commitments win ties.
    final score = overlap * 10 + (memory.isDone ? 0 : 1);
    if (score > bestScore) {
      bestScore = score;
      best = memory;
    }
  }

  return best;
}
