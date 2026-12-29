// Body measurements (spec 29): the Body panel lists the other
// measurements, estimated; one typed is kept and the avatar follows it;
// the reset button brings the estimate back; a cup types the underbust.

import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('type a neck, the avatar follows, back to the estimate', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final project = await store.create(
      name: 'Measured',
      body: store.standardBody(),
    );
    final engine = Engine.open(path: project);
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    // Wait out the busy card; the fit runs off the UI thread.
    Future<void> idle() async {
      for (var i = 0; i < 600; i++) {
        await tester.runAsync(
          () => Future.delayed(const Duration(milliseconds: 50)),
        );
        await frames(1);
        if (find.byType(ModalBarrier).evaluate().isEmpty) break;
      }
      await frames(5);
    }

    Map<String, dynamic> neck() {
      final got = jsonDecode(
        engine.run(stepJson: '{"type": "avatar.get"}'),
      ) as Map<String, dynamic>;
      return (got['measures'] as List).cast<Map<String, dynamic>>().firstWhere(
        (m) => m['name'] == 'neck',
      );
    }

    for (var i = 0; i < 600; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    expect(neck()['estimated'], isTrue);

    await tester.tap(find.byKey(const ValueKey('bodyLine')));
    await frames();
    await tester.tap(find.byKey(const ValueKey('tab_measures')));
    await frames();
    expect(find.byKey(const Key('measure_ankle')), findsOneWidget);

    final field = find.byKey(const Key('measure_neck'));
    await tester.ensureVisible(field);
    await frames();
    await tester.enterText(field, '40');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await idle();
    expect(neck()['estimated'], isFalse);
    expect(neck()['cm'], 40.0);
    expect((neck()['reached_cm'] as num).toDouble(), closeTo(40, 1));

    final reset = find.byKey(const Key('reset_neck'));
    expect(reset, findsOneWidget);
    await tester.tap(reset);
    await idle();
    expect(neck()['estimated'], isTrue);
    expect(find.byKey(const Key('reset_neck')), findsNothing);

    // The appearance has its tab; on the dress form, the hair waits for a
    // skin.
    await tester.tap(find.byKey(const ValueKey('tab_look')));
    await frames();
    expect(
      find.text(
        'Choose a skin tone to give the body hair, underwear and shoes: '
        'the grey dress form has none.',
      ),
      findsOneWidget,
    );

    // A skin swatch shows the body in that tone at once.
    final brown = find.byKey(const Key('skin_brown'));
    await tester.ensureVisible(brown);
    await frames();
    await tester.tap(brown);
    await frames();
    final skin = jsonDecode(engine.run(stepJson: '{"type": "avatar.get"}'));
    expect(skin['skin'], 'brown');

    // The faces a woman is offered: twelve, face 6 left out, three to a
    // row.
    await tester.ensureVisible(find.byKey(const Key('look_face')));
    await frames();
    await tester.tap(find.byKey(const Key('look_face')));
    await frames();
    double top(int face) => tester.getTopLeft(find.byKey(Key('face_$face'))).dy;
    expect([top(2), top(3)], [top(1), top(1)]);
    expect(top(4), greaterThan(top(1)));
    expect(find.byKey(const Key('face_6')), findsNothing);
    final face = find.byKey(const Key('face_13'));
    await tester.ensureVisible(face);
    await frames();
    await tester.tap(face);
    await frames();
    final faced = jsonDecode(engine.run(stepJson: '{"type": "avatar.get"}'));
    expect(faced['face'], 13);

    // On a skin, the hair: a style's picture, under its group, and a
    // colour swatch.
    await tester.ensureVisible(find.byKey(const Key('look_face')));
    await frames();
    await tester.tap(find.byKey(const Key('look_face')));
    await frames();
    await tester.ensureVisible(find.byKey(const Key('look_hair')));
    await frames();
    await tester.tap(find.byKey(const Key('look_hair')));
    await frames();
    final style = find.byKey(const Key('hair_blunt_bob_fringe'));
    await tester.ensureVisible(style);
    await frames();
    await tester.tap(style);
    await frames();
    final blonde = find.byKey(const Key('hairColour_blonde'));
    await tester.ensureVisible(blonde);
    await frames();
    await tester.tap(blonde);
    await frames();
    final hair = jsonDecode(engine.run(stepJson: '{"type": "avatar.get"}'));
    expect(hair['hair'], {'style': 'blunt_bob_fringe', 'colour': 'blonde'});

    // And the underwear: a bottom from its list, a colour, then hidden.
    await tester.ensureVisible(find.byKey(const Key('look_hair')));
    await frames();
    await tester.tap(find.byKey(const Key('look_hair')));
    await frames();
    await tester.ensureVisible(find.byKey(const Key('look_underwear')));
    await frames();
    await tester.tap(find.byKey(const Key('look_underwear')));
    await frames();
    final bottom = find.byKey(const Key('underwear_bottom'));
    await tester.ensureVisible(bottom);
    await frames();
    await tester.tap(bottom);
    await frames();
    await tester.tap(find.byKey(const Key('underwear_bottom_boxers')).last);
    await frames();
    await tester.tap(find.byKey(const Key('underwearColour_navy')));
    await frames();
    final shown = find.byKey(const Key('underwearShown'));
    await tester.ensureVisible(shown);
    await frames();
    await tester.tap(shown);
    await frames();
    final worn = jsonDecode(engine.run(stepJson: '{"type": "avatar.get"}'));
    expect(worn['underwear']['bottom'], 'boxers');
    expect(worn['underwear']['colour'], 'navy');
    expect(worn['underwear']['shown'], false);

    // And the shoes: a colour, then a kind by its picture.
    await tester.ensureVisible(find.byKey(const Key('look_underwear')));
    await frames();
    await tester.tap(find.byKey(const Key('look_underwear')));
    await frames();
    await tester.ensureVisible(find.byKey(const Key('look_shoes')));
    await frames();
    await tester.tap(find.byKey(const Key('look_shoes')));
    await frames();
    final navy = find.byKey(const Key('shoeColour_navy'));
    await tester.ensureVisible(navy);
    await frames();
    await tester.tap(navy);
    await frames();
    final trainers = find.byKey(const Key('shoes_trainers'));
    await tester.ensureVisible(trainers);
    await frames();
    await tester.tap(trainers);
    await frames();
    final shod = jsonDecode(engine.run(stepJson: '{"type": "avatar.get"}'));
    expect(shod['shoes'], {'style': 'trainers', 'colour': 'navy'});

    // A cup chosen types the underbust under the bust when applied; Apply
    // then goes.
    await tester.tap(find.byKey(const ValueKey('tab_size')));
    await frames();
    final cup = find.byWidgetPredicate(
      (w) =>
          w.key is ValueKey<String> &&
          (w.key! as ValueKey<String>).value.startsWith('bodyCup_'),
    );
    await tester.ensureVisible(cup);
    await frames();
    await tester.tap(cup);
    await frames();
    await tester.tap(find.text('C').last);
    await frames();
    final apply = find.byKey(const Key('bodyApply'));
    await tester.tap(apply);
    await idle();
    expect(apply, findsNothing);
    final got = jsonDecode(
      engine.run(stepJson: '{"type": "avatar.get"}'),
    ) as Map<String, dynamic>;
    final under = (got['measures'] as List)
        .cast<Map<String, dynamic>>()
        .firstWhere((m) => m['name'] == 'underbust');
    final bust = (got['body']['bust_cm'] as num).toDouble();
    expect(under['estimated'], isFalse);
    expect((under['cm'] as num).toDouble(), closeTo(bust - 17, 0.01));
  });
}
