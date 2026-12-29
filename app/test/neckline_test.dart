// The library's dialog for a bustier (docs/specs/82-bustier.md): its
// neckline and its cut, asked together and given to template.apply.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/src/i18n.dart';
import 'package:rustle3d/src/neckline.dart';

void main() {
  /// Opens the dialog for a template; the list gets its answer.
  Future<List<Map<String, Object?>?>> open(
    WidgetTester tester,
    Map<String, dynamic> entry,
  ) async {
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
              await askNeckline(context, title: 'Bustier', entry: entry),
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

  Future<void> tap(WidgetTester tester, String key) async {
    await tester.tap(find.byKey(Key(key)));
    await tester.pumpAndSettle();
  }

  const bustier = <String, dynamic>{
    'necklines': [
      {'shape': 'sweetheart'},
      {'shape': 'straight'},
    ],
    'shapings': ['princess', 'darts'],
  };

  testWidgets('a bustier left as it is asks for nothing', (tester) async {
    final answers = await open(tester, bustier);
    await tap(tester, 'neckAdd');
    expect(answers, [<String, Object?>{}]);
  });

  testWidgets('a bustier with darts, off the shoulder', (tester) async {
    final answers = await open(tester, bustier);
    await tap(tester, 'shaping_darts');
    await tap(tester, 'offShoulder');
    await tap(tester, 'neckAdd');
    expect(answers, [
      {
        'bodice': {'shaping': 'darts', 'off_shoulder': true},
      },
    ]);
  });

  testWidgets('a T-shirt is not asked for a cut', (tester) async {
    final answers = await open(tester, const {
      'necklines': [
        {'shape': 'round', 'depth_cm': 9.0},
        {'shape': 'v', 'depth_cm': 16.0},
      ],
    });
    expect(find.byKey(const Key('offShoulder')), findsNothing);
    await tap(tester, 'neck_v');
    await tap(tester, 'neckAdd');
    expect(answers, [
      {
        'neckline': {'shape': 'v'},
      },
    ]);
  });
}
