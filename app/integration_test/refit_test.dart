// Refit (spec 54): a dress altered for a larger body from its settings keeps
// its ease, in one undo step.

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a dress is altered for a larger body', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    File('$dir/region.json')
        .writeAsStringSync('{"sizes": "eu", "units": "metric"}');
    final engine = Engine.open(
      path: await store.create(name: 'Dress', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    run({'type': 'template.apply', 'template': 'dress'});
    Map<String, double> eases() => {
      for (final x
          in run({'type': 'garment.ease', 'garment': 'garment:1'})['levels']
              as List)
        x['at'] as String: (x['ease_mm'] as num).toDouble(),
    };
    double bust() =>
        (run({'type': 'avatar.get'})['body']['bust_cm'] as num).toDouble();
    final (before, was) = (eases(), bust());

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    await tester.tap(find.byKey(const ValueKey('garmentLine:garment:1')));
    await frames(5);
    await tester.tap(find.byKey(const Key('garment-refit')));
    await frames();
    await tester.enterText(find.byKey(const Key('bodyField_bust_cm')), '106');
    await frames(5);
    await tester.tap(find.byKey(const Key('refit-apply')));
    final close = find.byKey(const Key('refit-close'));
    for (var i = 0; i < 1500 && close.evaluate().isEmpty; i++) {
      await frames(1);
    }
    expect(find.byKey(const Key('refit-after-chest')), findsOneWidget);
    expect(find.byKey(const Key('refit-refused')), findsNothing);
    await tester.tap(close);
    await frames();
    expect(bust(), 106);
    final after = eases();
    for (final at in ['chest', 'waist', 'hips']) {
      expect(after[at], closeTo(before[at]!, 6), reason: at);
    }
    run({'type': 'history.undo'});
    expect(bust(), was);
    expect(eases(), before);
  });
}
