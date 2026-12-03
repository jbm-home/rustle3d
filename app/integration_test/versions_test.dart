// Project versions in the app (spec 44): a version saved under a name from
// the Versions window is listed, and going back to it brings the project
// back, keeping the state left as a version too.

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

  testWidgets('a version is saved and the project goes back to it', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = Engine.open(path: '$dir/Collar.r3d');
    dynamic run(Map<String, Object?> step) =>
        jsonDecode(engine.run(stepJson: jsonEncode(step)));
    run({
      'type': 'panel.create_rect',
      'name': 'Front',
      'origin': [0, 0],
      'width': 400,
      'height': 600,
    });
    int pieces() => (run({'type': 'panel.list'}) as List).length;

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

    await tester.tap(find.byKey(const ValueKey('versionsButton')));
    await frames();
    await tester.enterText(
      find.byKey(const ValueKey('versionName')),
      'before the collar',
    );
    await tester.tap(find.byKey(const ValueKey('versionSave')));
    await frames();
    expect(find.text('before the collar'), findsOneWidget);
    final saved = (run({'type': 'version.list'})['versions'] as List).single;
    await tester.tap(find.text('Close'));
    await frames();

    // The collar: a second piece.
    run({
      'type': 'panel.create_rect',
      'name': 'Collar',
      'origin': [500, 0],
      'width': 300,
      'height': 80,
    });
    expect(pieces(), 2);

    await tester.tap(find.byKey(const ValueKey('versionsButton')));
    await frames();
    await tester.tap(find.byKey(ValueKey('versionRestore:${saved['id']}')));
    await frames();
    await tester.tap(find.byKey(const ValueKey('versionRestoreConfirm')));
    await frames();
    expect(pieces(), 1);
    final versions = run({'type': 'version.list'})['versions'] as List;
    expect(versions, hasLength(2));
    expect(versions.first['before'], saved['id']);
  });
}
