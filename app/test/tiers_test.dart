// The library's dialog for a skirt's tiers (spec 69): the fullness is
// asked from two tiers, checked, and given as a ratio.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/src/i18n.dart';
import 'package:rustle3d/src/tiers.dart';

void main() {
  final add = find.byKey(const Key('tiersAdd'));
  final fullness = find.byKey(const Key('tierFullness'));

  /// Opens the dialog; the list gets its answer once closed.
  Future<List<Map<String, Object?>?>> open(
    WidgetTester tester, {
    Map<String, dynamic> can = const {
      'least': 1,
      'most': 4,
      'usual': 1,
      'usual_ratio': 1.5,
    },
  }) async {
    final answers = <Map<String, Object?>?>[];
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [
          L.delegate,
          ...GlobalMaterialLocalizations.delegates,
        ],
        supportedLocales: L.supportedLocales,
        home: Builder(
          builder: (context) => TextButton(
            onPressed: () async => answers.add(
              await askTiers(context, title: 'Straight skirt', can: can),
            ),
            child: const Text('open'),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    return answers;
  }

  testWidgets('one tier is the plain skirt', (tester) async {
    final answers = await open(tester);
    expect(fullness, findsNothing);
    await tester.tap(add);
    await tester.pumpAndSettle();
    expect(answers, [<String, Object?>{}]);
  });

  testWidgets('a fullness out of range is refused, then corrected', (
    tester,
  ) async {
    final answers = await open(tester);
    await tester.tap(find.text('3'));
    await tester.pumpAndSettle();
    await tester.enterText(fullness, '400');
    await tester.tap(add);
    await tester.pumpAndSettle();
    expect(find.textContaining('between 100 and 300'), findsOneWidget);
    expect(answers, isEmpty);
    await tester.enterText(fullness, '180');
    await tester.tap(add);
    await tester.pumpAndSettle();
    expect(answers, [
      {'tiers': 3, 'tier_ratio': 1.8},
    ]);
  });

  testWidgets('a petticoat has two tiers at least, full ones', (tester) async {
    final answers = await open(
      tester,
      can: {'least': 2, 'most': 4, 'usual': 3, 'usual_ratio': 2.2},
    );
    expect(find.text('1'), findsNothing);
    await tester.tap(add);
    await tester.pumpAndSettle();
    expect(answers, [
      {'tiers': 3, 'tier_ratio': 2.2},
    ]);
  });
}
