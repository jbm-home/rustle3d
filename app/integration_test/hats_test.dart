// Hats (spec 80): a beret added from the pattern library to a skirt's
// project goes around the head, and its band's place says so.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a beret is added from the library, around the head', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = Engine.open(path: '$dir/Skirt.r3d');
    engine.run(
      stepJson: jsonEncode({
        'type': 'avatar.set',
        'body': {
          'masculinity': 0,
          'height_cm': 168,
          'bust_cm': 90,
          'waist_cm': 73,
          'hips_cm': 98,
        },
      }),
    );
    await tester.runAsync(
      () => engine.runLong(
        stepJson: jsonEncode({
          'type': 'template.apply',
          'template': 'a_line_skirt',
        }),
      ),
    );
    List<dynamic> garments() => jsonDecode(
      engine.run(stepJson: '{"type":"project.summary"}'),
    )['garments'];
    expect(garments(), hasLength(1));

    File('$dir/tour-seen').createSync();
    await tester.pumpWidget(
      Rustle3dApp(
        store: ProjectStore(projectsDir: dir, libraryDir: dir),
        engine: engine,
      ),
    );
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    await frames(20);
    for (
      var i = 0;
      i < 300 && find.byType(ModalBarrier).evaluate().isNotEmpty;
      i++
    ) {
      await tester.pump(const Duration(milliseconds: 100));
    }

    // Added from the library.
    await tester.tap(find.byKey(const ValueKey('addGarment')));
    await frames();
    await tester.tap(find.byKey(const ValueKey('openPatternLibrary')));
    await frames();
    final beret = find.byKey(const ValueKey('libraryBuiltin:beret'));
    await tester.ensureVisible(beret);
    await frames(2);
    await tester.tap(beret);
    for (var i = 0; i < 300 && garments().length < 2; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 100)),
      );
      await tester.pump();
    }
    expect(garments(), hasLength(2));
    final summary = jsonDecode(
      engine.run(stepJson: '{"type":"project.summary"}'),
    );
    final panels = [
      for (final p in summary['panels'] as List)
        jsonDecode(
          engine.run(
            stepJson: jsonEncode({'type': 'panel.get', 'panel': p['id']}),
          ),
        ),
    ].where((p) => p['placement']?['around'] == 'head').toList();
    expect(panels, hasLength(9));
    for (final p in panels) {
      expect(p['placement']['angle_deg'], inInclusiveRange(0, 359));
    }
    expect(tester.takeException(), isNull);
  });
}
