// The user's own fabric (spec 49): readings typed in the dialog become
// the garment's measured fabric; refused ones are named with their test
// and come back in the fields.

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

  testWidgets('a weighed square measures the garment\'s fabric', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = Engine.open(path: '$dir/Skirt.r3d');
    engine.run(
      stepJson: jsonEncode({
        'type': 'template.apply',
        'template': 'a_line_skirt',
      }),
    );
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
    // The garment picked in the list shows its settings.
    await tester.tap(find.byKey(const ValueKey('garmentLine:garment:1')));
    await frames();
    Map<String, dynamic> garment() =>
        (jsonDecode(engine.run(stepJson: '{"type":"project.summary"}'))
                as Map<String, dynamic>)['garments'][0]
            as Map<String, dynamic>;
    Future<void> open() async {
      final button = find.byKey(const Key('measure-fabric'));
      await tester.ensureVisible(button);
      await tester.pump();
      await tester.tap(button);
      await frames();
    }

    Future<void> type(String path, String text) async {
      final field = find.descendant(
        of: find.byKey(Key('measure-$path')),
        matching: find.byType(TextField),
      );
      await tester.ensureVisible(field);
      await tester.pump();
      await tester.enterText(field, text);
      await tester.pump();
    }

    String typed(String path) => tester
        .widget<TextField>(
          find.descendant(
            of: find.byKey(Key('measure-$path')),
            matching: find.byType(TextField),
          ),
        )
        .controller!
        .text;

    // 500 g on 20 × 20 cm is no fabric: refused, named, kept.
    await open();
    await type('weighed.length_mm', '20');
    await type('weighed.width_mm', '20');
    await type('weighed.mass_g', '500');
    await tester.tap(find.byKey(const Key('measure-use')));
    await frames();
    expect(find.textContaining('Weight:'), findsOneWidget);
    expect(garment()['measured'], isNull);

    await open();
    expect(typed('weighed.mass_g'), '500');
    await type('weighed.mass_g', '9');
    await tester.tap(find.byKey(const Key('measure-use')));
    await frames();
    final measured = garment()['measured'] as Map<String, dynamic>;
    expect(measured['measurements']['weighed']['mass_g'], 9);
    expect(find.text('Measured fabric'), findsOneWidget);

    // Opened again: the readings as taken; forgotten: back to the preset.
    await open();
    expect(typed('weighed.mass_g'), '9');
    await tester.tap(find.byKey(const Key('measure-forget')));
    await frames();
    expect(garment()['measured'], isNull);
  });
}
