// What goes wrong with a drape is said in the 3D view: a piece sewn to
// nothing that falls off the body, a pin that cannot be right.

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

  testWidgets('a fallen piece is named in the 3D view', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = Engine.open(path: '$dir/Loose.r3d');
    Map<String, dynamic> run(Map<String, Object?> step) =>
        jsonDecode(engine.run(stepJson: jsonEncode(step)))
            as Map<String, dynamic>;
    run({
      'type': 'avatar.set',
      'body': {
        'masculinity': 0,
        'height_cm': 168,
        'bust_cm': 90,
        'waist_cm': 73,
        'hips_cm': 98,
      },
    });
    final piece = run({
      'type': 'panel.create_rect',
      'name': 'Loose patch',
      'width': 150,
      'height': 150,
    });
    run({
      'type': 'panel.place',
      'panel': (piece['created'] as List).first,
      'angle_deg': 0,
      'top_cm': 130,
      'offset_mm': 60,
    });
    expect((await engine.resetSimulation()).fallen, isEmpty);

    // The first-launch tour would cover the views: seen already.
    File('$dir/tour-seen').createSync();
    await tester.pumpWidget(
      Rustle3dApp(
        store: ProjectStore(projectsDir: dir, libraryDir: dir),
        engine: engine,
      ),
    );
    await tester.pump(const Duration(milliseconds: 500));
    expect(find.byKey(const ValueKey('fallen')), findsNothing);

    await engine.runSimulation(running: true);
    final notice = find.byKey(const ValueKey('fallen'));
    for (var i = 0; i < 200 && notice.evaluate().isEmpty; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
    expect(notice, findsOneWidget);
    expect(find.textContaining('Loose patch'), findsWidgets);

    // A pin 2 m above it, as an agent may add one: the drape pauses and
    // says so; without the pin it goes on.
    final pin = run({
      'type': 'pin.add',
      'panel': (piece['created'] as List).first,
      'at': [75, 75],
      'position': [0, 3, 0.2],
    });
    final refused = find.byKey(const ValueKey('refusedPins'));
    for (var i = 0; i < 200 && refused.evaluate().isEmpty; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
    expect(refused, findsOneWidget);
    expect(engine.simulationStatus().running, isFalse);
    engine.unpin(pin: (pin['created'] as List).first as String);
    for (var i = 0; i < 200 && refused.evaluate().isNotEmpty; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
    expect(refused, findsNothing);
    expect(engine.simulationStatus().running, isTrue);
  });
}
