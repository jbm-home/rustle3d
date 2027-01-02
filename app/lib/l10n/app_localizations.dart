import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_es.dart';
import 'app_localizations_fr.dart';
import 'app_localizations_it.dart';
import 'app_localizations_zh.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of L
/// returned by `L.of(context)`.
///
/// Applications need to include `L.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: L.localizationsDelegates,
///   supportedLocales: L.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the L.supportedLocales
/// property.
abstract class L {
  L(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static L of(BuildContext context) {
    return Localizations.of<L>(context, L)!;
  }

  static const LocalizationsDelegate<L> delegate = _LDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegates.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        ...GlobalMaterialLocalizations.delegates,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('es'),
    Locale('fr'),
    Locale('it'),
    Locale('zh'),
  ];

  /// No description provided for @languageTooltip.
  ///
  /// In en, this message translates to:
  /// **'Language'**
  String get languageTooltip;

  /// No description provided for @themeLight.
  ///
  /// In en, this message translates to:
  /// **'Light theme'**
  String get themeLight;

  /// No description provided for @themeDark.
  ///
  /// In en, this message translates to:
  /// **'Dark theme'**
  String get themeDark;

  /// No description provided for @cancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get cancel;

  /// No description provided for @create.
  ///
  /// In en, this message translates to:
  /// **'Create'**
  String get create;

  /// No description provided for @save.
  ///
  /// In en, this message translates to:
  /// **'Save'**
  String get save;

  /// No description provided for @apply.
  ///
  /// In en, this message translates to:
  /// **'Apply'**
  String get apply;

  /// No description provided for @delete.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get delete;

  /// No description provided for @next.
  ///
  /// In en, this message translates to:
  /// **'Next'**
  String get next;

  /// No description provided for @skip.
  ///
  /// In en, this message translates to:
  /// **'Skip'**
  String get skip;

  /// No description provided for @start.
  ///
  /// In en, this message translates to:
  /// **'Start'**
  String get start;

  /// No description provided for @gotIt.
  ///
  /// In en, this message translates to:
  /// **'Got it'**
  String get gotIt;

  /// No description provided for @cm.
  ///
  /// In en, this message translates to:
  /// **'cm'**
  String get cm;

  /// No description provided for @keyCtrl.
  ///
  /// In en, this message translates to:
  /// **'Ctrl'**
  String get keyCtrl;

  /// No description provided for @keyAlt.
  ///
  /// In en, this message translates to:
  /// **'Alt'**
  String get keyAlt;

  /// No description provided for @keyShift.
  ///
  /// In en, this message translates to:
  /// **'Shift'**
  String get keyShift;

  /// No description provided for @keyDelete.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get keyDelete;

  /// No description provided for @startTitle.
  ///
  /// In en, this message translates to:
  /// **'What will you make?'**
  String get startTitle;

  /// No description provided for @templateTShirt.
  ///
  /// In en, this message translates to:
  /// **'T-shirt'**
  String get templateTShirt;

  /// No description provided for @templateTShirtBlurb.
  ///
  /// In en, this message translates to:
  /// **'Front, back and short sleeves, in jersey.'**
  String get templateTShirtBlurb;

  /// No description provided for @templateShirt.
  ///
  /// In en, this message translates to:
  /// **'Shirt'**
  String get templateShirt;

  /// No description provided for @templateShirtBlurb.
  ///
  /// In en, this message translates to:
  /// **'Long sleeves with cuffs and a stand collar.'**
  String get templateShirtBlurb;

  /// No description provided for @templateTrousers.
  ///
  /// In en, this message translates to:
  /// **'Trousers'**
  String get templateTrousers;

  /// No description provided for @templateTrousersBlurb.
  ///
  /// In en, this message translates to:
  /// **'Straight legs from the waist to the ankle.'**
  String get templateTrousersBlurb;

  /// No description provided for @templateHoodie.
  ///
  /// In en, this message translates to:
  /// **'Hoodie'**
  String get templateHoodie;

  /// No description provided for @templateHoodieBlurb.
  ///
  /// In en, this message translates to:
  /// **'Jersey, long sleeves, a hood, gathered at the wrists and the hem.'**
  String get templateHoodieBlurb;

  /// No description provided for @templateJoggers.
  ///
  /// In en, this message translates to:
  /// **'Joggers'**
  String get templateJoggers;

  /// No description provided for @templateJoggersBlurb.
  ///
  /// In en, this message translates to:
  /// **'Jersey, pulled on: an elastic waist and elastic ankles.'**
  String get templateJoggersBlurb;

  /// No description provided for @templateLeggings.
  ///
  /// In en, this message translates to:
  /// **'Leggings'**
  String get templateLeggings;

  /// No description provided for @templateLeggingsBlurb.
  ///
  /// In en, this message translates to:
  /// **'Jersey, cut close: they stretch over the legs, down to the ankles.'**
  String get templateLeggingsBlurb;

  /// No description provided for @templateDress.
  ///
  /// In en, this message translates to:
  /// **'Dress'**
  String get templateDress;

  /// No description provided for @templateDressBlurb.
  ///
  /// In en, this message translates to:
  /// **'Sleeveless, gently shaped, knee length.'**
  String get templateDressBlurb;

  /// No description provided for @templateBustier.
  ///
  /// In en, this message translates to:
  /// **'Bustier'**
  String get templateBustier;

  /// No description provided for @templateBustierBlurb.
  ///
  /// In en, this message translates to:
  /// **'Strapless, boned, princess seams or bust darts, zipped behind.'**
  String get templateBustierBlurb;

  /// No description provided for @templateHoopSkirt.
  ///
  /// In en, this message translates to:
  /// **'Hoop skirt'**
  String get templateHoopSkirt;

  /// No description provided for @templateHoopSkirtBlurb.
  ///
  /// In en, this message translates to:
  /// **'A light cone held open by steel hoops, worn under a wide skirt.'**
  String get templateHoopSkirtBlurb;

  /// No description provided for @templatePetticoat.
  ///
  /// In en, this message translates to:
  /// **'Petticoat'**
  String get templatePetticoat;

  /// No description provided for @templatePetticoatBlurb.
  ///
  /// In en, this message translates to:
  /// **'A yoke and tiers of gathered stiff net, worn under a skirt to hold it open.'**
  String get templatePetticoatBlurb;

  /// No description provided for @templateStraightSkirt.
  ///
  /// In en, this message translates to:
  /// **'Straight skirt'**
  String get templateStraightSkirt;

  /// No description provided for @templateStraightSkirtBlurb.
  ///
  /// In en, this message translates to:
  /// **'Close-fitting over the hips, from the waist to the knee.'**
  String get templateStraightSkirtBlurb;

  /// No description provided for @templateALineSkirt.
  ///
  /// In en, this message translates to:
  /// **'A-line skirt'**
  String get templateALineSkirt;

  /// No description provided for @templateALineSkirtBlurb.
  ///
  /// In en, this message translates to:
  /// **'Flares gently from the hips to the hem.'**
  String get templateALineSkirtBlurb;

  /// No description provided for @templateCircleSkirt.
  ///
  /// In en, this message translates to:
  /// **'Circle skirt'**
  String get templateCircleSkirt;

  /// No description provided for @templateCircleSkirtBlurb.
  ///
  /// In en, this message translates to:
  /// **'Two half circles on a waistband: it falls in folds.'**
  String get templateCircleSkirtBlurb;

  /// No description provided for @templateToteBag.
  ///
  /// In en, this message translates to:
  /// **'Tote bag'**
  String get templateToteBag;

  /// No description provided for @templateToteBagBlurb.
  ///
  /// In en, this message translates to:
  /// **'Two pieces and four seams: the easiest start.'**
  String get templateToteBagBlurb;

  /// No description provided for @sectionNew.
  ///
  /// In en, this message translates to:
  /// **'New'**
  String get sectionNew;

  /// No description provided for @openFromDisk.
  ///
  /// In en, this message translates to:
  /// **'Open…'**
  String get openFromDisk;

  /// No description provided for @open.
  ///
  /// In en, this message translates to:
  /// **'Open'**
  String get open;

  /// No description provided for @allProjectsCount.
  ///
  /// In en, this message translates to:
  /// **'All projects ({count})'**
  String allProjectsCount(int count);

  /// No description provided for @projectsFolder.
  ///
  /// In en, this message translates to:
  /// **'Projects folder'**
  String get projectsFolder;

  /// No description provided for @importProject.
  ///
  /// In en, this message translates to:
  /// **'Import project…'**
  String get importProject;

  /// No description provided for @importProjectTip.
  ///
  /// In en, this message translates to:
  /// **'Add a project someone sent you as a Rustle3D project file (.r3dz)'**
  String get importProjectTip;

  /// No description provided for @projectFiles.
  ///
  /// In en, this message translates to:
  /// **'Rustle3D projects (.r3dz)'**
  String get projectFiles;

  /// No description provided for @projectOptions.
  ///
  /// In en, this message translates to:
  /// **'Project options'**
  String get projectOptions;

  /// No description provided for @renameProject.
  ///
  /// In en, this message translates to:
  /// **'Rename…'**
  String get renameProject;

  /// No description provided for @exportProject.
  ///
  /// In en, this message translates to:
  /// **'Export as .r3dz…'**
  String get exportProject;

  /// No description provided for @deleteProject.
  ///
  /// In en, this message translates to:
  /// **'Delete…'**
  String get deleteProject;

  /// No description provided for @renameProjectTitle.
  ///
  /// In en, this message translates to:
  /// **'Rename the project'**
  String get renameProjectTitle;

  /// No description provided for @rename.
  ///
  /// In en, this message translates to:
  /// **'Rename'**
  String get rename;

  /// No description provided for @deleteProjectTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete “{name}”?'**
  String deleteProjectTitle(String name);

  /// No description provided for @deleteProjectBody.
  ///
  /// In en, this message translates to:
  /// **'The project folder and everything in it (pattern, body, exports) will be deleted from this computer. This cannot be undone.'**
  String get deleteProjectBody;

  /// No description provided for @deleteProjectConfirm.
  ///
  /// In en, this message translates to:
  /// **'I understand that this project will be deleted for good'**
  String get deleteProjectConfirm;

  /// No description provided for @projectDeleted.
  ///
  /// In en, this message translates to:
  /// **'Deleted “{name}”.'**
  String projectDeleted(String name);

  /// No description provided for @projectExported.
  ///
  /// In en, this message translates to:
  /// **'Exported “{name}” to {file}.'**
  String projectExported(String name, String file);

  /// No description provided for @appVersion.
  ///
  /// In en, this message translates to:
  /// **'Version {version}'**
  String appVersion(String version);

  /// No description provided for @updatesLink.
  ///
  /// In en, this message translates to:
  /// **'Updates and news on app.rustle3d.com'**
  String get updatesLink;

  /// No description provided for @supportLink.
  ///
  /// In en, this message translates to:
  /// **'Support Rustle3D'**
  String get supportLink;

  /// No description provided for @supportTitle.
  ///
  /// In en, this message translates to:
  /// **'Rustle3D is free and open source'**
  String get supportTitle;

  /// No description provided for @supportText.
  ///
  /// In en, this message translates to:
  /// **'If it is useful to you, a donation helps cover its costs: hosting, test hardware and development time. Everything stays free either way.'**
  String get supportText;

  /// No description provided for @supportDonate.
  ///
  /// In en, this message translates to:
  /// **'Donate'**
  String get supportDonate;

  /// No description provided for @supportLater.
  ///
  /// In en, this message translates to:
  /// **'Not now'**
  String get supportLater;

  /// No description provided for @supportTurnOff.
  ///
  /// In en, this message translates to:
  /// **'Don’t show again'**
  String get supportTurnOff;

  /// No description provided for @updateTitle.
  ///
  /// In en, this message translates to:
  /// **'Rustle3D {version} is available'**
  String updateTitle(String version);

  /// No description provided for @updateText.
  ///
  /// In en, this message translates to:
  /// **'Download it from app.rustle3d.com and install it over this version: your projects are kept.'**
  String get updateText;

  /// No description provided for @updateDownload.
  ///
  /// In en, this message translates to:
  /// **'Download'**
  String get updateDownload;

  /// No description provided for @updateSkip.
  ///
  /// In en, this message translates to:
  /// **'Skip this version'**
  String get updateSkip;

  /// No description provided for @updatesTitle.
  ///
  /// In en, this message translates to:
  /// **'Updates'**
  String get updatesTitle;

  /// No description provided for @updateAuto.
  ///
  /// In en, this message translates to:
  /// **'Check for updates once a day'**
  String get updateAuto;

  /// No description provided for @updateAutoHint.
  ///
  /// In en, this message translates to:
  /// **'The app asks app.rustle3d.com for the latest version number, sending only its own version and system. It never downloads or installs anything by itself.'**
  String get updateAutoHint;

  /// No description provided for @updateCheckNow.
  ///
  /// In en, this message translates to:
  /// **'Check now'**
  String get updateCheckNow;

  /// No description provided for @updateLatest.
  ///
  /// In en, this message translates to:
  /// **'You have the latest version.'**
  String get updateLatest;

  /// No description provided for @updateFailed.
  ///
  /// In en, this message translates to:
  /// **'app.rustle3d.com could not be reached. Check your connection and try again.'**
  String get updateFailed;

  /// No description provided for @updateCheck.
  ///
  /// In en, this message translates to:
  /// **'Check for updates'**
  String get updateCheck;

  /// No description provided for @cannotOpen.
  ///
  /// In en, this message translates to:
  /// **'Could not open {target}.'**
  String cannotOpen(String target);

  /// No description provided for @blankProject.
  ///
  /// In en, this message translates to:
  /// **'Blank project'**
  String get blankProject;

  /// No description provided for @blankProjectBlurb.
  ///
  /// In en, this message translates to:
  /// **'Draw your own pieces.'**
  String get blankProjectBlurb;

  /// No description provided for @untitled.
  ///
  /// In en, this message translates to:
  /// **'Untitled'**
  String get untitled;

  /// No description provided for @recent.
  ///
  /// In en, this message translates to:
  /// **'Recent'**
  String get recent;

  /// No description provided for @recentEmpty.
  ///
  /// In en, this message translates to:
  /// **'Your projects will appear here. They are saved as you work, in Documents › Rustle3D.'**
  String get recentEmpty;

  /// No description provided for @agoJustNow.
  ///
  /// In en, this message translates to:
  /// **'just now'**
  String get agoJustNow;

  /// No description provided for @agoMinutes.
  ///
  /// In en, this message translates to:
  /// **'{count} min ago'**
  String agoMinutes(int count);

  /// No description provided for @agoHours.
  ///
  /// In en, this message translates to:
  /// **'{count} h ago'**
  String agoHours(int count);

  /// No description provided for @agoYesterday.
  ///
  /// In en, this message translates to:
  /// **'yesterday'**
  String get agoYesterday;

  /// No description provided for @agoDays.
  ///
  /// In en, this message translates to:
  /// **'{count} days ago'**
  String agoDays(int count);

  /// No description provided for @newGarmentTitle.
  ///
  /// In en, this message translates to:
  /// **'New: {garment}'**
  String newGarmentTitle(String garment);

  /// No description provided for @fieldName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get fieldName;

  /// No description provided for @fieldBody.
  ///
  /// In en, this message translates to:
  /// **'Body'**
  String get fieldBody;

  /// No description provided for @sizeMustBeNumber.
  ///
  /// In en, this message translates to:
  /// **'{size} must be a number of {unit}.'**
  String sizeMustBeNumber(String size, String unit);

  /// No description provided for @sizeMustBePositive.
  ///
  /// In en, this message translates to:
  /// **'{size} must be a positive number of {unit}.'**
  String sizeMustBePositive(String size, String unit);

  /// No description provided for @sizeChest.
  ///
  /// In en, this message translates to:
  /// **'Chest'**
  String get sizeChest;

  /// No description provided for @sizeChestHint.
  ///
  /// In en, this message translates to:
  /// **'Around the fullest part of the chest'**
  String get sizeChestHint;

  /// No description provided for @sizeWaist.
  ///
  /// In en, this message translates to:
  /// **'Waist'**
  String get sizeWaist;

  /// No description provided for @sizeWaistHint.
  ///
  /// In en, this message translates to:
  /// **'Around the narrowest part'**
  String get sizeWaistHint;

  /// No description provided for @sizeHips.
  ///
  /// In en, this message translates to:
  /// **'Hips'**
  String get sizeHips;

  /// No description provided for @sizeHipsHint.
  ///
  /// In en, this message translates to:
  /// **'Around the fullest part'**
  String get sizeHipsHint;

  /// No description provided for @sizeLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get sizeLength;

  /// No description provided for @sizeLengthHint.
  ///
  /// In en, this message translates to:
  /// **'Neck to hem for tops, waist to hem for skirts and a bustier, height of a bag'**
  String get sizeLengthHint;

  /// No description provided for @sizeSleeve.
  ///
  /// In en, this message translates to:
  /// **'Sleeve'**
  String get sizeSleeve;

  /// No description provided for @sizeSleeveHint.
  ///
  /// In en, this message translates to:
  /// **'From the top of the shoulder'**
  String get sizeSleeveHint;

  /// No description provided for @sizeWidth.
  ///
  /// In en, this message translates to:
  /// **'Width'**
  String get sizeWidth;

  /// No description provided for @sizeWidthHint.
  ///
  /// In en, this message translates to:
  /// **'Across the bag'**
  String get sizeWidthHint;

  /// No description provided for @sizeEase.
  ///
  /// In en, this message translates to:
  /// **'Ease'**
  String get sizeEase;

  /// No description provided for @sizeEaseHint.
  ///
  /// In en, this message translates to:
  /// **'Room added to the body; below 0, cut smaller than the body to stretch over it'**
  String get sizeEaseHint;

  /// No description provided for @sizeGirth.
  ///
  /// In en, this message translates to:
  /// **'Girth'**
  String get sizeGirth;

  /// No description provided for @sizeGirthHint.
  ///
  /// In en, this message translates to:
  /// **'Around the neck, or the head with its hair, where it is worn'**
  String get sizeGirthHint;

  /// No description provided for @sizeHem.
  ///
  /// In en, this message translates to:
  /// **'Hem'**
  String get sizeHem;

  /// No description provided for @sizeHemHint.
  ///
  /// In en, this message translates to:
  /// **'Its width across, from side to side'**
  String get sizeHemHint;

  /// No description provided for @libraryAddPattern.
  ///
  /// In en, this message translates to:
  /// **'Add to the project'**
  String get libraryAddPattern;

  /// No description provided for @neckline.
  ///
  /// In en, this message translates to:
  /// **'Neckline'**
  String get neckline;

  /// No description provided for @neckRound.
  ///
  /// In en, this message translates to:
  /// **'Round'**
  String get neckRound;

  /// No description provided for @neckV.
  ///
  /// In en, this message translates to:
  /// **'V'**
  String get neckV;

  /// No description provided for @neckSquare.
  ///
  /// In en, this message translates to:
  /// **'Square'**
  String get neckSquare;

  /// No description provided for @neckSweetheart.
  ///
  /// In en, this message translates to:
  /// **'Sweetheart'**
  String get neckSweetheart;

  /// No description provided for @neckStraight.
  ///
  /// In en, this message translates to:
  /// **'Straight'**
  String get neckStraight;

  /// No description provided for @neckDepth.
  ///
  /// In en, this message translates to:
  /// **'Depth'**
  String get neckDepth;

  /// No description provided for @neckDepthHint.
  ///
  /// In en, this message translates to:
  /// **'From the shoulder seam, beside the neck, straight down to the lowest point'**
  String get neckDepthHint;

  /// No description provided for @errNeckDepth.
  ///
  /// In en, this message translates to:
  /// **'The neckline\'s depth must be between {min} and {max} {unit} on this body.'**
  String errNeckDepth(String min, String max, String unit);

  /// No description provided for @errNoNeckline.
  ///
  /// In en, this message translates to:
  /// **'This template does not have that neckline.'**
  String get errNoNeckline;

  /// No description provided for @shapingPrincess.
  ///
  /// In en, this message translates to:
  /// **'Princess seams'**
  String get shapingPrincess;

  /// No description provided for @shapingDarts.
  ///
  /// In en, this message translates to:
  /// **'Bust darts'**
  String get shapingDarts;

  /// No description provided for @offShoulder.
  ///
  /// In en, this message translates to:
  /// **'Off the shoulder'**
  String get offShoulder;

  /// No description provided for @offShoulderHint.
  ///
  /// In en, this message translates to:
  /// **'Adds a band around the top of each arm'**
  String get offShoulderHint;

  /// No description provided for @errNoBodice.
  ///
  /// In en, this message translates to:
  /// **'Only a bustier can be cut so.'**
  String get errNoBodice;

  /// No description provided for @tiers.
  ///
  /// In en, this message translates to:
  /// **'Tiers'**
  String get tiers;

  /// No description provided for @tiersHint.
  ///
  /// In en, this message translates to:
  /// **'1: a plain skirt. From 2, the skirt’s length is shared between its top and the tiers under it, each gathered onto the one above. Fullness: how much longer each tier is than the one above.'**
  String get tiersHint;

  /// No description provided for @petticoatTiersHint.
  ///
  /// In en, this message translates to:
  /// **'The petticoat hangs 5 cm shorter than the skirt it goes under. Under its yoke, each tier of net is gathered onto the one above. Fullness: how much longer each tier is than the one above; the fuller, the wider the skirt stands.'**
  String get petticoatTiersHint;

  /// No description provided for @errNoTiers.
  ///
  /// In en, this message translates to:
  /// **'Only a straight skirt or an A-line skirt can be cut in tiers.'**
  String get errNoTiers;

  /// No description provided for @errTiersTooShort.
  ///
  /// In en, this message translates to:
  /// **'The tiers would be too short: the top reaches 5 cm under the hips. Choose fewer tiers or a longer skirt.'**
  String get errTiersTooShort;

  /// No description provided for @errNotAStrap.
  ///
  /// In en, this message translates to:
  /// **'This piece is no longer a strap: a strap has four sides and is sewn at its two short ends only.'**
  String get errNotAStrap;

  /// No description provided for @errOnePiece.
  ///
  /// In en, this message translates to:
  /// **'A strap goes from one piece to another piece of the same garment.'**
  String get errOnePiece;

  /// No description provided for @errNoPair.
  ///
  /// In en, this message translates to:
  /// **'This strap has no mirror image to make a pair with.'**
  String get errNoPair;

  /// No description provided for @errNoTape.
  ///
  /// In en, this message translates to:
  /// **'The strap cannot be measured over the body between these two points: there is no body, or it would cross the neck. Choose points further from the middle.'**
  String get errNoTape;

  /// No description provided for @layerTitle.
  ///
  /// In en, this message translates to:
  /// **'Layer'**
  String get layerTitle;

  /// No description provided for @layerHint.
  ///
  /// In en, this message translates to:
  /// **'Where the piece lies from {piece}, which it is sewn to. Under, nearer the body: a facing, a lining. Over: a band, a trim. It drapes on that side by itself, wherever you drew it.'**
  String layerHint(String piece);

  /// No description provided for @layerUnder.
  ///
  /// In en, this message translates to:
  /// **'Under'**
  String get layerUnder;

  /// No description provided for @layerMain.
  ///
  /// In en, this message translates to:
  /// **'Same level'**
  String get layerMain;

  /// No description provided for @layerOver.
  ///
  /// In en, this message translates to:
  /// **'Over'**
  String get layerOver;

  /// No description provided for @barUnderHint.
  ///
  /// In en, this message translates to:
  /// **'Put {piece} under {other}, nearer the body: a facing, a lining.'**
  String barUnderHint(String piece, String other);

  /// No description provided for @barOverHint.
  ///
  /// In en, this message translates to:
  /// **'Put {piece} over {other}: a band, a trim.'**
  String barOverHint(String piece, String other);

  /// No description provided for @barLayerBackHint.
  ///
  /// In en, this message translates to:
  /// **'Put {piece} back on the same level as the other pieces.'**
  String barLayerBackHint(String piece);

  /// No description provided for @errOtherGarment.
  ///
  /// In en, this message translates to:
  /// **'These pieces are not of one garment.'**
  String get errOtherGarment;

  /// No description provided for @errOwnLayer.
  ///
  /// In en, this message translates to:
  /// **'A piece cannot go under or over itself.'**
  String get errOwnLayer;

  /// No description provided for @errTooManyLayers.
  ///
  /// In en, this message translates to:
  /// **'Too many pieces are under or over each other here.'**
  String get errTooManyLayers;

  /// No description provided for @errBetweenButtons.
  ///
  /// In en, this message translates to:
  /// **'This piece would lie between two pieces that button onto each other both ways: which one it goes with is not known. Keep all the buttonholes on one of them.'**
  String get errBetweenButtons;

  /// No description provided for @errSharedLayer.
  ///
  /// In en, this message translates to:
  /// **'Another piece sewn to the same edge is already on that level: put this one under or over it.'**
  String get errSharedLayer;

  /// No description provided for @pieceFront.
  ///
  /// In en, this message translates to:
  /// **'Front'**
  String get pieceFront;

  /// No description provided for @pieceBack.
  ///
  /// In en, this message translates to:
  /// **'Back'**
  String get pieceBack;

  /// No description provided for @pieceBackLeft.
  ///
  /// In en, this message translates to:
  /// **'Back left'**
  String get pieceBackLeft;

  /// No description provided for @pieceBackRight.
  ///
  /// In en, this message translates to:
  /// **'Back right'**
  String get pieceBackRight;

  /// No description provided for @pieceSideFrontLeft.
  ///
  /// In en, this message translates to:
  /// **'Side front left'**
  String get pieceSideFrontLeft;

  /// No description provided for @pieceSideFrontRight.
  ///
  /// In en, this message translates to:
  /// **'Side front right'**
  String get pieceSideFrontRight;

  /// No description provided for @pieceSideBackLeft.
  ///
  /// In en, this message translates to:
  /// **'Side back left'**
  String get pieceSideBackLeft;

  /// No description provided for @pieceSideBackRight.
  ///
  /// In en, this message translates to:
  /// **'Side back right'**
  String get pieceSideBackRight;

  /// No description provided for @pieceBandLeft.
  ///
  /// In en, this message translates to:
  /// **'Band left'**
  String get pieceBandLeft;

  /// No description provided for @pieceBandRight.
  ///
  /// In en, this message translates to:
  /// **'Band right'**
  String get pieceBandRight;

  /// No description provided for @pieceSleeveLeft.
  ///
  /// In en, this message translates to:
  /// **'Sleeve left'**
  String get pieceSleeveLeft;

  /// No description provided for @pieceSleeveRight.
  ///
  /// In en, this message translates to:
  /// **'Sleeve right'**
  String get pieceSleeveRight;

  /// No description provided for @pieceNew.
  ///
  /// In en, this message translates to:
  /// **'Panel {number}'**
  String pieceNew(int number);

  /// No description provided for @pieceMirror.
  ///
  /// In en, this message translates to:
  /// **'{name} (mirror)'**
  String pieceMirror(String name);

  /// No description provided for @body.
  ///
  /// In en, this message translates to:
  /// **'Body'**
  String get body;

  /// No description provided for @bodyPreset.
  ///
  /// In en, this message translates to:
  /// **'Preset'**
  String get bodyPreset;

  /// No description provided for @presetWomen.
  ///
  /// In en, this message translates to:
  /// **'Women {size}'**
  String presetWomen(String size);

  /// No description provided for @presetMen.
  ///
  /// In en, this message translates to:
  /// **'Men {size}'**
  String presetMen(String size);

  /// No description provided for @bodyFeminine.
  ///
  /// In en, this message translates to:
  /// **'Feminine body'**
  String get bodyFeminine;

  /// No description provided for @bodyMasculine.
  ///
  /// In en, this message translates to:
  /// **'Masculine body'**
  String get bodyMasculine;

  /// No description provided for @measHeight.
  ///
  /// In en, this message translates to:
  /// **'Height'**
  String get measHeight;

  /// No description provided for @measBust.
  ///
  /// In en, this message translates to:
  /// **'Bust / chest'**
  String get measBust;

  /// No description provided for @measBetween.
  ///
  /// In en, this message translates to:
  /// **'{measure} must be between {min} and {max} {unit}.'**
  String measBetween(String measure, String min, String max, String unit);

  /// No description provided for @presetName.
  ///
  /// In en, this message translates to:
  /// **'Preset name'**
  String get presetName;

  /// No description provided for @saveAsPreset.
  ///
  /// In en, this message translates to:
  /// **'Save as preset'**
  String get saveAsPreset;

  /// No description provided for @deletePreset.
  ///
  /// In en, this message translates to:
  /// **'Delete preset'**
  String get deletePreset;

  /// No description provided for @fittedBody.
  ///
  /// In en, this message translates to:
  /// **'Fitted body: height {height} · bust {bust} · waist {waist} · hips {hips}'**
  String fittedBody(String height, String bust, String waist, String hips);

  /// No description provided for @bodyMoreHint.
  ///
  /// In en, this message translates to:
  /// **'Estimated from the size until you type your own.'**
  String get bodyMoreHint;

  /// No description provided for @bodyTorso.
  ///
  /// In en, this message translates to:
  /// **'Torso'**
  String get bodyTorso;

  /// No description provided for @bodyArms.
  ///
  /// In en, this message translates to:
  /// **'Arms'**
  String get bodyArms;

  /// No description provided for @bodyLegs.
  ///
  /// In en, this message translates to:
  /// **'Legs'**
  String get bodyLegs;

  /// No description provided for @measEstimated.
  ///
  /// In en, this message translates to:
  /// **'estimated'**
  String get measEstimated;

  /// No description provided for @measReset.
  ///
  /// In en, this message translates to:
  /// **'Back to the estimate'**
  String get measReset;

  /// No description provided for @measNeck.
  ///
  /// In en, this message translates to:
  /// **'Neck'**
  String get measNeck;

  /// No description provided for @measNeckHint.
  ///
  /// In en, this message translates to:
  /// **'Around the base of the neck'**
  String get measNeckHint;

  /// No description provided for @measShoulderWidth.
  ///
  /// In en, this message translates to:
  /// **'Shoulder width'**
  String get measShoulderWidth;

  /// No description provided for @measShoulderWidthHint.
  ///
  /// In en, this message translates to:
  /// **'Straight across the back, shoulder tip to shoulder tip'**
  String get measShoulderWidthHint;

  /// No description provided for @measShoulderLength.
  ///
  /// In en, this message translates to:
  /// **'Shoulder length'**
  String get measShoulderLength;

  /// No description provided for @measShoulderLengthHint.
  ///
  /// In en, this message translates to:
  /// **'From the side of the neck to the shoulder tip'**
  String get measShoulderLengthHint;

  /// No description provided for @measUnderbust.
  ///
  /// In en, this message translates to:
  /// **'Underbust'**
  String get measUnderbust;

  /// No description provided for @measUnderbustHint.
  ///
  /// In en, this message translates to:
  /// **'Around the chest just under the breasts'**
  String get measUnderbustHint;

  /// No description provided for @measBackWaistLength.
  ///
  /// In en, this message translates to:
  /// **'Back waist length'**
  String get measBackWaistLength;

  /// No description provided for @measBackWaistLengthHint.
  ///
  /// In en, this message translates to:
  /// **'From the nape down the spine to the waist'**
  String get measBackWaistLengthHint;

  /// No description provided for @measFrontWaistLength.
  ///
  /// In en, this message translates to:
  /// **'Front waist length'**
  String get measFrontWaistLength;

  /// No description provided for @measFrontWaistLengthHint.
  ///
  /// In en, this message translates to:
  /// **'From the side of the neck over the bust to the waist'**
  String get measFrontWaistLengthHint;

  /// No description provided for @measWaistHeight.
  ///
  /// In en, this message translates to:
  /// **'Waist height'**
  String get measWaistHeight;

  /// No description provided for @measWaistHeightHint.
  ///
  /// In en, this message translates to:
  /// **'From the waist down to the floor'**
  String get measWaistHeightHint;

  /// No description provided for @measHipHeight.
  ///
  /// In en, this message translates to:
  /// **'Hip height'**
  String get measHipHeight;

  /// No description provided for @measHipHeightHint.
  ///
  /// In en, this message translates to:
  /// **'From the fullest part of the hips down to the floor'**
  String get measHipHeightHint;

  /// No description provided for @measCrotchDepth.
  ///
  /// In en, this message translates to:
  /// **'Crotch depth'**
  String get measCrotchDepth;

  /// No description provided for @measCrotchDepthHint.
  ///
  /// In en, this message translates to:
  /// **'From the waist down to the crotch (seated: to the chair)'**
  String get measCrotchDepthHint;

  /// No description provided for @measArmLength.
  ///
  /// In en, this message translates to:
  /// **'Arm length'**
  String get measArmLength;

  /// No description provided for @measArmLengthHint.
  ///
  /// In en, this message translates to:
  /// **'From the shoulder tip over the bent elbow to the wrist bone'**
  String get measArmLengthHint;

  /// No description provided for @measUpperArm.
  ///
  /// In en, this message translates to:
  /// **'Upper arm'**
  String get measUpperArm;

  /// No description provided for @measUpperArmHint.
  ///
  /// In en, this message translates to:
  /// **'Around the upper arm at its fullest'**
  String get measUpperArmHint;

  /// No description provided for @measWrist.
  ///
  /// In en, this message translates to:
  /// **'Wrist'**
  String get measWrist;

  /// No description provided for @measWristHint.
  ///
  /// In en, this message translates to:
  /// **'Around the wrist'**
  String get measWristHint;

  /// No description provided for @measInsideLeg.
  ///
  /// In en, this message translates to:
  /// **'Inside leg'**
  String get measInsideLeg;

  /// No description provided for @measInsideLegHint.
  ///
  /// In en, this message translates to:
  /// **'From the crotch down the inside of the leg to the floor'**
  String get measInsideLegHint;

  /// No description provided for @measThigh.
  ///
  /// In en, this message translates to:
  /// **'Thigh'**
  String get measThigh;

  /// No description provided for @measThighHint.
  ///
  /// In en, this message translates to:
  /// **'Around the thigh at its fullest, just below the crotch'**
  String get measThighHint;

  /// No description provided for @measKnee.
  ///
  /// In en, this message translates to:
  /// **'Knee'**
  String get measKnee;

  /// No description provided for @measKneeHint.
  ///
  /// In en, this message translates to:
  /// **'Around the knee'**
  String get measKneeHint;

  /// No description provided for @measAnkle.
  ///
  /// In en, this message translates to:
  /// **'Ankle'**
  String get measAnkle;

  /// No description provided for @measAnkleHint.
  ///
  /// In en, this message translates to:
  /// **'Just above the ankle bone'**
  String get measAnkleHint;

  /// No description provided for @measAvatarReaches.
  ///
  /// In en, this message translates to:
  /// **'The avatar measures {value}: its body cannot go further.'**
  String measAvatarReaches(String value);

  /// No description provided for @bodyAppearance.
  ///
  /// In en, this message translates to:
  /// **'Appearance'**
  String get bodyAppearance;

  /// No description provided for @bodyAppearanceHint.
  ///
  /// In en, this message translates to:
  /// **'Choose a skin tone to give the body hair, underwear and shoes: the grey dress form has none.'**
  String get bodyAppearanceHint;

  /// No description provided for @bodySkin.
  ///
  /// In en, this message translates to:
  /// **'Skin'**
  String get bodySkin;

  /// No description provided for @skinMannequin.
  ///
  /// In en, this message translates to:
  /// **'Mannequin'**
  String get skinMannequin;

  /// No description provided for @skinLight.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get skinLight;

  /// No description provided for @skinMedium.
  ///
  /// In en, this message translates to:
  /// **'Medium'**
  String get skinMedium;

  /// No description provided for @skinTan.
  ///
  /// In en, this message translates to:
  /// **'Tan'**
  String get skinTan;

  /// No description provided for @skinBrown.
  ///
  /// In en, this message translates to:
  /// **'Brown'**
  String get skinBrown;

  /// No description provided for @skinDark.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get skinDark;

  /// No description provided for @bodyHair.
  ///
  /// In en, this message translates to:
  /// **'Hair'**
  String get bodyHair;

  /// No description provided for @bodyFace.
  ///
  /// In en, this message translates to:
  /// **'Face'**
  String get bodyFace;

  /// No description provided for @faceName.
  ///
  /// In en, this message translates to:
  /// **'Face {n}'**
  String faceName(int n);

  /// No description provided for @hairNone.
  ///
  /// In en, this message translates to:
  /// **'None'**
  String get hairNone;

  /// No description provided for @hairBob.
  ///
  /// In en, this message translates to:
  /// **'Bob {n}'**
  String hairBob(int n);

  /// No description provided for @hairLong.
  ///
  /// In en, this message translates to:
  /// **'Long {n}'**
  String hairLong(int n);

  /// No description provided for @hairShort.
  ///
  /// In en, this message translates to:
  /// **'Short {n}'**
  String hairShort(int n);

  /// No description provided for @hairTied.
  ///
  /// In en, this message translates to:
  /// **'Tied {n}'**
  String hairTied(int n);

  /// No description provided for @hairGroupShort.
  ///
  /// In en, this message translates to:
  /// **'Short'**
  String get hairGroupShort;

  /// No description provided for @hairGroupBob.
  ///
  /// In en, this message translates to:
  /// **'Bob'**
  String get hairGroupBob;

  /// No description provided for @hairGroupLong.
  ///
  /// In en, this message translates to:
  /// **'Long'**
  String get hairGroupLong;

  /// No description provided for @hairGroupTied.
  ///
  /// In en, this message translates to:
  /// **'Tied up'**
  String get hairGroupTied;

  /// No description provided for @hairBlack.
  ///
  /// In en, this message translates to:
  /// **'Black'**
  String get hairBlack;

  /// No description provided for @hairDarkBrown.
  ///
  /// In en, this message translates to:
  /// **'Dark brown'**
  String get hairDarkBrown;

  /// No description provided for @hairBrown.
  ///
  /// In en, this message translates to:
  /// **'Brown'**
  String get hairBrown;

  /// No description provided for @hairAuburn.
  ///
  /// In en, this message translates to:
  /// **'Auburn'**
  String get hairAuburn;

  /// No description provided for @hairBlonde.
  ///
  /// In en, this message translates to:
  /// **'Blonde'**
  String get hairBlonde;

  /// No description provided for @hairGrey.
  ///
  /// In en, this message translates to:
  /// **'Grey'**
  String get hairGrey;

  /// No description provided for @bodyUnderwear.
  ///
  /// In en, this message translates to:
  /// **'Underwear'**
  String get bodyUnderwear;

  /// No description provided for @underwearTop.
  ///
  /// In en, this message translates to:
  /// **'Top'**
  String get underwearTop;

  /// No description provided for @underwearBottom.
  ///
  /// In en, this message translates to:
  /// **'Bottom'**
  String get underwearBottom;

  /// No description provided for @underwearAuto.
  ///
  /// In en, this message translates to:
  /// **'As the body'**
  String get underwearAuto;

  /// No description provided for @underwearNone.
  ///
  /// In en, this message translates to:
  /// **'None'**
  String get underwearNone;

  /// No description provided for @underwearBra.
  ///
  /// In en, this message translates to:
  /// **'Bra'**
  String get underwearBra;

  /// No description provided for @underwearBriefs.
  ///
  /// In en, this message translates to:
  /// **'Briefs'**
  String get underwearBriefs;

  /// No description provided for @underwearBoxers.
  ///
  /// In en, this message translates to:
  /// **'Boxers'**
  String get underwearBoxers;

  /// No description provided for @underwearCharcoal.
  ///
  /// In en, this message translates to:
  /// **'Charcoal'**
  String get underwearCharcoal;

  /// No description provided for @underwearBlack.
  ///
  /// In en, this message translates to:
  /// **'Black'**
  String get underwearBlack;

  /// No description provided for @underwearWhite.
  ///
  /// In en, this message translates to:
  /// **'White'**
  String get underwearWhite;

  /// No description provided for @underwearBeige.
  ///
  /// In en, this message translates to:
  /// **'Beige'**
  String get underwearBeige;

  /// No description provided for @underwearNavy.
  ///
  /// In en, this message translates to:
  /// **'Navy'**
  String get underwearNavy;

  /// No description provided for @underwearRose.
  ///
  /// In en, this message translates to:
  /// **'Rose'**
  String get underwearRose;

  /// No description provided for @underwearShow.
  ///
  /// In en, this message translates to:
  /// **'Show the underwear'**
  String get underwearShow;

  /// No description provided for @underwearHide.
  ///
  /// In en, this message translates to:
  /// **'Hide the underwear'**
  String get underwearHide;

  /// No description provided for @bodyShoes.
  ///
  /// In en, this message translates to:
  /// **'Shoes'**
  String get bodyShoes;

  /// No description provided for @shoesNone.
  ///
  /// In en, this message translates to:
  /// **'Barefoot'**
  String get shoesNone;

  /// No description provided for @shoesTown.
  ///
  /// In en, this message translates to:
  /// **'Town'**
  String get shoesTown;

  /// No description provided for @shoesPlain.
  ///
  /// In en, this message translates to:
  /// **'Plain'**
  String get shoesPlain;

  /// No description provided for @shoesTrainers.
  ///
  /// In en, this message translates to:
  /// **'Trainers'**
  String get shoesTrainers;

  /// No description provided for @shoesBalletFlats.
  ///
  /// In en, this message translates to:
  /// **'Ballet flats'**
  String get shoesBalletFlats;

  /// No description provided for @shoesBowFlats.
  ///
  /// In en, this message translates to:
  /// **'Flats with a bow'**
  String get shoesBowFlats;

  /// No description provided for @shoesAnkleBoots.
  ///
  /// In en, this message translates to:
  /// **'Ankle boots'**
  String get shoesAnkleBoots;

  /// No description provided for @shoesLongToeBoots.
  ///
  /// In en, this message translates to:
  /// **'Long-toe boots'**
  String get shoesLongToeBoots;

  /// No description provided for @shoesBlack.
  ///
  /// In en, this message translates to:
  /// **'Black'**
  String get shoesBlack;

  /// No description provided for @shoesBrown.
  ///
  /// In en, this message translates to:
  /// **'Brown'**
  String get shoesBrown;

  /// No description provided for @shoesTan.
  ///
  /// In en, this message translates to:
  /// **'Tan'**
  String get shoesTan;

  /// No description provided for @shoesWhite.
  ///
  /// In en, this message translates to:
  /// **'White'**
  String get shoesWhite;

  /// No description provided for @shoesNavy.
  ///
  /// In en, this message translates to:
  /// **'Navy'**
  String get shoesNavy;

  /// No description provided for @shoesRed.
  ///
  /// In en, this message translates to:
  /// **'Red'**
  String get shoesRed;

  /// No description provided for @bodyCup.
  ///
  /// In en, this message translates to:
  /// **'Cup'**
  String get bodyCup;

  /// No description provided for @bodyCupHint.
  ///
  /// In en, this message translates to:
  /// **'Bust − underbust: {length}'**
  String bodyCupHint(String length);

  /// No description provided for @allProjects.
  ///
  /// In en, this message translates to:
  /// **'All projects'**
  String get allProjects;

  /// No description provided for @export.
  ///
  /// In en, this message translates to:
  /// **'Export'**
  String get export;

  /// No description provided for @importPattern.
  ///
  /// In en, this message translates to:
  /// **'Import'**
  String get importPattern;

  /// No description provided for @importTip.
  ///
  /// In en, this message translates to:
  /// **'Import a pattern drawn elsewhere (DXF-AAMA, DXF, SVG, PDF, Seamly2D, Valentina or GarmentCode), or a Seamly2D or Valentina measurement file'**
  String get importTip;

  /// No description provided for @importUnsupported.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 kind of drafting step is not supported yet: the pieces using it were left out.} other{{count} kinds of drafting step are not supported yet: the pieces using them were left out.}}'**
  String importUnsupported(int count);

  /// No description provided for @measurementsImported.
  ///
  /// In en, this message translates to:
  /// **'The avatar takes the measurements from the file.'**
  String get measurementsImported;

  /// No description provided for @garmentSource.
  ///
  /// In en, this message translates to:
  /// **'Drafted from {file}'**
  String garmentSource(String file);

  /// No description provided for @garmentRedraft.
  ///
  /// In en, this message translates to:
  /// **'Draft again for the avatar'**
  String get garmentRedraft;

  /// No description provided for @garmentRedraftTip.
  ///
  /// In en, this message translates to:
  /// **'Run the pattern again with the avatar\'s measurements; your changes to the pieces are kept'**
  String get garmentRedraftTip;

  /// No description provided for @busyRedraft.
  ///
  /// In en, this message translates to:
  /// **'Drafting the pattern again'**
  String get busyRedraft;

  /// No description provided for @importFiles.
  ///
  /// In en, this message translates to:
  /// **'Patterns'**
  String get importFiles;

  /// No description provided for @imported.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 piece imported} other{{count} pieces imported}}.'**
  String imported(int count);

  /// No description provided for @importIgnored.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 shape was not part of a piece.} other{{count} shapes were not part of a piece.}}'**
  String importIgnored(int count);

  /// No description provided for @importUnitsTitle.
  ///
  /// In en, this message translates to:
  /// **'What unit was this drawn in?'**
  String get importUnitsTitle;

  /// No description provided for @importUnitsBody.
  ///
  /// In en, this message translates to:
  /// **'The file does not give its scale, so the pieces may be the wrong size. Choose the unit it was drawn in, or keep them as they are.'**
  String get importUnitsBody;

  /// No description provided for @importKeep.
  ///
  /// In en, this message translates to:
  /// **'Keep as is'**
  String get importKeep;

  /// No description provided for @unitMm.
  ///
  /// In en, this message translates to:
  /// **'Millimetres'**
  String get unitMm;

  /// No description provided for @unitCm.
  ///
  /// In en, this message translates to:
  /// **'Centimetres'**
  String get unitCm;

  /// No description provided for @unitIn.
  ///
  /// In en, this message translates to:
  /// **'Inches'**
  String get unitIn;

  /// No description provided for @unitPt.
  ///
  /// In en, this message translates to:
  /// **'Points (1/72 inch)'**
  String get unitPt;

  /// No description provided for @unitPx.
  ///
  /// In en, this message translates to:
  /// **'Pixels (1/96 inch)'**
  String get unitPx;

  /// No description provided for @agents.
  ///
  /// In en, this message translates to:
  /// **'Agents'**
  String get agents;

  /// No description provided for @agentsWaiting.
  ///
  /// In en, this message translates to:
  /// **'Agents: waiting'**
  String get agentsWaiting;

  /// No description provided for @agentConnected.
  ///
  /// In en, this message translates to:
  /// **'Agent connected'**
  String get agentConnected;

  /// No description provided for @agentsTip.
  ///
  /// In en, this message translates to:
  /// **'AI agents: let one edit this project live'**
  String get agentsTip;

  /// No description provided for @allowAgents.
  ///
  /// In en, this message translates to:
  /// **'Allow AI agents'**
  String get allowAgents;

  /// No description provided for @agentsTitle.
  ///
  /// In en, this message translates to:
  /// **'Connect an AI agent'**
  String get agentsTitle;

  /// No description provided for @agentsIntro.
  ///
  /// In en, this message translates to:
  /// **'An AI agent (an assistant that runs tools) can edit this project live: draft pieces, sew, drape, look at the result. It talks to Rustle3D over MCP; the steps below take a minute, once.'**
  String get agentsIntro;

  /// No description provided for @agentsStepAllow.
  ///
  /// In en, this message translates to:
  /// **'Let agents in'**
  String get agentsStepAllow;

  /// No description provided for @agentsStepAdd.
  ///
  /// In en, this message translates to:
  /// **'Add Rustle3D to your agent'**
  String get agentsStepAdd;

  /// No description provided for @agentsAddHint.
  ///
  /// In en, this message translates to:
  /// **'Add this server to your agent\'s MCP servers, then restart the agent. It starts r3d, the command-line tool installed with the app.'**
  String get agentsAddHint;

  /// No description provided for @agentsJsonHint.
  ///
  /// In en, this message translates to:
  /// **'Most desktop assistants read this in their MCP settings file; merge it into the file\'s \"mcpServers\".'**
  String get agentsJsonHint;

  /// No description provided for @agentsExtensionHint.
  ///
  /// In en, this message translates to:
  /// **'An extension file for Claude Desktop and other assistants that install MCP bundles (.mcpb): save it, then open it, or drop it into the assistant\'s Settings > Extensions. It runs r3d from where the app is installed, so it keeps working after an update; if you move the app, save it again.'**
  String get agentsExtensionHint;

  /// No description provided for @agentsSaveExtension.
  ///
  /// In en, this message translates to:
  /// **'Save rustle3d.mcpb…'**
  String get agentsSaveExtension;

  /// No description provided for @agentsExtensionSaved.
  ///
  /// In en, this message translates to:
  /// **'Saved: {path}. Open it to install it in your assistant.'**
  String agentsExtensionSaved(String path);

  /// No description provided for @agentsCopy.
  ///
  /// In en, this message translates to:
  /// **'Copy'**
  String get agentsCopy;

  /// No description provided for @agentsNoR3d.
  ///
  /// In en, this message translates to:
  /// **'r3d was not found next to the app (a build from source?): build it with cargo build -p r3d-cli and put its full path in place of r3d.'**
  String get agentsNoR3d;

  /// No description provided for @agentsStepAsk.
  ///
  /// In en, this message translates to:
  /// **'Ask your agent'**
  String get agentsStepAsk;

  /// No description provided for @agentsAskHint.
  ///
  /// In en, this message translates to:
  /// **'For example: \"Look at my project in Rustle3D and lengthen the sleeves by 3 cm.\" Each change shows here at once and can be undone.'**
  String get agentsAskHint;

  /// No description provided for @agentsStateOff.
  ///
  /// In en, this message translates to:
  /// **'Agents are not allowed'**
  String get agentsStateOff;

  /// No description provided for @agentsStateWaiting.
  ///
  /// In en, this message translates to:
  /// **'Waiting for an agent…'**
  String get agentsStateWaiting;

  /// No description provided for @agentSimulating.
  ///
  /// In en, this message translates to:
  /// **'The agent is simulating the garment'**
  String get agentSimulating;

  /// No description provided for @agentPhoto.
  ///
  /// In en, this message translates to:
  /// **'The agent is taking a photo'**
  String get agentPhoto;

  /// No description provided for @agentVideo.
  ///
  /// In en, this message translates to:
  /// **'The agent is making a video'**
  String get agentVideo;

  /// No description provided for @agentLooking.
  ///
  /// In en, this message translates to:
  /// **'The agent is looking at the garment'**
  String get agentLooking;

  /// No description provided for @agentExporting.
  ///
  /// In en, this message translates to:
  /// **'The agent is exporting'**
  String get agentExporting;

  /// No description provided for @agentWorking.
  ///
  /// In en, this message translates to:
  /// **'The agent is working'**
  String get agentWorking;

  /// No description provided for @disconnectAgent.
  ///
  /// In en, this message translates to:
  /// **'Disconnect the agent'**
  String get disconnectAgent;

  /// No description provided for @exportSvg.
  ///
  /// In en, this message translates to:
  /// **'SVG at 1:1'**
  String get exportSvg;

  /// No description provided for @exportSectionShare.
  ///
  /// In en, this message translates to:
  /// **'SHARE THE PATTERN'**
  String get exportSectionShare;

  /// No description provided for @exportSectionPattern.
  ///
  /// In en, this message translates to:
  /// **'PRINT OR CUT'**
  String get exportSectionPattern;

  /// No description provided for @exportSection3d.
  ///
  /// In en, this message translates to:
  /// **'GARMENT IN 3D'**
  String get exportSection3d;

  /// No description provided for @exportSectionProduction.
  ///
  /// In en, this message translates to:
  /// **'PRODUCTION'**
  String get exportSectionProduction;

  /// No description provided for @exportPatternFile.
  ///
  /// In en, this message translates to:
  /// **'Rustle3D pattern (.r3dp)…'**
  String get exportPatternFile;

  /// No description provided for @exportPatternFileTitle.
  ///
  /// In en, this message translates to:
  /// **'Export as a Rustle3D pattern'**
  String get exportPatternFileTitle;

  /// No description provided for @exportPatternFileGarment.
  ///
  /// In en, this message translates to:
  /// **'Garment'**
  String get exportPatternFileGarment;

  /// No description provided for @exportPdfA4.
  ///
  /// In en, this message translates to:
  /// **'PDF on A4 pages'**
  String get exportPdfA4;

  /// No description provided for @exportPdfSingle.
  ///
  /// In en, this message translates to:
  /// **'PDF on one page'**
  String get exportPdfSingle;

  /// No description provided for @exportDxf.
  ///
  /// In en, this message translates to:
  /// **'DXF-AAMA (pattern software)'**
  String get exportDxf;

  /// No description provided for @exportedWithoutView.
  ///
  /// In en, this message translates to:
  /// **'Exported {file}, without the 3D view: start the simulation first to include it.'**
  String exportedWithoutView(String file);

  /// No description provided for @exported.
  ///
  /// In en, this message translates to:
  /// **'Exported {file}.'**
  String exported(String file);

  /// No description provided for @learn.
  ///
  /// In en, this message translates to:
  /// **'Learn'**
  String get learn;

  /// No description provided for @undoTip.
  ///
  /// In en, this message translates to:
  /// **'Undo  ⌘Z'**
  String get undoTip;

  /// No description provided for @redoTip.
  ///
  /// In en, this message translates to:
  /// **'Redo  ⇧⌘Z'**
  String get redoTip;

  /// No description provided for @tourPatternTitle.
  ///
  /// In en, this message translates to:
  /// **'Your pattern'**
  String get tourPatternTitle;

  /// No description provided for @tourPatternText.
  ///
  /// In en, this message translates to:
  /// **'The flat pieces, full size. Drag a corner or an edge to reshape them; **R** adds a piece.'**
  String get tourPatternText;

  /// No description provided for @tourGarmentTitle.
  ///
  /// In en, this message translates to:
  /// **'The garment on the body'**
  String get tourGarmentTitle;

  /// No description provided for @tourGarmentText.
  ///
  /// In en, this message translates to:
  /// **'**Simulate** drapes it. Drag to turn around; **⇧-drag** a hem or a seam to change the pattern from here.'**
  String get tourGarmentText;

  /// No description provided for @tourHelpTitle.
  ///
  /// In en, this message translates to:
  /// **'Help is always here'**
  String get tourHelpTitle;

  /// No description provided for @tourHelpText.
  ///
  /// In en, this message translates to:
  /// **'**Learn** has short how-tos and shows where things are. The body, the garments and their settings are in the panel on the right. **⌘Z** undoes anything.'**
  String get tourHelpText;

  /// No description provided for @toolSelect.
  ///
  /// In en, this message translates to:
  /// **'Select'**
  String get toolSelect;

  /// No description provided for @toolSelectHint.
  ///
  /// In en, this message translates to:
  /// **'Click a piece; drag it to move it, its frame\'s corners to scale it, the round handle above it to turn it (⇧: 15° steps, or scale both ways at once); drag a corner or an edge to reshape it'**
  String get toolSelectHint;

  /// No description provided for @toolRectangle.
  ///
  /// In en, this message translates to:
  /// **'Rectangle'**
  String get toolRectangle;

  /// No description provided for @toolRectangleHint.
  ///
  /// In en, this message translates to:
  /// **'Add a rectangular piece'**
  String get toolRectangleHint;

  /// No description provided for @toolLine.
  ///
  /// In en, this message translates to:
  /// **'Line'**
  String get toolLine;

  /// No description provided for @toolLineHint.
  ///
  /// In en, this message translates to:
  /// **'Draw a piece with straight edges: click the corners, drag from the last one for an arc'**
  String get toolLineHint;

  /// No description provided for @toolCurve.
  ///
  /// In en, this message translates to:
  /// **'Curve'**
  String get toolCurve;

  /// No description provided for @toolCurveHint.
  ///
  /// In en, this message translates to:
  /// **'Draw a piece: click for a corner, drag for a smooth point'**
  String get toolCurveHint;

  /// No description provided for @toolEditCurve.
  ///
  /// In en, this message translates to:
  /// **'Edit curves'**
  String get toolEditCurve;

  /// No description provided for @toolEditCurveHint.
  ///
  /// In en, this message translates to:
  /// **'Bend an edge, straighten it, or add a point on it'**
  String get toolEditCurveHint;

  /// No description provided for @toolBend.
  ///
  /// In en, this message translates to:
  /// **'Bend'**
  String get toolBend;

  /// No description provided for @toolBendHint.
  ///
  /// In en, this message translates to:
  /// **'Click an edge, then drag its handles to bend it'**
  String get toolBendHint;

  /// No description provided for @toolStraighten.
  ///
  /// In en, this message translates to:
  /// **'Straighten'**
  String get toolStraighten;

  /// No description provided for @toolStraightenHint.
  ///
  /// In en, this message translates to:
  /// **'Click a curved edge to make it straight'**
  String get toolStraightenHint;

  /// No description provided for @toolAddPoint.
  ///
  /// In en, this message translates to:
  /// **'Add point'**
  String get toolAddPoint;

  /// No description provided for @toolAddPointHint.
  ///
  /// In en, this message translates to:
  /// **'Click an edge where the new point goes'**
  String get toolAddPointHint;

  /// No description provided for @toolCut.
  ///
  /// In en, this message translates to:
  /// **'Cut'**
  String get toolCut;

  /// No description provided for @toolCutHint.
  ///
  /// In en, this message translates to:
  /// **'Draw a line across a piece: it becomes two pieces sewn together'**
  String get toolCutHint;

  /// No description provided for @toolDraw.
  ///
  /// In en, this message translates to:
  /// **'Draw'**
  String get toolDraw;

  /// No description provided for @toolDrawHint.
  ///
  /// In en, this message translates to:
  /// **'Drag across a piece, on the pattern or on the 3D garment: the line goes on the pattern'**
  String get toolDrawHint;

  /// No description provided for @toolNotch.
  ///
  /// In en, this message translates to:
  /// **'Notch'**
  String get toolNotch;

  /// No description provided for @toolNotchHint.
  ///
  /// In en, this message translates to:
  /// **'Click an edge where the notch goes'**
  String get toolNotchHint;

  /// No description provided for @toolSew.
  ///
  /// In en, this message translates to:
  /// **'Sew'**
  String get toolSew;

  /// No description provided for @toolSewHint.
  ///
  /// In en, this message translates to:
  /// **'Click two edges or lines on the pattern; drag along one to sew part of it'**
  String get toolSewHint;

  /// No description provided for @viewPattern.
  ///
  /// In en, this message translates to:
  /// **'Pattern'**
  String get viewPattern;

  /// No description provided for @view3d.
  ///
  /// In en, this message translates to:
  /// **'3D'**
  String get view3d;

  /// No description provided for @hintLine.
  ///
  /// In en, this message translates to:
  /// **'Line: click the corners, drag from the last for an arc · Tab: exact length · Backspace: undo a point · first point or Enter: close'**
  String get hintLine;

  /// No description provided for @hintCurve.
  ///
  /// In en, this message translates to:
  /// **'Curve: click for a corner, drag for a smooth point · Tab: exact length · Backspace: undo a point · first point or Enter: close'**
  String get hintCurve;

  /// No description provided for @snapClose.
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get snapClose;

  /// No description provided for @nextPointLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get nextPointLength;

  /// No description provided for @nextPointAngle.
  ///
  /// In en, this message translates to:
  /// **'Angle'**
  String get nextPointAngle;

  /// No description provided for @hintBend.
  ///
  /// In en, this message translates to:
  /// **'Bend: click an edge, then drag its handles · V to stop'**
  String get hintBend;

  /// No description provided for @hintStraighten.
  ///
  /// In en, this message translates to:
  /// **'Straighten: click a curved edge · V to stop'**
  String get hintStraighten;

  /// No description provided for @hintAddPoint.
  ///
  /// In en, this message translates to:
  /// **'Add point: click an edge where the point goes · V to stop'**
  String get hintAddPoint;

  /// No description provided for @hintCut.
  ///
  /// In en, this message translates to:
  /// **'Cut: click across a piece, drag for a curve, from outside to outside; Enter cuts · Esc cancels · V to stop'**
  String get hintCut;

  /// No description provided for @hintNotch.
  ///
  /// In en, this message translates to:
  /// **'Notch: click an edge where the notch goes · V to stop'**
  String get hintNotch;

  /// No description provided for @toastPieceAdded.
  ///
  /// In en, this message translates to:
  /// **'Piece added.'**
  String get toastPieceAdded;

  /// No description provided for @toastNotchAdded.
  ///
  /// In en, this message translates to:
  /// **'Notch added.'**
  String get toastNotchAdded;

  /// No description provided for @toastCut.
  ///
  /// In en, this message translates to:
  /// **'Cut into two pieces, sewn together.'**
  String get toastCut;

  /// No description provided for @toastCutOpen.
  ///
  /// In en, this message translates to:
  /// **'Cut into two pieces, left open.'**
  String get toastCutOpen;

  /// No description provided for @sewCut.
  ///
  /// In en, this message translates to:
  /// **'Sew the cut'**
  String get sewCut;

  /// No description provided for @sewCutTip.
  ///
  /// In en, this message translates to:
  /// **'Sew the two pieces back together along the cut; unticked, the cut is left open (a slit, an opening)'**
  String get sewCutTip;

  /// No description provided for @toastPointAdded.
  ///
  /// In en, this message translates to:
  /// **'Point added.'**
  String get toastPointAdded;

  /// No description provided for @distance.
  ///
  /// In en, this message translates to:
  /// **'Distance'**
  String get distance;

  /// No description provided for @pointPicked.
  ///
  /// In en, this message translates to:
  /// **'Corner picked. ⌘-click another corner to measure the distance between them.'**
  String get pointPicked;

  /// No description provided for @pointsPicked.
  ///
  /// In en, this message translates to:
  /// **'Between the two corners. The second one moves along the line.'**
  String get pointsPicked;

  /// No description provided for @straighten.
  ///
  /// In en, this message translates to:
  /// **'Straighten'**
  String get straighten;

  /// No description provided for @hintSewFirst.
  ///
  /// In en, this message translates to:
  /// **'Sew: click an edge or a line, or drag along it to sew part of it · ⌘-click edges that follow each other to sew them as one side · V to stop'**
  String get hintSewFirst;

  /// No description provided for @hintSewSecond.
  ///
  /// In en, this message translates to:
  /// **'Sew: now the side to sew it to: click it, drag along part of it or ⌘-click several edges · Esc starts again'**
  String get hintSewSecond;

  /// No description provided for @hintSewRun.
  ///
  /// In en, this message translates to:
  /// **'Sew: ⌘-click the next edges, then click the last one or press Enter · Esc starts again'**
  String get hintSewRun;

  /// No description provided for @hintDraw.
  ///
  /// In en, this message translates to:
  /// **'Draw: drag on the 3D garment; the line goes on the pattern · V to stop'**
  String get hintDraw;

  /// No description provided for @hintIdle.
  ///
  /// In en, this message translates to:
  /// **'Pattern: drag a corner or an edge, click an edge for its length · 3D: drag to pull the cloth · ⇧-drag a hem or a seam · ⌘-drag to move a piece · ⌥-click to pin'**
  String get hintIdle;

  /// No description provided for @hintSelection.
  ///
  /// In en, this message translates to:
  /// **'Adjust the selection in the right panel · ⌫ deletes · ⌘Z undoes'**
  String get hintSelection;

  /// No description provided for @statsSim.
  ///
  /// In en, this message translates to:
  /// **'Cloth {points} points · {backend} step {stepMs} ms · {time} s · '**
  String statsSim(int points, String backend, String stepMs, String time);

  /// No description provided for @statsRender.
  ///
  /// In en, this message translates to:
  /// **'Rust render · pattern {boardMs} ms · 3D {garmentMs} ms · {fps} fps'**
  String statsRender(String boardMs, String garmentMs, String fps);

  /// No description provided for @toastSewn.
  ///
  /// In en, this message translates to:
  /// **'Sewn. Flip it in the right panel if it looks twisted.'**
  String get toastSewn;

  /// No description provided for @toastPinned.
  ///
  /// In en, this message translates to:
  /// **'Pinned. Remove it in the project\'s Drape tab.'**
  String get toastPinned;

  /// No description provided for @toastLineAdded.
  ///
  /// In en, this message translates to:
  /// **'Line added to the pattern.'**
  String get toastLineAdded;

  /// No description provided for @deleteTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete “{name}”?'**
  String deleteTitle(String name);

  /// No description provided for @deleteUndo.
  ///
  /// In en, this message translates to:
  /// **'You can undo this with ⌘Z.'**
  String get deleteUndo;

  /// No description provided for @camFront.
  ///
  /// In en, this message translates to:
  /// **'Front'**
  String get camFront;

  /// No description provided for @camSide.
  ///
  /// In en, this message translates to:
  /// **'Side'**
  String get camSide;

  /// No description provided for @camBack.
  ///
  /// In en, this message translates to:
  /// **'Back'**
  String get camBack;

  /// No description provided for @camFrontTip.
  ///
  /// In en, this message translates to:
  /// **'View from the front  1'**
  String get camFrontTip;

  /// No description provided for @camSideTip.
  ///
  /// In en, this message translates to:
  /// **'View from the side  2'**
  String get camSideTip;

  /// No description provided for @camBackTip.
  ///
  /// In en, this message translates to:
  /// **'View from the back  3'**
  String get camBackTip;

  /// No description provided for @camThreeQuarterTip.
  ///
  /// In en, this message translates to:
  /// **'View from the three-quarter angle  4'**
  String get camThreeQuarterTip;

  /// No description provided for @camTop.
  ///
  /// In en, this message translates to:
  /// **'Top'**
  String get camTop;

  /// No description provided for @camTopTip.
  ///
  /// In en, this message translates to:
  /// **'View from above  5'**
  String get camTopTip;

  /// No description provided for @simulate.
  ///
  /// In en, this message translates to:
  /// **'Simulate'**
  String get simulate;

  /// No description provided for @pause.
  ///
  /// In en, this message translates to:
  /// **'Pause'**
  String get pause;

  /// No description provided for @simulateTip.
  ///
  /// In en, this message translates to:
  /// **'Drape the garment  Space'**
  String get simulateTip;

  /// No description provided for @pauseTip.
  ///
  /// In en, this message translates to:
  /// **'Pause  Space'**
  String get pauseTip;

  /// No description provided for @restartTip.
  ///
  /// In en, this message translates to:
  /// **'Start again from the pattern'**
  String get restartTip;

  /// No description provided for @untangleTip.
  ///
  /// In en, this message translates to:
  /// **'Untangle: free cloth caught through itself'**
  String get untangleTip;

  /// No description provided for @fallenPieces.
  ///
  /// In en, this message translates to:
  /// **'Fallen off the body: {pieces}. Check their seams, their size and where they start.'**
  String fallenPieces(String pieces);

  /// No description provided for @pinsFar.
  ///
  /// In en, this message translates to:
  /// **'Pins too far from their cloth, on: {pieces}.'**
  String pinsFar(String pieces);

  /// No description provided for @pinsInBody.
  ///
  /// In en, this message translates to:
  /// **'Pins inside the body, on: {pieces}.'**
  String pinsInBody(String pieces);

  /// No description provided for @pinsApart.
  ///
  /// In en, this message translates to:
  /// **'Pins too far apart for the cloth between them, on: {pieces}.'**
  String pinsApart(String pieces);

  /// No description provided for @pinsPaused.
  ///
  /// In en, this message translates to:
  /// **'The drape is paused: remove these pins, in red in the project’s Drape tab, to go on.'**
  String get pinsPaused;

  /// No description provided for @blewUp.
  ///
  /// In en, this message translates to:
  /// **'The drape blew up at {piece}. Check its pins, its seams and its size, then start again.'**
  String blewUp(String piece);

  /// No description provided for @motionTip.
  ///
  /// In en, this message translates to:
  /// **'Make the avatar move'**
  String get motionTip;

  /// No description provided for @motionStill.
  ///
  /// In en, this message translates to:
  /// **'Stand still'**
  String get motionStill;

  /// No description provided for @motionWalk.
  ///
  /// In en, this message translates to:
  /// **'Walk'**
  String get motionWalk;

  /// No description provided for @motionIdle.
  ///
  /// In en, this message translates to:
  /// **'Stand at ease'**
  String get motionIdle;

  /// No description provided for @motionTurn.
  ///
  /// In en, this message translates to:
  /// **'Turn'**
  String get motionTurn;

  /// No description provided for @motionRaiseArms.
  ///
  /// In en, this message translates to:
  /// **'Raise arms'**
  String get motionRaiseArms;

  /// No description provided for @maximizeViewTip.
  ///
  /// In en, this message translates to:
  /// **'Use the space of both views  M'**
  String get maximizeViewTip;

  /// No description provided for @restoreViewsTip.
  ///
  /// In en, this message translates to:
  /// **'Show both views again  M'**
  String get restoreViewsTip;

  /// No description provided for @frameBodyTip.
  ///
  /// In en, this message translates to:
  /// **'Frame the body again'**
  String get frameBodyTip;

  /// No description provided for @fitBoardTip.
  ///
  /// In en, this message translates to:
  /// **'Show every piece'**
  String get fitBoardTip;

  /// No description provided for @arrangeBoardTip.
  ///
  /// In en, this message translates to:
  /// **'Arrange the pieces'**
  String get arrangeBoardTip;

  /// No description provided for @showSeamNumbersTip.
  ///
  /// In en, this message translates to:
  /// **'Show the seams\' numbers'**
  String get showSeamNumbersTip;

  /// No description provided for @hideSeamNumbersTip.
  ///
  /// In en, this message translates to:
  /// **'Hide the seams\' numbers'**
  String get hideSeamNumbersTip;

  /// No description provided for @garmentFold.
  ///
  /// In en, this message translates to:
  /// **'Fold'**
  String get garmentFold;

  /// No description provided for @garmentUnfold.
  ///
  /// In en, this message translates to:
  /// **'Unfold'**
  String get garmentUnfold;

  /// No description provided for @arrangeSquare.
  ///
  /// In en, this message translates to:
  /// **'In a square'**
  String get arrangeSquare;

  /// No description provided for @arrangeWindow.
  ///
  /// In en, this message translates to:
  /// **'In the window\'s shape'**
  String get arrangeWindow;

  /// No description provided for @arrangeA4Portrait.
  ///
  /// In en, this message translates to:
  /// **'In an A4 page\'s shape, portrait'**
  String get arrangeA4Portrait;

  /// No description provided for @arrangeA4Landscape.
  ///
  /// In en, this message translates to:
  /// **'In an A4 page\'s shape, landscape'**
  String get arrangeA4Landscape;

  /// No description provided for @arrange.
  ///
  /// In en, this message translates to:
  /// **'Arrange around the body'**
  String get arrange;

  /// No description provided for @arrangeHint.
  ///
  /// In en, this message translates to:
  /// **'Places every piece around the body in seam order, at the waist.'**
  String get arrangeHint;

  /// No description provided for @pins.
  ///
  /// In en, this message translates to:
  /// **'Pins'**
  String get pins;

  /// No description provided for @pinsEmpty.
  ///
  /// In en, this message translates to:
  /// **'⌥-click the cloth in 3D to hold it in place.'**
  String get pinsEmpty;

  /// No description provided for @pinsAdd.
  ///
  /// In en, this message translates to:
  /// **'⌥-click the cloth in 3D to add one.'**
  String get pinsAdd;

  /// No description provided for @removePin.
  ///
  /// In en, this message translates to:
  /// **'Remove this pin'**
  String get removePin;

  /// No description provided for @pinFollows.
  ///
  /// In en, this message translates to:
  /// **'Follows the body'**
  String get pinFollows;

  /// No description provided for @pinFollowsHint.
  ///
  /// In en, this message translates to:
  /// **'When the body moves, the pin goes along with the skin under it. Off, it stays where it is.'**
  String get pinFollowsHint;

  /// No description provided for @pinRadius.
  ///
  /// In en, this message translates to:
  /// **'Cloth held around it'**
  String get pinRadius;

  /// No description provided for @piecesSelected.
  ///
  /// In en, this message translates to:
  /// **'{count} pieces selected. Click one piece on the pattern to edit it.'**
  String piecesSelected(int count);

  /// No description provided for @piece.
  ///
  /// In en, this message translates to:
  /// **'Piece'**
  String get piece;

  /// No description provided for @renamePiece.
  ///
  /// In en, this message translates to:
  /// **'Rename the piece (or double-click its name)'**
  String get renamePiece;

  /// No description provided for @renamePieceOk.
  ///
  /// In en, this message translates to:
  /// **'Rename (Enter)'**
  String get renamePieceOk;

  /// No description provided for @mirrorCopy.
  ///
  /// In en, this message translates to:
  /// **'Mirror copy — follows its source'**
  String get mirrorCopy;

  /// No description provided for @unlink.
  ///
  /// In en, this message translates to:
  /// **'Unlink'**
  String get unlink;

  /// No description provided for @area.
  ///
  /// In en, this message translates to:
  /// **'Area'**
  String get area;

  /// No description provided for @perimeter.
  ///
  /// In en, this message translates to:
  /// **'Perimeter'**
  String get perimeter;

  /// No description provided for @seamAllowance.
  ///
  /// In en, this message translates to:
  /// **'Seam allowance'**
  String get seamAllowance;

  /// No description provided for @grainline.
  ///
  /// In en, this message translates to:
  /// **'Grainline'**
  String get grainline;

  /// No description provided for @mirror.
  ///
  /// In en, this message translates to:
  /// **'Mirror'**
  String get mirror;

  /// No description provided for @onTheBody.
  ///
  /// In en, this message translates to:
  /// **'On the body'**
  String get onTheBody;

  /// No description provided for @notSimulated.
  ///
  /// In en, this message translates to:
  /// **'Not simulated yet: place it to see it in 3D.'**
  String get notSimulated;

  /// No description provided for @placeOnBody.
  ///
  /// In en, this message translates to:
  /// **'Place on the body'**
  String get placeOnBody;

  /// No description provided for @aroundBody.
  ///
  /// In en, this message translates to:
  /// **'Body'**
  String get aroundBody;

  /// No description provided for @aroundLeftArm.
  ///
  /// In en, this message translates to:
  /// **'Left arm'**
  String get aroundLeftArm;

  /// No description provided for @aroundRightArm.
  ///
  /// In en, this message translates to:
  /// **'Right arm'**
  String get aroundRightArm;

  /// No description provided for @aroundLeftLeg.
  ///
  /// In en, this message translates to:
  /// **'Left leg'**
  String get aroundLeftLeg;

  /// No description provided for @aroundRightLeg.
  ///
  /// In en, this message translates to:
  /// **'Right leg'**
  String get aroundRightLeg;

  /// No description provided for @aroundNeck.
  ///
  /// In en, this message translates to:
  /// **'Neck'**
  String get aroundNeck;

  /// No description provided for @aroundHead.
  ///
  /// In en, this message translates to:
  /// **'Head'**
  String get aroundHead;

  /// No description provided for @aroundFlat.
  ///
  /// In en, this message translates to:
  /// **'Flat'**
  String get aroundFlat;

  /// No description provided for @aroundAngle.
  ///
  /// In en, this message translates to:
  /// **'Around (0 = front)'**
  String get aroundAngle;

  /// No description provided for @aroundArmAngle.
  ///
  /// In en, this message translates to:
  /// **'Around the arm (0 = outside)'**
  String get aroundArmAngle;

  /// No description provided for @topHeight.
  ///
  /// In en, this message translates to:
  /// **'Top height'**
  String get topHeight;

  /// No description provided for @fabric.
  ///
  /// In en, this message translates to:
  /// **'Fabric'**
  String get fabric;

  /// No description provided for @garmentsHint.
  ///
  /// In en, this message translates to:
  /// **'Worn from the body out: a garment drapes over the ones above it in the list.'**
  String get garmentsHint;

  /// No description provided for @garmentMoveIn.
  ///
  /// In en, this message translates to:
  /// **'Wear it under'**
  String get garmentMoveIn;

  /// No description provided for @garmentMoveOut.
  ///
  /// In en, this message translates to:
  /// **'Wear it over'**
  String get garmentMoveOut;

  /// No description provided for @garmentTakeOut.
  ///
  /// In en, this message translates to:
  /// **'Take it out of the drape'**
  String get garmentTakeOut;

  /// No description provided for @garmentPutBack.
  ///
  /// In en, this message translates to:
  /// **'Put it back in the drape'**
  String get garmentPutBack;

  /// No description provided for @garmentHide3d.
  ///
  /// In en, this message translates to:
  /// **'Hide it in the 3D view'**
  String get garmentHide3d;

  /// No description provided for @garmentShow3d.
  ///
  /// In en, this message translates to:
  /// **'Show it in the 3D view'**
  String get garmentShow3d;

  /// No description provided for @garmentOutOfDrape.
  ///
  /// In en, this message translates to:
  /// **'Out of the drape'**
  String get garmentOutOfDrape;

  /// No description provided for @garmentRemove.
  ///
  /// In en, this message translates to:
  /// **'Delete the garment and its pieces'**
  String get garmentRemove;

  /// No description provided for @addGarment.
  ///
  /// In en, this message translates to:
  /// **'Add a garment'**
  String get addGarment;

  /// No description provided for @garmentNewName.
  ///
  /// In en, this message translates to:
  /// **'Garment {number}'**
  String garmentNewName(int number);

  /// No description provided for @fabricCotton.
  ///
  /// In en, this message translates to:
  /// **'Cotton'**
  String get fabricCotton;

  /// No description provided for @fabricCottonBlurb.
  ///
  /// In en, this message translates to:
  /// **'Crisp and breathable'**
  String get fabricCottonBlurb;

  /// No description provided for @fabricDenim.
  ///
  /// In en, this message translates to:
  /// **'Denim'**
  String get fabricDenim;

  /// No description provided for @fabricDenimBlurb.
  ///
  /// In en, this message translates to:
  /// **'Heavy, holds its shape'**
  String get fabricDenimBlurb;

  /// No description provided for @fabricJersey.
  ///
  /// In en, this message translates to:
  /// **'Jersey'**
  String get fabricJersey;

  /// No description provided for @fabricJerseyBlurb.
  ///
  /// In en, this message translates to:
  /// **'Stretchy knit'**
  String get fabricJerseyBlurb;

  /// No description provided for @fabricSilk.
  ///
  /// In en, this message translates to:
  /// **'Silk'**
  String get fabricSilk;

  /// No description provided for @fabricSilkBlurb.
  ///
  /// In en, this message translates to:
  /// **'Light and fluid'**
  String get fabricSilkBlurb;

  /// No description provided for @fabricWool.
  ///
  /// In en, this message translates to:
  /// **'Wool'**
  String get fabricWool;

  /// No description provided for @fabricWoolBlurb.
  ///
  /// In en, this message translates to:
  /// **'Soft, with body'**
  String get fabricWoolBlurb;

  /// No description provided for @fabricTulle.
  ///
  /// In en, this message translates to:
  /// **'Tulle'**
  String get fabricTulle;

  /// No description provided for @fabricTulleBlurb.
  ///
  /// In en, this message translates to:
  /// **'A light net, seen through'**
  String get fabricTulleBlurb;

  /// No description provided for @fabricStiffNet.
  ///
  /// In en, this message translates to:
  /// **'Stiff net'**
  String get fabricStiffNet;

  /// No description provided for @fabricStiffNetBlurb.
  ///
  /// In en, this message translates to:
  /// **'A coarse net that stands by itself: petticoats'**
  String get fabricStiffNetBlurb;

  /// No description provided for @fabricOrganza.
  ///
  /// In en, this message translates to:
  /// **'Organza'**
  String get fabricOrganza;

  /// No description provided for @fabricOrganzaBlurb.
  ///
  /// In en, this message translates to:
  /// **'Sheer and crisp'**
  String get fabricOrganzaBlurb;

  /// No description provided for @fabricSatin.
  ///
  /// In en, this message translates to:
  /// **'Satin'**
  String get fabricSatin;

  /// No description provided for @fabricSatinBlurb.
  ///
  /// In en, this message translates to:
  /// **'Shiny and fluid, with body'**
  String get fabricSatinBlurb;

  /// No description provided for @fabricTaffeta.
  ///
  /// In en, this message translates to:
  /// **'Taffeta'**
  String get fabricTaffeta;

  /// No description provided for @fabricTaffetaBlurb.
  ///
  /// In en, this message translates to:
  /// **'Crisp, stands in folds'**
  String get fabricTaffetaBlurb;

  /// No description provided for @fabricBrocade.
  ///
  /// In en, this message translates to:
  /// **'Brocade'**
  String get fabricBrocade;

  /// No description provided for @fabricBrocadeBlurb.
  ///
  /// In en, this message translates to:
  /// **'Thick and stiff, for grand pieces'**
  String get fabricBrocadeBlurb;

  /// No description provided for @fabricLinen.
  ///
  /// In en, this message translates to:
  /// **'Linen'**
  String get fabricLinen;

  /// No description provided for @fabricLinenBlurb.
  ///
  /// In en, this message translates to:
  /// **'Dry and crisp, for summer'**
  String get fabricLinenBlurb;

  /// No description provided for @fabricViscose.
  ///
  /// In en, this message translates to:
  /// **'Viscose'**
  String get fabricViscose;

  /// No description provided for @fabricViscoseBlurb.
  ///
  /// In en, this message translates to:
  /// **'Flowing, soft, matte'**
  String get fabricViscoseBlurb;

  /// No description provided for @fabricGabardine.
  ///
  /// In en, this message translates to:
  /// **'Gabardine'**
  String get fabricGabardine;

  /// No description provided for @fabricGabardineBlurb.
  ///
  /// In en, this message translates to:
  /// **'Dense twill, for chinos and jackets'**
  String get fabricGabardineBlurb;

  /// No description provided for @fabricSweatshirting.
  ///
  /// In en, this message translates to:
  /// **'Sweatshirt fleece'**
  String get fabricSweatshirting;

  /// No description provided for @fabricSweatshirtingBlurb.
  ///
  /// In en, this message translates to:
  /// **'Thick, soft knit'**
  String get fabricSweatshirtingBlurb;

  /// No description provided for @fabricStretchKnit.
  ///
  /// In en, this message translates to:
  /// **'Stretch knit'**
  String get fabricStretchKnit;

  /// No description provided for @fabricStretchKnitBlurb.
  ///
  /// In en, this message translates to:
  /// **'With elastane, close to the body'**
  String get fabricStretchKnitBlurb;

  /// No description provided for @fabricChiffon.
  ///
  /// In en, this message translates to:
  /// **'Chiffon'**
  String get fabricChiffon;

  /// No description provided for @fabricChiffonBlurb.
  ///
  /// In en, this message translates to:
  /// **'Sheer and flowing'**
  String get fabricChiffonBlurb;

  /// No description provided for @fabricCrepe.
  ///
  /// In en, this message translates to:
  /// **'Crepe'**
  String get fabricCrepe;

  /// No description provided for @fabricCrepeBlurb.
  ///
  /// In en, this message translates to:
  /// **'Matte, falls heavily'**
  String get fabricCrepeBlurb;

  /// No description provided for @fabricCorduroy.
  ///
  /// In en, this message translates to:
  /// **'Corduroy'**
  String get fabricCorduroy;

  /// No description provided for @fabricCorduroyBlurb.
  ///
  /// In en, this message translates to:
  /// **'Ribbed cotton, warm'**
  String get fabricCorduroyBlurb;

  /// No description provided for @fabricVelvet.
  ///
  /// In en, this message translates to:
  /// **'Velvet'**
  String get fabricVelvet;

  /// No description provided for @fabricVelvetBlurb.
  ///
  /// In en, this message translates to:
  /// **'Deep, catches light at the folds'**
  String get fabricVelvetBlurb;

  /// No description provided for @fabricLace.
  ///
  /// In en, this message translates to:
  /// **'Lace'**
  String get fabricLace;

  /// No description provided for @fabricLaceBlurb.
  ///
  /// In en, this message translates to:
  /// **'Flowers over a net, seen through'**
  String get fabricLaceBlurb;

  /// No description provided for @fabricLambskin.
  ///
  /// In en, this message translates to:
  /// **'Lambskin'**
  String get fabricLambskin;

  /// No description provided for @fabricLambskinBlurb.
  ///
  /// In en, this message translates to:
  /// **'Thin, supple leather with a fine grain'**
  String get fabricLambskinBlurb;

  /// No description provided for @fabricCowhide.
  ///
  /// In en, this message translates to:
  /// **'Cowhide'**
  String get fabricCowhide;

  /// No description provided for @fabricCowhideBlurb.
  ///
  /// In en, this message translates to:
  /// **'Thick, stiff leather, pebbled'**
  String get fabricCowhideBlurb;

  /// No description provided for @fabricSuede.
  ///
  /// In en, this message translates to:
  /// **'Suede'**
  String get fabricSuede;

  /// No description provided for @fabricSuedeBlurb.
  ///
  /// In en, this message translates to:
  /// **'Supple and matte, a short nap'**
  String get fabricSuedeBlurb;

  /// No description provided for @fabricImitationLeather.
  ///
  /// In en, this message translates to:
  /// **'Imitation leather'**
  String get fabricImitationLeather;

  /// No description provided for @fabricImitationLeatherBlurb.
  ///
  /// In en, this message translates to:
  /// **'A film on a knit, gives a little'**
  String get fabricImitationLeatherBlurb;

  /// No description provided for @fabricPatent.
  ///
  /// In en, this message translates to:
  /// **'Patent'**
  String get fabricPatent;

  /// No description provided for @fabricPatentBlurb.
  ///
  /// In en, this message translates to:
  /// **'Glossy, stiff film'**
  String get fabricPatentBlurb;

  /// No description provided for @fabricFamilyEveryday.
  ///
  /// In en, this message translates to:
  /// **'Everyday'**
  String get fabricFamilyEveryday;

  /// No description provided for @fabricFamilyKnit.
  ///
  /// In en, this message translates to:
  /// **'Knits'**
  String get fabricFamilyKnit;

  /// No description provided for @fabricFamilyFlowing.
  ///
  /// In en, this message translates to:
  /// **'Flowing'**
  String get fabricFamilyFlowing;

  /// No description provided for @fabricFamilyDressy.
  ///
  /// In en, this message translates to:
  /// **'Dressy'**
  String get fabricFamilyDressy;

  /// No description provided for @fabricFamilySheer.
  ///
  /// In en, this message translates to:
  /// **'Sheer'**
  String get fabricFamilySheer;

  /// No description provided for @fabricFamilyLeather.
  ///
  /// In en, this message translates to:
  /// **'Leathers'**
  String get fabricFamilyLeather;

  /// No description provided for @edgeLength.
  ///
  /// In en, this message translates to:
  /// **'Edge · {length}'**
  String edgeLength(String length);

  /// No description provided for @edgeOpen.
  ///
  /// In en, this message translates to:
  /// **'Open edge (a hem or an opening). In 3D, ⇧-drag it to lengthen the garment.'**
  String get edgeOpen;

  /// No description provided for @edgeLengthLabel.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get edgeLengthLabel;

  /// No description provided for @edgeSewn.
  ///
  /// In en, this message translates to:
  /// **'Sewn to {piece} · {mismatch} difference. Its length changes on both sides. In 3D, ⇧-drag it to take it in.'**
  String edgeSewn(String piece, String mismatch);

  /// No description provided for @matchOtherSide.
  ///
  /// In en, this message translates to:
  /// **'Make the other side this length'**
  String get matchOtherSide;

  /// No description provided for @gathered.
  ///
  /// In en, this message translates to:
  /// **'Gathered'**
  String get gathered;

  /// No description provided for @gatheredHint.
  ///
  /// In en, this message translates to:
  /// **'The longer side is gathered evenly onto the shorter one ({ratio} : 1).'**
  String gatheredHint(String ratio);

  /// No description provided for @flipSeam.
  ///
  /// In en, this message translates to:
  /// **'Flip seam'**
  String get flipSeam;

  /// No description provided for @unpick.
  ///
  /// In en, this message translates to:
  /// **'Unpick'**
  String get unpick;

  /// No description provided for @changeTakenIn.
  ///
  /// In en, this message translates to:
  /// **'Taken in {amount}'**
  String changeTakenIn(String amount);

  /// No description provided for @changeLetOut.
  ///
  /// In en, this message translates to:
  /// **'Let out {amount}'**
  String changeLetOut(String amount);

  /// No description provided for @changeLonger.
  ///
  /// In en, this message translates to:
  /// **'Longer {amount}'**
  String changeLonger(String amount);

  /// No description provided for @changeMoved.
  ///
  /// In en, this message translates to:
  /// **'Moved {amount}'**
  String changeMoved(String amount);

  /// No description provided for @changeShorter.
  ///
  /// In en, this message translates to:
  /// **'Shorter {amount}'**
  String changeShorter(String amount);

  /// No description provided for @learnIntro.
  ///
  /// In en, this message translates to:
  /// **'Short how-tos. “Show me” points at where it happens; your project is not changed.'**
  String get learnIntro;

  /// No description provided for @showMe.
  ///
  /// In en, this message translates to:
  /// **'Show me'**
  String get showMe;

  /// No description provided for @learnDrape.
  ///
  /// In en, this message translates to:
  /// **'Drape the garment'**
  String get learnDrape;

  /// No description provided for @learnDrapeHow.
  ///
  /// In en, this message translates to:
  /// **'Press **Simulate** (**Space**): the pieces close their seams and fall onto the body.'**
  String get learnDrapeHow;

  /// No description provided for @learnFabric.
  ///
  /// In en, this message translates to:
  /// **'Try another fabric'**
  String get learnFabric;

  /// No description provided for @learnFabricHow.
  ///
  /// In en, this message translates to:
  /// **'Click the garment in the list on the right, then pick a swatch in its **Fabric** tab. Fabric changes how the garment hangs.'**
  String get learnFabricHow;

  /// No description provided for @learnLength.
  ///
  /// In en, this message translates to:
  /// **'Change a length'**
  String get learnLength;

  /// No description provided for @learnLengthHow.
  ///
  /// In en, this message translates to:
  /// **'Click an edge (a side seam to lengthen, a hem to widen), then type its **Length** or drag the slider. Or hold **⇧** and drag the hem on the garment.'**
  String get learnLengthHow;

  /// No description provided for @learnFit.
  ///
  /// In en, this message translates to:
  /// **'Take in a seam'**
  String get learnFit;

  /// No description provided for @learnFitHow.
  ///
  /// In en, this message translates to:
  /// **'Hold **⇧** and drag a seam on the garment: towards the body takes it in, away lets it out.'**
  String get learnFitHow;

  /// No description provided for @learnSew.
  ///
  /// In en, this message translates to:
  /// **'Sew two pieces'**
  String get learnSew;

  /// No description provided for @learnSewHow.
  ///
  /// In en, this message translates to:
  /// **'With **Sew** (**S**), click an edge on the pattern, then the edge to sew it to.'**
  String get learnSewHow;

  /// No description provided for @learnDraw.
  ///
  /// In en, this message translates to:
  /// **'Draw a style line'**
  String get learnDraw;

  /// No description provided for @learnDrawHow.
  ///
  /// In en, this message translates to:
  /// **'With **Draw** (**D**), drag across the 3D garment: the line lands on the pattern.'**
  String get learnDrawHow;

  /// No description provided for @learnMove.
  ///
  /// In en, this message translates to:
  /// **'Move a piece around the body'**
  String get learnMove;

  /// No description provided for @learnMoveHow.
  ///
  /// In en, this message translates to:
  /// **'Hold **⌘** and drag a piece on the garment, or set it in its **Placement** tab on the right.'**
  String get learnMoveHow;

  /// No description provided for @learnPin.
  ///
  /// In en, this message translates to:
  /// **'Pull and pin the cloth'**
  String get learnPin;

  /// No description provided for @learnPinHow.
  ///
  /// In en, this message translates to:
  /// **'Drag the cloth in 3D to pull it. **⌥-click** pins it where it is.'**
  String get learnPinHow;

  /// No description provided for @learnLook.
  ///
  /// In en, this message translates to:
  /// **'Look around'**
  String get learnLook;

  /// No description provided for @learnLookHow.
  ///
  /// In en, this message translates to:
  /// **'Drag to turn around the body; scroll or pinch to zoom. Keys **1**–**4**: front, side, back, three quarters.'**
  String get learnLookHow;

  /// No description provided for @learnBody.
  ///
  /// In en, this message translates to:
  /// **'Dress another body'**
  String get learnBody;

  /// No description provided for @learnBodyHow.
  ///
  /// In en, this message translates to:
  /// **'Click **Body**, the first line of the list on the right: choose a size or enter measurements, and the garment drapes on it.'**
  String get learnBodyHow;

  /// No description provided for @learnDrapeStop.
  ///
  /// In en, this message translates to:
  /// **'Simulate'**
  String get learnDrapeStop;

  /// No description provided for @learnDrapeStopText.
  ///
  /// In en, this message translates to:
  /// **'Press **Simulate** (**Space**) to drape the garment, again to pause. The arrow next to it starts again from the pattern.'**
  String get learnDrapeStopText;

  /// No description provided for @learnFabricStop.
  ///
  /// In en, this message translates to:
  /// **'Fabric'**
  String get learnFabricStop;

  /// No description provided for @learnFabricStopText.
  ///
  /// In en, this message translates to:
  /// **'The garment picked in the list shows its settings here: pick a swatch in the **Fabric** tab. The drape follows.'**
  String get learnFabricStopText;

  /// No description provided for @learnPickEdge.
  ///
  /// In en, this message translates to:
  /// **'Pick an edge'**
  String get learnPickEdge;

  /// No description provided for @learnPickEdgeText.
  ///
  /// In en, this message translates to:
  /// **'Click an edge on the pattern, or on the garment.'**
  String get learnPickEdgeText;

  /// No description provided for @learnEdgeLength.
  ///
  /// In en, this message translates to:
  /// **'Its length'**
  String get learnEdgeLength;

  /// No description provided for @learnEdgeLengthText.
  ///
  /// In en, this message translates to:
  /// **'Type the new **Length** and press **Enter**, or drag the slider. A sewn edge’s other side follows, so seams stay matched.'**
  String get learnEdgeLengthText;

  /// No description provided for @learnDragHem.
  ///
  /// In en, this message translates to:
  /// **'Or drag it'**
  String get learnDragHem;

  /// No description provided for @learnDragHemText.
  ///
  /// In en, this message translates to:
  /// **'Hold **⇧** and drag the hem on the garment: down lengthens, up shortens.'**
  String get learnDragHemText;

  /// No description provided for @learnDragSeam.
  ///
  /// In en, this message translates to:
  /// **'Or drag it'**
  String get learnDragSeam;

  /// No description provided for @learnDragSeamText.
  ///
  /// In en, this message translates to:
  /// **'Hold **⇧** and drag a seam on the garment: towards the body takes it in, away lets it out. Near one end, only that end moves.'**
  String get learnDragSeamText;

  /// No description provided for @learnSewTool.
  ///
  /// In en, this message translates to:
  /// **'Sew tool'**
  String get learnSewTool;

  /// No description provided for @learnSewToolText.
  ///
  /// In en, this message translates to:
  /// **'Pick **Sew** here, or press **S**.'**
  String get learnSewToolText;

  /// No description provided for @learnTwoEdges.
  ///
  /// In en, this message translates to:
  /// **'Click two edges'**
  String get learnTwoEdges;

  /// No description provided for @learnTwoEdgesText.
  ///
  /// In en, this message translates to:
  /// **'Click an edge, then the edge to sew it to. Matching arrows show how they join.'**
  String get learnTwoEdgesText;

  /// No description provided for @learnDrawTool.
  ///
  /// In en, this message translates to:
  /// **'Draw tool'**
  String get learnDrawTool;

  /// No description provided for @learnDrawToolText.
  ///
  /// In en, this message translates to:
  /// **'Pick **Draw** here, or press **D**.'**
  String get learnDrawToolText;

  /// No description provided for @learnDrawAcross.
  ///
  /// In en, this message translates to:
  /// **'Drag across the garment'**
  String get learnDrawAcross;

  /// No description provided for @learnDrawAcrossText.
  ///
  /// In en, this message translates to:
  /// **'The line lands on the pattern, for a yoke or a pocket.'**
  String get learnDrawAcrossText;

  /// No description provided for @learnDragPiece.
  ///
  /// In en, this message translates to:
  /// **'Drag a piece'**
  String get learnDragPiece;

  /// No description provided for @learnDragPieceText.
  ///
  /// In en, this message translates to:
  /// **'Hold **⌘** and drag a piece: sideways turns it around the body, up and down changes its height.'**
  String get learnDragPieceText;

  /// No description provided for @learnSetPlacement.
  ///
  /// In en, this message translates to:
  /// **'Or set it here'**
  String get learnSetPlacement;

  /// No description provided for @learnSetPlacementText.
  ///
  /// In en, this message translates to:
  /// **'Select the piece: its **Placement** tab has the same settings, as numbers you can type.'**
  String get learnSetPlacementText;

  /// No description provided for @learnPullPin.
  ///
  /// In en, this message translates to:
  /// **'Pull and pin'**
  String get learnPullPin;

  /// No description provided for @learnPullPinText.
  ///
  /// In en, this message translates to:
  /// **'Drag the cloth to pull it. **⌥-click** pins it where it is.'**
  String get learnPullPinText;

  /// No description provided for @learnYourPins.
  ///
  /// In en, this message translates to:
  /// **'Your pins'**
  String get learnYourPins;

  /// No description provided for @learnYourPinsText.
  ///
  /// In en, this message translates to:
  /// **'With nothing picked, your pins are listed in the **Drape** tab; **×** removes one.'**
  String get learnYourPinsText;

  /// No description provided for @learnViews.
  ///
  /// In en, this message translates to:
  /// **'Views'**
  String get learnViews;

  /// No description provided for @learnViewsText.
  ///
  /// In en, this message translates to:
  /// **'**Front**, **Side**, **Back** and **¾**, or the keys **1**–**4**.'**
  String get learnViewsText;

  /// No description provided for @learnTurnZoom.
  ///
  /// In en, this message translates to:
  /// **'Turn and zoom'**
  String get learnTurnZoom;

  /// No description provided for @learnTurnZoomText.
  ///
  /// In en, this message translates to:
  /// **'Drag around the body to turn; scroll, or pinch on a trackpad, to zoom.'**
  String get learnTurnZoomText;

  /// No description provided for @learnBodyStop.
  ///
  /// In en, this message translates to:
  /// **'Body'**
  String get learnBodyStop;

  /// No description provided for @learnBodyStopText.
  ///
  /// In en, this message translates to:
  /// **'Choose a size or enter measurements: the body is refitted and the garment drapes on it.'**
  String get learnBodyStopText;

  /// No description provided for @errNotFound.
  ///
  /// In en, this message translates to:
  /// **'{id} does not exist.'**
  String errNotFound(String id);

  /// No description provided for @errLinkedMirror.
  ///
  /// In en, this message translates to:
  /// **'{panel} is a linked mirror copy: edit its source, or unlink it first.'**
  String errLinkedMirror(String panel);

  /// No description provided for @errSewn.
  ///
  /// In en, this message translates to:
  /// **'This edge is sewn or zipped: unpick the seam or remove the zipper first.'**
  String get errSewn;

  /// No description provided for @errAlreadySewn.
  ///
  /// In en, this message translates to:
  /// **'This edge is already sewn. Unpick the seam, or put this piece under or over the ones there.'**
  String get errAlreadySewn;

  /// No description provided for @errSewnAlongAnother.
  ///
  /// In en, this message translates to:
  /// **'This edge is sewn along another stretch. Give the whole length of that seam to put a piece under or over it.'**
  String get errSewnAlongAnother;

  /// No description provided for @sewLayerTitle.
  ///
  /// In en, this message translates to:
  /// **'This edge is already sewn'**
  String get sewLayerTitle;

  /// No description provided for @sewLayerText.
  ///
  /// In en, this message translates to:
  /// **'Several pieces can share a seam when they lie over each other: a facing and a lining, a skirt’s lining and its waistband. Where does this piece go?'**
  String get sewLayerText;

  /// No description provided for @errNothingToUndo.
  ///
  /// In en, this message translates to:
  /// **'Nothing to undo.'**
  String get errNothingToUndo;

  /// No description provided for @errNothingToRedo.
  ///
  /// In en, this message translates to:
  /// **'Nothing to redo.'**
  String get errNothingToRedo;

  /// No description provided for @errNothingToSimulate.
  ///
  /// In en, this message translates to:
  /// **'Nothing to simulate: place at least one piece on the body.'**
  String get errNothingToSimulate;

  /// No description provided for @errInverted.
  ///
  /// In en, this message translates to:
  /// **'That would turn a piece inside out.'**
  String get errInverted;

  /// No description provided for @errRange.
  ///
  /// In en, this message translates to:
  /// **'The value must be between {min} and {max}.'**
  String errRange(String min, String max);

  /// No description provided for @errNotPositive.
  ///
  /// In en, this message translates to:
  /// **'The value must be greater than zero.'**
  String get errNotPositive;

  /// No description provided for @errNegative.
  ///
  /// In en, this message translates to:
  /// **'The value must not be negative.'**
  String get errNegative;

  /// No description provided for @errEmpty.
  ///
  /// In en, this message translates to:
  /// **'The name must not be empty.'**
  String get errEmpty;

  /// No description provided for @errNotSimple.
  ///
  /// In en, this message translates to:
  /// **'The outline must not cross itself.'**
  String get errNotSimple;

  /// No description provided for @errNotAcross.
  ///
  /// In en, this message translates to:
  /// **'The cut must cross one piece from side to side: start and end outside it.'**
  String get errNotAcross;

  /// No description provided for @errMirrored.
  ///
  /// In en, this message translates to:
  /// **'This piece has a linked mirror copy: unlink the copy first.'**
  String get errMirrored;

  /// No description provided for @errLastGarment.
  ///
  /// In en, this message translates to:
  /// **'A project keeps at least one garment.'**
  String get errLastGarment;

  /// No description provided for @errFileIo.
  ///
  /// In en, this message translates to:
  /// **'Could not read or write the project files.'**
  String get errFileIo;

  /// No description provided for @errImportMalformed.
  ///
  /// In en, this message translates to:
  /// **'This file cannot be read as {format}.'**
  String errImportMalformed(String format);

  /// No description provided for @errImportBinaryDxf.
  ///
  /// In en, this message translates to:
  /// **'Binary DXF files cannot be read: save the file as ASCII DXF.'**
  String get errImportBinaryDxf;

  /// No description provided for @errImportNoPieces.
  ///
  /// In en, this message translates to:
  /// **'No pattern piece found: the drawing has no closed outline.'**
  String get errImportNoPieces;

  /// No description provided for @errImportPagesDiffer.
  ///
  /// In en, this message translates to:
  /// **'The pages of this PDF do not repeat one drawing, so they cannot be put back together.'**
  String get errImportPagesDiffer;

  /// No description provided for @errImportEncrypted.
  ///
  /// In en, this message translates to:
  /// **'This PDF is protected and cannot be read.'**
  String get errImportEncrypted;

  /// No description provided for @errReadFile.
  ///
  /// In en, this message translates to:
  /// **'Could not read this file.'**
  String get errReadFile;

  /// No description provided for @errNotAProject.
  ///
  /// In en, this message translates to:
  /// **'This folder is not a Rustle3D project.'**
  String get errNotAProject;

  /// No description provided for @errTooNew.
  ///
  /// In en, this message translates to:
  /// **'This project was made by a newer version of Rustle3D.'**
  String get errTooNew;

  /// No description provided for @errCorrupted.
  ///
  /// In en, this message translates to:
  /// **'This project file is damaged.'**
  String get errCorrupted;

  /// No description provided for @errAlreadyExists.
  ///
  /// In en, this message translates to:
  /// **'A project already exists there.'**
  String get errAlreadyExists;

  /// No description provided for @errArchiveInvalid.
  ///
  /// In en, this message translates to:
  /// **'This file is damaged or is not a Rustle3D file.'**
  String get errArchiveInvalid;

  /// No description provided for @errArchiveNoProject.
  ///
  /// In en, this message translates to:
  /// **'This archive holds no Rustle3D project.'**
  String get errArchiveNoProject;

  /// No description provided for @errPatternFileInvalid.
  ///
  /// In en, this message translates to:
  /// **'This file is not a Rustle3D pattern (.r3dp), or it is damaged.'**
  String get errPatternFileInvalid;

  /// No description provided for @errPatternFileNewer.
  ///
  /// In en, this message translates to:
  /// **'This pattern was made with a newer Rustle3D: update the app to open it.'**
  String get errPatternFileNewer;

  /// No description provided for @errOnlineUnreachable.
  ///
  /// In en, this message translates to:
  /// **'The online library cannot be reached. Check your connection and try again.'**
  String get errOnlineUnreachable;

  /// No description provided for @errOnlineInvalid.
  ///
  /// In en, this message translates to:
  /// **'The online library sent a file that is not what it should be. Try again later.'**
  String get errOnlineInvalid;

  /// No description provided for @errOnlineNewer.
  ///
  /// In en, this message translates to:
  /// **'The online library needs a newer Rustle3D: update the app.'**
  String get errOnlineNewer;

  /// No description provided for @errOnlineMissing.
  ///
  /// In en, this message translates to:
  /// **'This pattern is no longer in the online library.'**
  String get errOnlineMissing;

  /// No description provided for @errPreviewNoPieces.
  ///
  /// In en, this message translates to:
  /// **'This pattern has no piece to draw.'**
  String get errPreviewNoPieces;

  /// No description provided for @errArchiveTooLarge.
  ///
  /// In en, this message translates to:
  /// **'This archive is too large to import (more than {limit} MB once unpacked).'**
  String errArchiveTooLarge(String limit);

  /// No description provided for @photo.
  ///
  /// In en, this message translates to:
  /// **'Photo'**
  String get photo;

  /// No description provided for @photoTip.
  ///
  /// In en, this message translates to:
  /// **'Set up a photo of the garment and render it'**
  String get photoTip;

  /// No description provided for @photoTitle.
  ///
  /// In en, this message translates to:
  /// **'Photo scene'**
  String get photoTitle;

  /// No description provided for @photoIntro.
  ///
  /// In en, this message translates to:
  /// **'The 3D view shows the photo as it will be. Drag in it to turn around the model, scroll to come closer.'**
  String get photoIntro;

  /// No description provided for @photoFocal.
  ///
  /// In en, this message translates to:
  /// **'Lens'**
  String get photoFocal;

  /// No description provided for @photoPlaceSize.
  ///
  /// In en, this message translates to:
  /// **'Place size'**
  String get photoPlaceSize;

  /// No description provided for @photoSceneHint.
  ///
  /// In en, this message translates to:
  /// **'A short lens shows more of the place around, a long one less, with a flatter look. With a place, its size is how far its walls stand from the model: about 3 m for a room, more outdoors.'**
  String get photoSceneHint;

  /// No description provided for @photoDefaults.
  ///
  /// In en, this message translates to:
  /// **'Default settings'**
  String get photoDefaults;

  /// No description provided for @photoDefaultsTip.
  ///
  /// In en, this message translates to:
  /// **'Put the turn, brightness, place size and lens back as they were at first'**
  String get photoDefaultsTip;

  /// No description provided for @photoSceneCloseTip.
  ///
  /// In en, this message translates to:
  /// **'Close the scene (it is saved with the project)'**
  String get photoSceneCloseTip;

  /// No description provided for @photoQuality.
  ///
  /// In en, this message translates to:
  /// **'Quality'**
  String get photoQuality;

  /// No description provided for @photoQuick.
  ///
  /// In en, this message translates to:
  /// **'Quick'**
  String get photoQuick;

  /// No description provided for @photoQuickHint.
  ///
  /// In en, this message translates to:
  /// **'A first look in seconds'**
  String get photoQuickHint;

  /// No description provided for @photoGood.
  ///
  /// In en, this message translates to:
  /// **'Good'**
  String get photoGood;

  /// No description provided for @photoGoodHint.
  ///
  /// In en, this message translates to:
  /// **'Clean enough to show'**
  String get photoGoodHint;

  /// No description provided for @photoBest.
  ///
  /// In en, this message translates to:
  /// **'Best'**
  String get photoBest;

  /// No description provided for @photoBestHint.
  ///
  /// In en, this message translates to:
  /// **'For print and close-ups'**
  String get photoBestHint;

  /// No description provided for @photoLighting.
  ///
  /// In en, this message translates to:
  /// **'Lighting'**
  String get photoLighting;

  /// No description provided for @lightStudio.
  ///
  /// In en, this message translates to:
  /// **'Studio'**
  String get lightStudio;

  /// No description provided for @lightStudioHint.
  ///
  /// In en, this message translates to:
  /// **'Key, fill and rim lights on a light grey backdrop'**
  String get lightStudioHint;

  /// No description provided for @lightSoft.
  ///
  /// In en, this message translates to:
  /// **'Soft'**
  String get lightSoft;

  /// No description provided for @lightSoftHint.
  ///
  /// In en, this message translates to:
  /// **'Large soft lights on a white backdrop'**
  String get lightSoftHint;

  /// No description provided for @lightDramatic.
  ///
  /// In en, this message translates to:
  /// **'Dramatic'**
  String get lightDramatic;

  /// No description provided for @lightDramaticHint.
  ///
  /// In en, this message translates to:
  /// **'One hard light on a dark backdrop'**
  String get lightDramaticHint;

  /// No description provided for @lightEnvironment.
  ///
  /// In en, this message translates to:
  /// **'Place'**
  String get lightEnvironment;

  /// No description provided for @lightEnvironmentHint.
  ///
  /// In en, this message translates to:
  /// **'A real place (an HDR image) lights the garment and shows behind it, with its shadow on the floor'**
  String get lightEnvironmentHint;

  /// No description provided for @photoEnvironmentAdd.
  ///
  /// In en, this message translates to:
  /// **'Add .hdr…'**
  String get photoEnvironmentAdd;

  /// No description provided for @photoEnvironmentFiles.
  ///
  /// In en, this message translates to:
  /// **'HDR images'**
  String get photoEnvironmentFiles;

  /// No description provided for @photoTurn.
  ///
  /// In en, this message translates to:
  /// **'Turn'**
  String get photoTurn;

  /// No description provided for @photoBrightness.
  ///
  /// In en, this message translates to:
  /// **'Brightness'**
  String get photoBrightness;

  /// No description provided for @photoSize.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get photoSize;

  /// No description provided for @photoSizeView.
  ///
  /// In en, this message translates to:
  /// **'As the 3D view'**
  String get photoSizeView;

  /// No description provided for @photoAdvanced.
  ///
  /// In en, this message translates to:
  /// **'Advanced'**
  String get photoAdvanced;

  /// No description provided for @photoSamples.
  ///
  /// In en, this message translates to:
  /// **'Samples per pixel'**
  String get photoSamples;

  /// No description provided for @photoBounces.
  ///
  /// In en, this message translates to:
  /// **'Light bounces'**
  String get photoBounces;

  /// No description provided for @photoDenoise.
  ///
  /// In en, this message translates to:
  /// **'Remove noise'**
  String get photoDenoise;

  /// No description provided for @photoRender.
  ///
  /// In en, this message translates to:
  /// **'Render'**
  String get photoRender;

  /// No description provided for @photoRendering.
  ///
  /// In en, this message translates to:
  /// **'Rendering… {done} / {total} samples · {seconds} s'**
  String photoRendering(int done, int total, String seconds);

  /// No description provided for @photoDone.
  ///
  /// In en, this message translates to:
  /// **'Done in {seconds} s'**
  String photoDone(String seconds);

  /// No description provided for @photoStopped.
  ///
  /// In en, this message translates to:
  /// **'Stopped at {done} samples'**
  String photoStopped(int done);

  /// No description provided for @photoFailed.
  ///
  /// In en, this message translates to:
  /// **'The photo could not be rendered: {reason}'**
  String photoFailed(String reason);

  /// No description provided for @photoStop.
  ///
  /// In en, this message translates to:
  /// **'Stop'**
  String get photoStop;

  /// No description provided for @photoStopTip.
  ///
  /// In en, this message translates to:
  /// **'Stop refining and keep the image as it is'**
  String get photoStopTip;

  /// No description provided for @photoSave.
  ///
  /// In en, this message translates to:
  /// **'Save image…'**
  String get photoSave;

  /// No description provided for @photoClose.
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get photoClose;

  /// No description provided for @photoCloseTip.
  ///
  /// In en, this message translates to:
  /// **'Put the photo away'**
  String get photoCloseTip;

  /// No description provided for @photoSaved.
  ///
  /// In en, this message translates to:
  /// **'Saved {file}.'**
  String photoSaved(String file);

  /// No description provided for @video.
  ///
  /// In en, this message translates to:
  /// **'Video'**
  String get video;

  /// No description provided for @videoIntro.
  ///
  /// In en, this message translates to:
  /// **'A video of the garment turning once on the spot, starting from the angle the 3D view shows. The light and what is behind stay still.'**
  String get videoIntro;

  /// No description provided for @videoLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get videoLength;

  /// No description provided for @videoQuickHint.
  ///
  /// In en, this message translates to:
  /// **'To check the turn, in a few minutes'**
  String get videoQuickHint;

  /// No description provided for @videoGoodHint.
  ///
  /// In en, this message translates to:
  /// **'Clean enough to publish: 10 s take about a quarter of an hour on a recent graphics card'**
  String get videoGoodHint;

  /// No description provided for @videoBestHint.
  ///
  /// In en, this message translates to:
  /// **'The cleanest, two to three times longer than Good'**
  String get videoBestHint;

  /// No description provided for @videoRender.
  ///
  /// In en, this message translates to:
  /// **'Make the video…'**
  String get videoRender;

  /// No description provided for @videoStarting.
  ///
  /// In en, this message translates to:
  /// **'Making the video… {done} / {total} pictures'**
  String videoStarting(int done, int total);

  /// No description provided for @videoRendering.
  ///
  /// In en, this message translates to:
  /// **'Making the video… {done} / {total} pictures · about {minutes} min left'**
  String videoRendering(int done, int total, int minutes);

  /// No description provided for @videoSaved.
  ///
  /// In en, this message translates to:
  /// **'{file} saved, made in {minutes} min'**
  String videoSaved(String file, int minutes);

  /// No description provided for @videoStopped.
  ///
  /// In en, this message translates to:
  /// **'Stopped: no video was saved'**
  String get videoStopped;

  /// No description provided for @videoFailed.
  ///
  /// In en, this message translates to:
  /// **'The video could not be made: {reason}'**
  String videoFailed(String reason);

  /// No description provided for @videoStopTip.
  ///
  /// In en, this message translates to:
  /// **'Give this video up; nothing is saved'**
  String get videoStopTip;

  /// No description provided for @errPhotoTooLarge.
  ///
  /// In en, this message translates to:
  /// **'This image is too large. Choose a smaller size (at most 3840 × 2160).'**
  String get errPhotoTooLarge;

  /// No description provided for @errNoPhoto.
  ///
  /// In en, this message translates to:
  /// **'There is no photo to save.'**
  String get errNoPhoto;

  /// No description provided for @learnPhoto.
  ///
  /// In en, this message translates to:
  /// **'Take a photo'**
  String get learnPhoto;

  /// No description provided for @learnPhotoHow.
  ///
  /// In en, this message translates to:
  /// **'A photorealistic image of the garment, to show a client or publish.'**
  String get learnPhotoHow;

  /// No description provided for @learnPhotoStop.
  ///
  /// In en, this message translates to:
  /// **'Photo'**
  String get learnPhotoStop;

  /// No description provided for @learnPhotoStopText.
  ///
  /// In en, this message translates to:
  /// **'Turn the 3D view to the angle you like, click the **camera** button, choose the quality and the lighting, then **Render**. The image gets cleaner in the 3D view; **Save image…** keeps it as a PNG file.'**
  String get learnPhotoStopText;

  /// No description provided for @sizes.
  ///
  /// In en, this message translates to:
  /// **'Sizes'**
  String get sizes;

  /// No description provided for @sizesHint.
  ///
  /// In en, this message translates to:
  /// **'Grade the pattern to a range of sizes. It stays drawn in the base size; the other sizes\' outlines nest around each piece.'**
  String get sizesHint;

  /// No description provided for @addSizes.
  ///
  /// In en, this message translates to:
  /// **'Add a size range'**
  String get addSizes;

  /// No description provided for @sizeChart.
  ///
  /// In en, this message translates to:
  /// **'Size chart'**
  String get sizeChart;

  /// No description provided for @chartWomen.
  ///
  /// In en, this message translates to:
  /// **'Women'**
  String get chartWomen;

  /// No description provided for @chartMen.
  ///
  /// In en, this message translates to:
  /// **'Men'**
  String get chartMen;

  /// No description provided for @sizeFrom.
  ///
  /// In en, this message translates to:
  /// **'From'**
  String get sizeFrom;

  /// No description provided for @sizeTo.
  ///
  /// In en, this message translates to:
  /// **'To'**
  String get sizeTo;

  /// No description provided for @sizeBase.
  ///
  /// In en, this message translates to:
  /// **'Base size'**
  String get sizeBase;

  /// No description provided for @sizesDialogHint.
  ///
  /// In en, this message translates to:
  /// **'Pieces added from a template afterwards are graded to every size. Each size is draped on a body with its measurements.'**
  String get sizesDialogHint;

  /// No description provided for @sizeShown.
  ///
  /// In en, this message translates to:
  /// **'Shown in 3D'**
  String get sizeShown;

  /// No description provided for @sizesChange.
  ///
  /// In en, this message translates to:
  /// **'Change'**
  String get sizesChange;

  /// No description provided for @sizesRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove the sizes'**
  String get sizesRemove;

  /// No description provided for @sizeBaseTag.
  ///
  /// In en, this message translates to:
  /// **'base'**
  String get sizeBaseTag;

  /// No description provided for @gradeStep.
  ///
  /// In en, this message translates to:
  /// **'Grade per size'**
  String get gradeStep;

  /// No description provided for @gradeStepHint.
  ///
  /// In en, this message translates to:
  /// **'How far this point moves from one size to the next.'**
  String get gradeStepHint;

  /// No description provided for @gradeCustom.
  ///
  /// In en, this message translates to:
  /// **'Set per size (by a template or an agent). A step typed here replaces it.'**
  String get gradeCustom;

  /// No description provided for @errNoSizes.
  ///
  /// In en, this message translates to:
  /// **'Add a size range first.'**
  String get errNoSizes;

  /// No description provided for @errUnknownSize.
  ///
  /// In en, this message translates to:
  /// **'That size is not in the range.'**
  String get errUnknownSize;

  /// No description provided for @errTooFewSizes.
  ///
  /// In en, this message translates to:
  /// **'A size range needs at least two sizes.'**
  String get errTooFewSizes;

  /// No description provided for @errDuplicateName.
  ///
  /// In en, this message translates to:
  /// **'Two sizes have the same name.'**
  String get errDuplicateName;

  /// No description provided for @errBodyOutOfRange.
  ///
  /// In en, this message translates to:
  /// **'A size of this range would give the avatar measurements outside what it accepts.'**
  String get errBodyOutOfRange;

  /// No description provided for @errBaseOffset.
  ///
  /// In en, this message translates to:
  /// **'The base size cannot move: it is the pattern as drawn.'**
  String get errBaseOffset;

  /// No description provided for @sizesUngraded.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{names} is not graded: it stays the same in every size, while the body changes. Grade it below, or its points one by one: click one on the board.} other{{names} are not graded: they stay the same in every size, while the body changes. Grade them below, or their points one by one: click one on the board.}}'**
  String sizesUngraded(int count, String names);

  /// No description provided for @sizesGrade.
  ///
  /// In en, this message translates to:
  /// **'Grade for every size'**
  String get sizesGrade;

  /// No description provided for @sizesGraded.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{count} piece graded.} other{{count} pieces graded.}}'**
  String sizesGraded(int count);

  /// No description provided for @sizesKept.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{count} kept its width.} other{{count} kept their width.}}'**
  String sizesKept(int count);

  /// No description provided for @sizesLeftOut.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{count} is not placed on the body: it stays the same.} other{{count} are not placed on the body: they stay the same.}}'**
  String sizesLeftOut(int count);

  /// No description provided for @sizesSeamsOff.
  ///
  /// In en, this message translates to:
  /// **'Seams to look at, their two sides differ in: {sizes}.'**
  String sizesSeamsOff(String sizes);

  /// No description provided for @keepsWidth.
  ///
  /// In en, this message translates to:
  /// **'Keeps its width in every size'**
  String get keepsWidth;

  /// No description provided for @errGradedByTemplate.
  ///
  /// In en, this message translates to:
  /// **'This garment is graded by its template or its pattern already.'**
  String get errGradedByTemplate;

  /// No description provided for @errAlreadyGraded.
  ///
  /// In en, this message translates to:
  /// **'This garment is graded already.'**
  String get errAlreadyGraded;

  /// No description provided for @errNothingPlaced.
  ///
  /// In en, this message translates to:
  /// **'Place the garment’s pieces on the body first: their place says how they grow.'**
  String get errNothingPlaced;

  /// No description provided for @sizesOnBoard.
  ///
  /// In en, this message translates to:
  /// **'Show the sizes on the board'**
  String get sizesOnBoard;

  /// A step of the undo history, by its command name with dots as underscores.
  ///
  /// In en, this message translates to:
  /// **'{step, select, pattern_add{Add pattern} project_rename{Rename project} project_set_display_unit{Change units} avatar_set{Change body} avatar_set_skin{Change skin} avatar_set_hair{Change hair} avatar_set_underwear{Change underwear} avatar_set_shoes{Change shoes} avatar_remove{Remove body} panel_create_rect{Add rectangle} panel_create_polygon{Add polygon} panel_create_path{Add curved piece} panel_rename{Rename piece} panel_translate{Move piece} panel_rotate{Rotate piece} panel_scale{Scale piece} panel_set_grain{Set grainline} panel_set_seam_allowance{Set seam allowance} panel_mirror{Mirror piece} panel_unlink{Unlink copy} panel_place{Place piece} panel_delete{Delete piece} panel_cut{Cut piece} panel_paste{Paste} point_move{Move point} point_set_distance{Set distance} point_remove{Remove point} edge_set_curve{Bend edge} edge_split{Add point} edge_move{Move edge} notch_add{Add notch} notch_move{Move notch} notch_remove{Remove notch} internal_line_add{Draw line} internal_line_remove{Remove line} seam_add{Sew} seam_remove{Unsew} seam_flip{Flip seam} seam_set_gathered{Gather seam} edge_lengthen{Lengthen} edge_set_length{Set length} seam_take_in{Take in} seam_match_length{Match lengths} pin_add{Pin} pin_remove{Unpin} garment_set_fabric{Change fabric} garment_arrange{Arrange pieces} garment_set_color{Change colour} garment_add{Add garment} garment_rename{Rename garment} garment_remove{Remove garment} garment_add_cloth{Add fabric} garment_rename_cloth{Rename fabric} garment_remove_cloth{Remove fabric} panel_set_cloth{Change fabric of pieces} garment_set_layer{Change layer} panel_set_garment{Move to garment} grading_set_sizes{Set sizes} grading_use_chart{Use size chart} grading_clear{Remove sizes} grading_show_size{Show size} garment_grade{Grade garment} garment_add_ease{Add ease} garment_fit_to{Refit to a body} point_set_grade{Grade point} template_apply{Add template} pattern_import{Import pattern} batch{Several changes} constraint_add{Add constraint} constraint_remove{Remove constraint} constraint_set_value{Change dimension} point_set_smooth{Smooth point} panel_unfold{Unfold piece} guide_add{Add construction line} guide_move{Move construction line} guide_remove{Remove construction line} panel_create_ellipse{Add ellipse} panel_create_sector{Add circle skirt} edge_set_arc{Make arc} constraint_set_formula{Set formula} variable_set{Set variable} variable_remove{Remove variable} seam_set_ease{Set ease} dart_add{Add dart} pleat_add{Add pleat} panel_add_hole{Cut hole} panel_remove_hole{Fill hole} panel_boolean{Join or cut pieces} object_set{Make an object} object_clear{Wear on a body} other{{step}}}'**
  String stepName(String step);

  /// No description provided for @undoStep.
  ///
  /// In en, this message translates to:
  /// **'Undo {name}  ⌘Z'**
  String undoStep(String name);

  /// No description provided for @redoStep.
  ///
  /// In en, this message translates to:
  /// **'Redo {name}  ⇧⌘Z'**
  String redoStep(String name);

  /// No description provided for @nothingToUndo.
  ///
  /// In en, this message translates to:
  /// **'Nothing to undo'**
  String get nothingToUndo;

  /// No description provided for @nothingToRedo.
  ///
  /// In en, this message translates to:
  /// **'Nothing to redo'**
  String get nothingToRedo;

  /// No description provided for @historyTip.
  ///
  /// In en, this message translates to:
  /// **'History: go back or forward to any step'**
  String get historyTip;

  /// No description provided for @historyTitle.
  ///
  /// In en, this message translates to:
  /// **'History'**
  String get historyTitle;

  /// No description provided for @historyStart.
  ///
  /// In en, this message translates to:
  /// **'Opened'**
  String get historyStart;

  /// No description provided for @historyEmpty.
  ///
  /// In en, this message translates to:
  /// **'No changes yet.'**
  String get historyEmpty;

  /// No description provided for @copied.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 piece copied} other{{count} pieces copied}}, with the seams between them. ⌘V pastes them, here or in another project.'**
  String copied(int count);

  /// No description provided for @pasted.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 piece pasted} other{{count} pieces pasted}}.'**
  String pasted(int count);

  /// No description provided for @nothingToPaste.
  ///
  /// In en, this message translates to:
  /// **'Nothing to paste: copy pieces first (⌘C).'**
  String get nothingToPaste;

  /// No description provided for @selectToCopy.
  ///
  /// In en, this message translates to:
  /// **'Select pieces to copy.'**
  String get selectToCopy;

  /// No description provided for @selectToDuplicate.
  ///
  /// In en, this message translates to:
  /// **'Select the pieces to duplicate.'**
  String get selectToDuplicate;

  /// No description provided for @duplicate.
  ///
  /// In en, this message translates to:
  /// **'Duplicate'**
  String get duplicate;

  /// No description provided for @barDuplicateHint.
  ///
  /// In en, this message translates to:
  /// **'Copy beside the pattern, with what is on the piece and the seams between the copied pieces (⌘D)'**
  String get barDuplicateHint;

  /// No description provided for @duplicated.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 piece duplicated} other{{count} pieces duplicated}}, beside the pattern.'**
  String duplicated(num count);

  /// No description provided for @duplicatedTrims.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 button or zipper that joins} other{{count} buttons or zippers that join}} a piece left out did not come.'**
  String duplicatedTrims(num count);

  /// No description provided for @errCancelled.
  ///
  /// In en, this message translates to:
  /// **'Stopped: nothing was changed.'**
  String get errCancelled;

  /// No description provided for @busyStop.
  ///
  /// In en, this message translates to:
  /// **'Stop'**
  String get busyStop;

  /// No description provided for @busyStep.
  ///
  /// In en, this message translates to:
  /// **'Working…'**
  String get busyStep;

  /// No description provided for @busySizes.
  ///
  /// In en, this message translates to:
  /// **'Drafting size {size} ({done} of {total})'**
  String busySizes(String size, int done, int total);

  /// No description provided for @busySizesStart.
  ///
  /// In en, this message translates to:
  /// **'Drafting every size ({total})'**
  String busySizesStart(int total);

  /// No description provided for @busyBodyFit.
  ///
  /// In en, this message translates to:
  /// **'Fitting the body to the measurements…'**
  String get busyBodyFit;

  /// No description provided for @busyDrape.
  ///
  /// In en, this message translates to:
  /// **'Placing the pieces around the body…'**
  String get busyDrape;

  /// No description provided for @busyExport.
  ///
  /// In en, this message translates to:
  /// **'Exporting…'**
  String get busyExport;

  /// No description provided for @busyMovement.
  ///
  /// In en, this message translates to:
  /// **'Simulating the movement…'**
  String get busyMovement;

  /// No description provided for @busyImport.
  ///
  /// In en, this message translates to:
  /// **'Reading the pattern…'**
  String get busyImport;

  /// No description provided for @busyOpening.
  ///
  /// In en, this message translates to:
  /// **'Opening the project'**
  String get busyOpening;

  /// No description provided for @busyTemplate.
  ///
  /// In en, this message translates to:
  /// **'Adding the template'**
  String get busyTemplate;

  /// No description provided for @busySizesTitle.
  ///
  /// In en, this message translates to:
  /// **'Setting the sizes'**
  String get busySizesTitle;

  /// No description provided for @busyBodyTitle.
  ///
  /// In en, this message translates to:
  /// **'Changing the body'**
  String get busyBodyTitle;

  /// No description provided for @busyDrapeTitle.
  ///
  /// In en, this message translates to:
  /// **'Starting the drape'**
  String get busyDrapeTitle;

  /// No description provided for @bodyFitting.
  ///
  /// In en, this message translates to:
  /// **'Fitting the body…'**
  String get bodyFitting;

  /// No description provided for @toolShapes.
  ///
  /// In en, this message translates to:
  /// **'Shapes'**
  String get toolShapes;

  /// No description provided for @toolEllipse.
  ///
  /// In en, this message translates to:
  /// **'Ellipse'**
  String get toolEllipse;

  /// No description provided for @toolEllipseHint.
  ///
  /// In en, this message translates to:
  /// **'A circle or an ellipse of the size you type'**
  String get toolEllipseHint;

  /// No description provided for @toolSector.
  ///
  /// In en, this message translates to:
  /// **'Circle skirt'**
  String get toolSector;

  /// No description provided for @toolSectorHint.
  ///
  /// In en, this message translates to:
  /// **'Ring pieces from the waist and the skirt\'s length'**
  String get toolSectorHint;

  /// No description provided for @toolArc.
  ///
  /// In en, this message translates to:
  /// **'Arc'**
  String get toolArc;

  /// No description provided for @toolArcHint.
  ///
  /// In en, this message translates to:
  /// **'Click an edge to make it a circular arc'**
  String get toolArcHint;

  /// No description provided for @toolGuide.
  ///
  /// In en, this message translates to:
  /// **'Construction line'**
  String get toolGuide;

  /// No description provided for @toolGuideHint.
  ///
  /// In en, this message translates to:
  /// **'Click two points: a line to draft against, never cut or sewn'**
  String get toolGuideHint;

  /// No description provided for @hintGuide.
  ///
  /// In en, this message translates to:
  /// **'Construction line: click two points · Esc cancels · V to stop'**
  String get hintGuide;

  /// No description provided for @toolDimension.
  ///
  /// In en, this message translates to:
  /// **'Dimension'**
  String get toolDimension;

  /// No description provided for @toolDimensionHint.
  ///
  /// In en, this message translates to:
  /// **'Click an edge, two corners or two edges, then where the dimension goes; type its value or a formula'**
  String get toolDimensionHint;

  /// No description provided for @hintDimension.
  ///
  /// In en, this message translates to:
  /// **'Dimension: click an edge (its length), a corner then another (the distance) or two edges (the angle) · V to stop'**
  String get hintDimension;

  /// No description provided for @hintDimensionPlace.
  ///
  /// In en, this message translates to:
  /// **'Dimension: click where it goes (between two corners, pull it above or beside them for a width or a height), then type its value · Esc cancels'**
  String get hintDimensionPlace;

  /// No description provided for @hintArc.
  ///
  /// In en, this message translates to:
  /// **'Arc: click an edge · V to stop'**
  String get hintArc;

  /// No description provided for @toastGuideAdded.
  ///
  /// In en, this message translates to:
  /// **'Construction line added.'**
  String get toastGuideAdded;

  /// No description provided for @symmetricHalf.
  ///
  /// In en, this message translates to:
  /// **'Half piece'**
  String get symmetricHalf;

  /// No description provided for @symmetricHalfTip.
  ///
  /// In en, this message translates to:
  /// **'Draw half of a symmetric piece: the closing edge is the axis, the other half follows'**
  String get symmetricHalfTip;

  /// No description provided for @width.
  ///
  /// In en, this message translates to:
  /// **'Width'**
  String get width;

  /// No description provided for @height.
  ///
  /// In en, this message translates to:
  /// **'Height'**
  String get height;

  /// No description provided for @sectorWaist.
  ///
  /// In en, this message translates to:
  /// **'Waist'**
  String get sectorWaist;

  /// No description provided for @sectorLength.
  ///
  /// In en, this message translates to:
  /// **'Skirt length'**
  String get sectorLength;

  /// No description provided for @sectorFull.
  ///
  /// In en, this message translates to:
  /// **'Full'**
  String get sectorFull;

  /// No description provided for @sectorHalf.
  ///
  /// In en, this message translates to:
  /// **'Half'**
  String get sectorHalf;

  /// No description provided for @sectorQuarter.
  ///
  /// In en, this message translates to:
  /// **'Quarter'**
  String get sectorQuarter;

  /// No description provided for @sectorHint.
  ///
  /// In en, this message translates to:
  /// **'A full circle skirt is two half pieces, to sew at the sides.'**
  String get sectorHint;

  /// No description provided for @arcTitle.
  ///
  /// In en, this message translates to:
  /// **'Arc'**
  String get arcTitle;

  /// No description provided for @arcBulge.
  ///
  /// In en, this message translates to:
  /// **'Bulge'**
  String get arcBulge;

  /// No description provided for @arcHint.
  ///
  /// In en, this message translates to:
  /// **'How far the middle of the arc is from the straight line; negative curves inward.'**
  String get arcHint;

  /// No description provided for @constraints.
  ///
  /// In en, this message translates to:
  /// **'Constraints'**
  String get constraints;

  /// No description provided for @constraintsEmpty.
  ///
  /// In en, this message translates to:
  /// **'Pick a corner or an edge on the board (⌘-click a second one) to constrain it.'**
  String get constraintsEmpty;

  /// No description provided for @constraintsFreedom.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{Fully constrained} =1{1 degree of freedom left} other{{count} degrees of freedom left}}'**
  String constraintsFreedom(int count);

  /// No description provided for @constraintsRedundant.
  ///
  /// In en, this message translates to:
  /// **'Some constraints repeat others.'**
  String get constraintsRedundant;

  /// No description provided for @constraintBroken.
  ///
  /// In en, this message translates to:
  /// **'Does not hold'**
  String get constraintBroken;

  /// A constraint or a dimension on the board, by its kind.
  ///
  /// In en, this message translates to:
  /// **'{kind, select, fixed{Fixed} coincident{Joined} horizontal{Horizontal} vertical{Vertical} parallel{Parallel} perpendicular{Square} tangent{Smooth} equal_length{Same length} on_edge{On the edge} distance{Distance} width{Width} height{Height} length{Length} angle{Angle} on_guide{On the line} notch_distance{Notch distance} guide_distance{Distance to the line} other{{kind}}}'**
  String constraintKind(String kind);

  /// No description provided for @barHint.
  ///
  /// In en, this message translates to:
  /// **'Pick corners, edges, notches or construction lines on the board (⇧- or ⌘-click adds one) to constrain them, or open a tool and click what it goes on.'**
  String get barHint;

  /// No description provided for @barCorners.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 corner} other{{count} corners}}'**
  String barCorners(int count);

  /// No description provided for @barEdges.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 edge} other{{count} edges}}'**
  String barEdges(int count);

  /// No description provided for @barNotches.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 notch} other{{count} notches}}'**
  String barNotches(int count);

  /// No description provided for @barLines.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 line} other{{count} lines}}'**
  String barLines(int count);

  /// No description provided for @barFixedHint.
  ///
  /// In en, this message translates to:
  /// **'The corner stays where it is when the drawing is solved.'**
  String get barFixedHint;

  /// No description provided for @barSmoothHint.
  ///
  /// In en, this message translates to:
  /// **'No corner: the outline passes smoothly through the point.'**
  String get barSmoothHint;

  /// No description provided for @barCornerHint.
  ///
  /// In en, this message translates to:
  /// **'A corner again: the two edges no longer line up.'**
  String get barCornerHint;

  /// No description provided for @barRemovePointHint.
  ///
  /// In en, this message translates to:
  /// **'Remove the corner; its two edges become one.'**
  String get barRemovePointHint;

  /// No description provided for @barWidthHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the distance across between the two corners, then type it.'**
  String get barWidthHint;

  /// No description provided for @barHeightHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the distance up and down between the two corners, then type it.'**
  String get barHeightHint;

  /// No description provided for @barDistanceHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the straight distance between the two corners, then type it.'**
  String get barDistanceHint;

  /// No description provided for @barJoinedHint.
  ///
  /// In en, this message translates to:
  /// **'The two corners at the same place (on two pieces, usually).'**
  String get barJoinedHint;

  /// No description provided for @barLengthHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the edge\'s length along its curve, then type it.'**
  String get barLengthHint;

  /// No description provided for @barHorizontalHint.
  ///
  /// In en, this message translates to:
  /// **'The edge\'s ends at the same height.'**
  String get barHorizontalHint;

  /// No description provided for @barVerticalHint.
  ///
  /// In en, this message translates to:
  /// **'The edge\'s ends one above the other.'**
  String get barVerticalHint;

  /// No description provided for @barAngleHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the angle between the two edges, then type it.'**
  String get barAngleHint;

  /// No description provided for @barSameLengthHint.
  ///
  /// In en, this message translates to:
  /// **'The edges as long as the first one picked.'**
  String get barSameLengthHint;

  /// No description provided for @barParallelHint.
  ///
  /// In en, this message translates to:
  /// **'The edges parallel to the first one picked.'**
  String get barParallelHint;

  /// No description provided for @barSquareHint.
  ///
  /// In en, this message translates to:
  /// **'The two edges at right angles.'**
  String get barSquareHint;

  /// No description provided for @barOnEdgeHint.
  ///
  /// In en, this message translates to:
  /// **'The corner on the edge (on its line, extended, for a straight edge).'**
  String get barOnEdgeHint;

  /// No description provided for @barNotchStart.
  ///
  /// In en, this message translates to:
  /// **'From the start'**
  String get barNotchStart;

  /// No description provided for @barNotchStartHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the notch\'s distance along its edge from the edge\'s start; the distance holds when the edge changes.'**
  String get barNotchStartHint;

  /// No description provided for @barNotchEnd.
  ///
  /// In en, this message translates to:
  /// **'From the end'**
  String get barNotchEnd;

  /// No description provided for @barNotchEndHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the notch\'s distance along its edge from the edge\'s end; the distance holds when the edge changes.'**
  String get barNotchEndHint;

  /// No description provided for @barRemoveNotch.
  ///
  /// In en, this message translates to:
  /// **'Remove notch'**
  String get barRemoveNotch;

  /// No description provided for @barRemoveNotchHint.
  ///
  /// In en, this message translates to:
  /// **'Remove the notch.'**
  String get barRemoveNotchHint;

  /// No description provided for @barGuideDistanceHint.
  ///
  /// In en, this message translates to:
  /// **'Dimension the corner\'s distance from the line, then type it; moving the line moves the corner.'**
  String get barGuideDistanceHint;

  /// No description provided for @barOnGuideHint.
  ///
  /// In en, this message translates to:
  /// **'The corner on the line; moving the line moves the corner.'**
  String get barOnGuideHint;

  /// No description provided for @barLevel.
  ///
  /// In en, this message translates to:
  /// **'Level'**
  String get barLevel;

  /// No description provided for @barLevelHint.
  ///
  /// In en, this message translates to:
  /// **'Turn the line about its first end so that it is level.'**
  String get barLevelHint;

  /// No description provided for @barUpright.
  ///
  /// In en, this message translates to:
  /// **'Upright'**
  String get barUpright;

  /// No description provided for @barUprightHint.
  ///
  /// In en, this message translates to:
  /// **'Turn the line about its first end so that it is upright.'**
  String get barUprightHint;

  /// No description provided for @barRemoveLine.
  ///
  /// In en, this message translates to:
  /// **'Remove line'**
  String get barRemoveLine;

  /// No description provided for @barRemoveLineHint.
  ///
  /// In en, this message translates to:
  /// **'Remove the construction line (and its constraints).'**
  String get barRemoveLineHint;

  /// No description provided for @barRotateHint.
  ///
  /// In en, this message translates to:
  /// **'Turn the piece by an angle you type. Its frame\'s round handle turns it by hand.'**
  String get barRotateHint;

  /// No description provided for @barScaleHint.
  ///
  /// In en, this message translates to:
  /// **'Make the piece wider or taller by a percentage. Its frame\'s corners scale it by hand.'**
  String get barScaleHint;

  /// No description provided for @barMirrorHint.
  ///
  /// In en, this message translates to:
  /// **'Add a mirrored copy that follows this piece.'**
  String get barMirrorHint;

  /// No description provided for @barJoinHint.
  ///
  /// In en, this message translates to:
  /// **'Merge another piece into the one you keep.'**
  String get barJoinHint;

  /// No description provided for @barCutOutHint.
  ///
  /// In en, this message translates to:
  /// **'Cut another piece’s shape out of the one you keep.'**
  String get barCutOutHint;

  /// No description provided for @barDeleteHint.
  ///
  /// In en, this message translates to:
  /// **'Delete the piece.'**
  String get barDeleteHint;

  /// No description provided for @barNothing.
  ///
  /// In en, this message translates to:
  /// **'Nothing picked'**
  String get barNothing;

  /// No description provided for @barShortRotate.
  ///
  /// In en, this message translates to:
  /// **'Rotate'**
  String get barShortRotate;

  /// No description provided for @barShortScale.
  ///
  /// In en, this message translates to:
  /// **'Scale'**
  String get barShortScale;

  /// No description provided for @barShortFromStart.
  ///
  /// In en, this message translates to:
  /// **'From start'**
  String get barShortFromStart;

  /// No description provided for @barShortFromEnd.
  ///
  /// In en, this message translates to:
  /// **'From end'**
  String get barShortFromEnd;

  /// No description provided for @barDeleteAllHint.
  ///
  /// In en, this message translates to:
  /// **'Delete the selected pieces.'**
  String get barDeleteAllHint;

  /// No description provided for @dimensionRename.
  ///
  /// In en, this message translates to:
  /// **'Name: formulas can use this dimension'**
  String get dimensionRename;

  /// No description provided for @dimensionNameTitle.
  ///
  /// In en, this message translates to:
  /// **'Name of the dimension'**
  String get dimensionNameTitle;

  /// No description provided for @dimensionNameHelp.
  ///
  /// In en, this message translates to:
  /// **'Letters, digits and _, starting with a letter. Formulas then use it like a variable: a sleeve cap\'s length can be \"armhole + 1.5 cm\". Empty: no name.'**
  String get dimensionNameHelp;

  /// No description provided for @constrain.
  ///
  /// In en, this message translates to:
  /// **'Constrain'**
  String get constrain;

  /// No description provided for @removeConstraint.
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get removeConstraint;

  /// No description provided for @pointSmooth.
  ///
  /// In en, this message translates to:
  /// **'Smooth'**
  String get pointSmooth;

  /// No description provided for @pointCorner.
  ///
  /// In en, this message translates to:
  /// **'Corner'**
  String get pointCorner;

  /// No description provided for @pointRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove point'**
  String get pointRemove;

  /// No description provided for @symmetricPiece.
  ///
  /// In en, this message translates to:
  /// **'Symmetric piece'**
  String get symmetricPiece;

  /// No description provided for @unlinkHalves.
  ///
  /// In en, this message translates to:
  /// **'Separate halves'**
  String get unlinkHalves;

  /// No description provided for @unfold.
  ///
  /// In en, this message translates to:
  /// **'Unfold here'**
  String get unfold;

  /// No description provided for @makeArc.
  ///
  /// In en, this message translates to:
  /// **'Arc'**
  String get makeArc;

  /// What a point snapped to on the board.
  ///
  /// In en, this message translates to:
  /// **'{kind, select, perpendicular{Square} parallel{Parallel} point{Point} midpoint{Middle} crossing{Crossing} edge{On edge} guide{On line} axis{On axis} horizontal{Level} vertical{Aligned} other{{kind}}}'**
  String snapKind(String kind);

  /// No description provided for @errDerived.
  ///
  /// In en, this message translates to:
  /// **'This part follows the drawn half or the original piece: edit that one.'**
  String get errDerived;

  /// No description provided for @errUnsolvable.
  ///
  /// In en, this message translates to:
  /// **'These constraints cannot all hold: nothing was changed.'**
  String get errUnsolvable;

  /// No description provided for @errSymmetric.
  ///
  /// In en, this message translates to:
  /// **'A symmetric piece: separate its halves first.'**
  String get errSymmetric;

  /// No description provided for @errNotStraight.
  ///
  /// In en, this message translates to:
  /// **'This needs a straight edge.'**
  String get errNotStraight;

  /// No description provided for @errDuplicate.
  ///
  /// In en, this message translates to:
  /// **'Already constrained this way.'**
  String get errDuplicate;

  /// No description provided for @formulaTip.
  ///
  /// In en, this message translates to:
  /// **'Formula: compute this value from the body\'s measurements'**
  String get formulaTip;

  /// No description provided for @formulaTitle.
  ///
  /// In en, this message translates to:
  /// **'Formula'**
  String get formulaTitle;

  /// No description provided for @formulaHelp.
  ///
  /// In en, this message translates to:
  /// **'Measurements: height, bust, waist, hips. Units: mm, cm, in. + − × ÷, min, max. Your variables too. Empty: the value stays as it is.'**
  String get formulaHelp;

  /// No description provided for @variables.
  ///
  /// In en, this message translates to:
  /// **'Variables'**
  String get variables;

  /// No description provided for @variablesHint.
  ///
  /// In en, this message translates to:
  /// **'Names for formulas, like ease = 2 cm. Pieces with formulas redraw themselves for a new body and in every size.'**
  String get variablesHint;

  /// No description provided for @variable.
  ///
  /// In en, this message translates to:
  /// **'Variable'**
  String get variable;

  /// No description provided for @variableName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get variableName;

  /// No description provided for @variableAdd.
  ///
  /// In en, this message translates to:
  /// **'Add a variable'**
  String get variableAdd;

  /// No description provided for @errGradedByFormula.
  ///
  /// In en, this message translates to:
  /// **'This point is graded by formulas: change them instead.'**
  String get errGradedByFormula;

  /// No description provided for @errFormulaSyntax.
  ///
  /// In en, this message translates to:
  /// **'The formula cannot be read at character {at}.'**
  String errFormulaSyntax(String at);

  /// No description provided for @errFormulaUnknown.
  ///
  /// In en, this message translates to:
  /// **'“{name}” is neither a measurement nor a variable.'**
  String errFormulaUnknown(String name);

  /// No description provided for @errFormulaNoBody.
  ///
  /// In en, this message translates to:
  /// **'“{name}” needs the body’s measurements: set them first.'**
  String errFormulaNoBody(String name);

  /// No description provided for @errFormulaCycle.
  ///
  /// In en, this message translates to:
  /// **'“{name}” is computed from itself.'**
  String errFormulaCycle(String name);

  /// No description provided for @errTooLarge.
  ///
  /// In en, this message translates to:
  /// **'That would be too large or too far away: 100 m at most.'**
  String get errTooLarge;

  /// No description provided for @errTooMuchCloth.
  ///
  /// In en, this message translates to:
  /// **'The pieces placed are too large to simulate: make them smaller, or take some off the body.'**
  String get errTooMuchCloth;

  /// No description provided for @errTooManyPages.
  ///
  /// In en, this message translates to:
  /// **'The pattern would print on more than {limit} pages: make it smaller.'**
  String errTooManyPages(String limit);

  /// No description provided for @errFormulaUnit.
  ///
  /// In en, this message translates to:
  /// **'The units do not match (a length needs a unit, like 10 mm).'**
  String get errFormulaUnit;

  /// No description provided for @errFormulaDomain.
  ///
  /// In en, this message translates to:
  /// **'The formula has no value (a division by zero?).'**
  String get errFormulaDomain;

  /// No description provided for @errFormulaRange.
  ///
  /// In en, this message translates to:
  /// **'The formula gives {value}: too small for this dimension.'**
  String errFormulaRange(String value);

  /// No description provided for @errFormulaBadName.
  ///
  /// In en, this message translates to:
  /// **'“{name}” cannot name a variable: a letter, then letters, digits or _.'**
  String errFormulaBadName(String name);

  /// No description provided for @toolDetails.
  ///
  /// In en, this message translates to:
  /// **'Darts and pleats'**
  String get toolDetails;

  /// No description provided for @toolDart.
  ///
  /// In en, this message translates to:
  /// **'Dart'**
  String get toolDart;

  /// No description provided for @toolDartHint.
  ///
  /// In en, this message translates to:
  /// **'Click an edge where the dart goes: drawn, folded and sewn'**
  String get toolDartHint;

  /// No description provided for @toolPleat.
  ///
  /// In en, this message translates to:
  /// **'Pleat'**
  String get toolPleat;

  /// No description provided for @toolPleatHint.
  ///
  /// In en, this message translates to:
  /// **'Click an edge where the pleat starts: folded and sewn'**
  String get toolPleatHint;

  /// No description provided for @toolHole.
  ///
  /// In en, this message translates to:
  /// **'Hole'**
  String get toolHole;

  /// No description provided for @toolHoleHint.
  ///
  /// In en, this message translates to:
  /// **'Select a piece, then click the corners of a hole inside it'**
  String get toolHoleHint;

  /// No description provided for @hintDart.
  ///
  /// In en, this message translates to:
  /// **'Dart: click an edge where it goes · V to stop'**
  String get hintDart;

  /// No description provided for @hintPleat.
  ///
  /// In en, this message translates to:
  /// **'Pleat: click an edge where it starts · V to stop'**
  String get hintPleat;

  /// No description provided for @hintHole.
  ///
  /// In en, this message translates to:
  /// **'Hole: click its corners inside the selected piece, Enter to cut it · Esc cancels'**
  String get hintHole;

  /// No description provided for @toastHoleAdded.
  ///
  /// In en, this message translates to:
  /// **'Hole cut.'**
  String get toastHoleAdded;

  /// No description provided for @holeSelectFirst.
  ///
  /// In en, this message translates to:
  /// **'Select the piece to cut the hole in first.'**
  String get holeSelectFirst;

  /// No description provided for @dartWidth.
  ///
  /// In en, this message translates to:
  /// **'Width at the edge'**
  String get dartWidth;

  /// No description provided for @dartLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get dartLength;

  /// No description provided for @pleatDepth.
  ///
  /// In en, this message translates to:
  /// **'Depth'**
  String get pleatDepth;

  /// No description provided for @pleatStitched.
  ///
  /// In en, this message translates to:
  /// **'Stitched down'**
  String get pleatStitched;

  /// No description provided for @pleatCount.
  ///
  /// In en, this message translates to:
  /// **'Number'**
  String get pleatCount;

  /// No description provided for @pleatGap.
  ///
  /// In en, this message translates to:
  /// **'Gap between pleats'**
  String get pleatGap;

  /// No description provided for @pleatedLength.
  ///
  /// In en, this message translates to:
  /// **'The edge: {from}, {to} once pleated.'**
  String pleatedLength(Object from, Object to);

  /// No description provided for @errEdgeTooShort.
  ///
  /// In en, this message translates to:
  /// **'The edge is too short: {needed} needed, {left} left from there.'**
  String errEdgeTooShort(Object left, Object needed);

  /// No description provided for @pleatKnife.
  ///
  /// In en, this message translates to:
  /// **'Knife'**
  String get pleatKnife;

  /// No description provided for @pleatBox.
  ///
  /// In en, this message translates to:
  /// **'Box'**
  String get pleatBox;

  /// No description provided for @join.
  ///
  /// In en, this message translates to:
  /// **'Join'**
  String get join;

  /// No description provided for @cutOut.
  ///
  /// In en, this message translates to:
  /// **'Cut out'**
  String get cutOut;

  /// No description provided for @ease.
  ///
  /// In en, this message translates to:
  /// **'Ease'**
  String get ease;

  /// No description provided for @errOverlaps.
  ///
  /// In en, this message translates to:
  /// **'This stretch is already sewn.'**
  String get errOverlaps;

  /// No description provided for @errNotWholeEdges.
  ///
  /// In en, this message translates to:
  /// **'This works on seams between two whole edges.'**
  String get errNotWholeEdges;

  /// No description provided for @errApart.
  ///
  /// In en, this message translates to:
  /// **'The result would be several pieces, or nothing.'**
  String get errApart;

  /// No description provided for @errHasHoles.
  ///
  /// In en, this message translates to:
  /// **'This piece has holes: fill them first.'**
  String get errHasHoles;

  /// No description provided for @rotatePiece.
  ///
  /// In en, this message translates to:
  /// **'Rotate'**
  String get rotatePiece;

  /// No description provided for @rotatePieceHint.
  ///
  /// In en, this message translates to:
  /// **'Counter-clockwise; a negative angle turns the other way.'**
  String get rotatePieceHint;

  /// No description provided for @rotateAngle.
  ///
  /// In en, this message translates to:
  /// **'Angle'**
  String get rotateAngle;

  /// No description provided for @scalePiece.
  ///
  /// In en, this message translates to:
  /// **'Scale'**
  String get scalePiece;

  /// No description provided for @scaleAcross.
  ///
  /// In en, this message translates to:
  /// **'Across'**
  String get scaleAcross;

  /// No description provided for @scaleUpDown.
  ///
  /// In en, this message translates to:
  /// **'Up and down'**
  String get scaleUpDown;

  /// No description provided for @errConstrained.
  ///
  /// In en, this message translates to:
  /// **'This piece has dimensions or constraints that would no longer hold: remove them first.'**
  String get errConstrained;

  /// No description provided for @errNotJoined.
  ///
  /// In en, this message translates to:
  /// **'These edges do not follow each other on one piece.'**
  String get errNotJoined;

  /// No description provided for @close.
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get close;

  /// No description provided for @marker.
  ///
  /// In en, this message translates to:
  /// **'Marker'**
  String get marker;

  /// No description provided for @exportMarker.
  ///
  /// In en, this message translates to:
  /// **'Marker: the pieces laid out on the fabric…'**
  String get exportMarker;

  /// No description provided for @markerHint.
  ///
  /// In en, this message translates to:
  /// **'The pieces, with their seam allowances, laid out on the fabric along its grain. Pick the sizes to cut and the fabric\'s width: you get the length to buy and its cost.'**
  String get markerHint;

  /// No description provided for @markerGarment.
  ///
  /// In en, this message translates to:
  /// **'Garment'**
  String get markerGarment;

  /// No description provided for @markerSizes.
  ///
  /// In en, this message translates to:
  /// **'Sizes to cut'**
  String get markerSizes;

  /// No description provided for @markerWidth.
  ///
  /// In en, this message translates to:
  /// **'Fabric width'**
  String get markerWidth;

  /// No description provided for @markerLayOut.
  ///
  /// In en, this message translates to:
  /// **'Lay out'**
  String get markerLayOut;

  /// No description provided for @markerLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get markerLength;

  /// No description provided for @markerEfficiency.
  ///
  /// In en, this message translates to:
  /// **'Fabric used'**
  String get markerEfficiency;

  /// No description provided for @markerYardage.
  ///
  /// In en, this message translates to:
  /// **'To buy'**
  String get markerYardage;

  /// No description provided for @markerCost.
  ///
  /// In en, this message translates to:
  /// **'Cost'**
  String get markerCost;

  /// No description provided for @markerNoPrice.
  ///
  /// In en, this message translates to:
  /// **'Give the fabric a price per metre (the garment\'s Buying tab) to see the cost.'**
  String get markerNoPrice;

  /// No description provided for @markerSaveSvg.
  ///
  /// In en, this message translates to:
  /// **'Save SVG'**
  String get markerSaveSvg;

  /// No description provided for @markerSavePdf.
  ///
  /// In en, this message translates to:
  /// **'Save PDF'**
  String get markerSavePdf;

  /// No description provided for @tpDecimal.
  ///
  /// In en, this message translates to:
  /// **'.'**
  String get tpDecimal;

  /// No description provided for @tpSizes.
  ///
  /// In en, this message translates to:
  /// **'Sizes'**
  String get tpSizes;

  /// No description provided for @tpSample.
  ///
  /// In en, this message translates to:
  /// **'sample'**
  String get tpSample;

  /// No description provided for @tpViews.
  ///
  /// In en, this message translates to:
  /// **'Views'**
  String get tpViews;

  /// No description provided for @tpFront.
  ///
  /// In en, this message translates to:
  /// **'Front'**
  String get tpFront;

  /// No description provided for @tpBack.
  ///
  /// In en, this message translates to:
  /// **'Back'**
  String get tpBack;

  /// No description provided for @tpColourways.
  ///
  /// In en, this message translates to:
  /// **'Colourways'**
  String get tpColourways;

  /// No description provided for @tpMaterials.
  ///
  /// In en, this message translates to:
  /// **'Bill of materials'**
  String get tpMaterials;

  /// No description provided for @tpFabrics.
  ///
  /// In en, this message translates to:
  /// **'Fabrics'**
  String get tpFabrics;

  /// No description provided for @tpGarment.
  ///
  /// In en, this message translates to:
  /// **'Garment'**
  String get tpGarment;

  /// No description provided for @tpFabric.
  ///
  /// In en, this message translates to:
  /// **'Fabric'**
  String get tpFabric;

  /// No description provided for @tpColour.
  ///
  /// In en, this message translates to:
  /// **'Colour'**
  String get tpColour;

  /// No description provided for @tpWeight.
  ///
  /// In en, this message translates to:
  /// **'Weight (g/m²)'**
  String get tpWeight;

  /// No description provided for @tpWidth.
  ///
  /// In en, this message translates to:
  /// **'Width (cm)'**
  String get tpWidth;

  /// No description provided for @tpPrice.
  ///
  /// In en, this message translates to:
  /// **'Price per metre'**
  String get tpPrice;

  /// No description provided for @tpConsumption.
  ///
  /// In en, this message translates to:
  /// **'Fabric per garment (m)'**
  String get tpConsumption;

  /// No description provided for @tpCost.
  ///
  /// In en, this message translates to:
  /// **'Cost per garment'**
  String get tpCost;

  /// No description provided for @tpConsumptionBySize.
  ///
  /// In en, this message translates to:
  /// **'Fabric per garment by size (m)'**
  String get tpConsumptionBySize;

  /// No description provided for @tpTrims.
  ///
  /// In en, this message translates to:
  /// **'Trims'**
  String get tpTrims;

  /// No description provided for @tpNoTrims.
  ///
  /// In en, this message translates to:
  /// **'No trims.'**
  String get tpNoTrims;

  /// No description provided for @tpMeasurements.
  ///
  /// In en, this message translates to:
  /// **'Measurements'**
  String get tpMeasurements;

  /// No description provided for @tpSizeChart.
  ///
  /// In en, this message translates to:
  /// **'Size chart (body, cm)'**
  String get tpSizeChart;

  /// No description provided for @tpSize.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get tpSize;

  /// No description provided for @tpHeight.
  ///
  /// In en, this message translates to:
  /// **'Height'**
  String get tpHeight;

  /// No description provided for @tpBust.
  ///
  /// In en, this message translates to:
  /// **'Bust'**
  String get tpBust;

  /// No description provided for @tpWaist.
  ///
  /// In en, this message translates to:
  /// **'Waist'**
  String get tpWaist;

  /// No description provided for @tpHips.
  ///
  /// In en, this message translates to:
  /// **'Hips'**
  String get tpHips;

  /// No description provided for @tpPieces.
  ///
  /// In en, this message translates to:
  /// **'Pieces'**
  String get tpPieces;

  /// No description provided for @tpPiece.
  ///
  /// In en, this message translates to:
  /// **'Piece'**
  String get tpPiece;

  /// No description provided for @tpLength.
  ///
  /// In en, this message translates to:
  /// **'Length (cm)'**
  String get tpLength;

  /// No description provided for @tpPieceWidth.
  ///
  /// In en, this message translates to:
  /// **'Width (cm)'**
  String get tpPieceWidth;

  /// No description provided for @tpPerimeter.
  ///
  /// In en, this message translates to:
  /// **'Sewing line (cm)'**
  String get tpPerimeter;

  /// No description provided for @tpArea.
  ///
  /// In en, this message translates to:
  /// **'Area (cm²)'**
  String get tpArea;

  /// No description provided for @tpCutArea.
  ///
  /// In en, this message translates to:
  /// **'Cut area (cm²)'**
  String get tpCutArea;

  /// No description provided for @tpAllowance.
  ///
  /// In en, this message translates to:
  /// **'Allowance (mm)'**
  String get tpAllowance;

  /// No description provided for @tpMass.
  ///
  /// In en, this message translates to:
  /// **'Mass (g)'**
  String get tpMass;

  /// No description provided for @tpPiecesBySize.
  ///
  /// In en, this message translates to:
  /// **'Pieces by size: length x width (cm)'**
  String get tpPiecesBySize;

  /// No description provided for @tpPattern.
  ///
  /// In en, this message translates to:
  /// **'Pattern'**
  String get tpPattern;

  /// No description provided for @tpSewing.
  ///
  /// In en, this message translates to:
  /// **'Sewing notes'**
  String get tpSewing;

  /// No description provided for @tpSeams.
  ///
  /// In en, this message translates to:
  /// **'Seams'**
  String get tpSeams;

  /// No description provided for @tpSideA.
  ///
  /// In en, this message translates to:
  /// **'Side A'**
  String get tpSideA;

  /// No description provided for @tpSideB.
  ///
  /// In en, this message translates to:
  /// **'Side B'**
  String get tpSideB;

  /// No description provided for @tpLengthA.
  ///
  /// In en, this message translates to:
  /// **'Length A (mm)'**
  String get tpLengthA;

  /// No description provided for @tpLengthB.
  ///
  /// In en, this message translates to:
  /// **'Length B (mm)'**
  String get tpLengthB;

  /// No description provided for @tpEase.
  ///
  /// In en, this message translates to:
  /// **'Ease (mm)'**
  String get tpEase;

  /// No description provided for @tpGathered.
  ///
  /// In en, this message translates to:
  /// **'Gathered'**
  String get tpGathered;

  /// No description provided for @tpYes.
  ///
  /// In en, this message translates to:
  /// **'yes'**
  String get tpYes;

  /// No description provided for @tpNoSeams.
  ///
  /// In en, this message translates to:
  /// **'No seams yet.'**
  String get tpNoSeams;

  /// No description provided for @tpNotes.
  ///
  /// In en, this message translates to:
  /// **'Notes'**
  String get tpNotes;

  /// No description provided for @exportTechpack.
  ///
  /// In en, this message translates to:
  /// **'Tech pack (PDF)…'**
  String get exportTechpack;

  /// No description provided for @exportProjector.
  ///
  /// In en, this message translates to:
  /// **'Projector: the pattern at 1:1…'**
  String get exportProjector;

  /// No description provided for @techpackLetter.
  ///
  /// In en, this message translates to:
  /// **'Letter pages'**
  String get techpackLetter;

  /// No description provided for @garmentNotes.
  ///
  /// In en, this message translates to:
  /// **'Notes'**
  String get garmentNotes;

  /// No description provided for @garmentNotesHint.
  ///
  /// In en, this message translates to:
  /// **'Sewing and finishing notes, printed in the tech pack'**
  String get garmentNotesHint;

  /// No description provided for @projectorHelp.
  ///
  /// In en, this message translates to:
  /// **'Drag or use the arrow keys to bring the pattern under the projector (Shift: {step}). Home: back to the middle. M: mirror · R: turn · I: contrast · C: calibrate · Esc: close.'**
  String projectorHelp(String step);

  /// No description provided for @projectorCalibrate.
  ///
  /// In en, this message translates to:
  /// **'Calibrate'**
  String get projectorCalibrate;

  /// No description provided for @projectorMirror.
  ///
  /// In en, this message translates to:
  /// **'Mirror'**
  String get projectorMirror;

  /// No description provided for @projectorTurn.
  ///
  /// In en, this message translates to:
  /// **'Turn'**
  String get projectorTurn;

  /// No description provided for @projectorContrast.
  ///
  /// In en, this message translates to:
  /// **'Contrast'**
  String get projectorContrast;

  /// No description provided for @projectorCalibrateHint.
  ///
  /// In en, this message translates to:
  /// **'The square below should be {side} a side on the table. Measure its sides with a ruler and type them in.'**
  String projectorCalibrateHint(String side);

  /// No description provided for @projectorMeasuredWidth.
  ///
  /// In en, this message translates to:
  /// **'Width measured'**
  String get projectorMeasuredWidth;

  /// No description provided for @projectorMeasuredHeight.
  ///
  /// In en, this message translates to:
  /// **'Height measured'**
  String get projectorMeasuredHeight;

  /// No description provided for @projectorApply.
  ///
  /// In en, this message translates to:
  /// **'Apply'**
  String get projectorApply;

  /// No description provided for @projectorReset.
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get projectorReset;

  /// No description provided for @projectorNothing.
  ///
  /// In en, this message translates to:
  /// **'No piece to project.'**
  String get projectorNothing;

  /// No description provided for @fabricBought.
  ///
  /// In en, this message translates to:
  /// **'As bought'**
  String get fabricBought;

  /// No description provided for @fabricWeight.
  ///
  /// In en, this message translates to:
  /// **'Weight'**
  String get fabricWeight;

  /// No description provided for @fabricWidth.
  ///
  /// In en, this message translates to:
  /// **'Width'**
  String get fabricWidth;

  /// No description provided for @fabricPrice.
  ///
  /// In en, this message translates to:
  /// **'Price / m'**
  String get fabricPrice;

  /// No description provided for @cutArea.
  ///
  /// In en, this message translates to:
  /// **'Cut area'**
  String get cutArea;

  /// No description provided for @pieceMass.
  ///
  /// In en, this message translates to:
  /// **'Mass'**
  String get pieceMass;

  /// No description provided for @errMarkerTooNarrow.
  ///
  /// In en, this message translates to:
  /// **'A piece is wider than the fabric: choose a wider fabric.'**
  String get errMarkerTooNarrow;

  /// No description provided for @errLineOutside.
  ///
  /// In en, this message translates to:
  /// **'A line drawn on a piece now leaves it: move it back inside the piece, or delete it.'**
  String get errLineOutside;

  /// No description provided for @garmentTotals.
  ///
  /// In en, this message translates to:
  /// **'{pieces, plural, =1{1 piece} other{{pieces} pieces}} · {area} of fabric cut · {mass} g'**
  String garmentTotals(int pieces, String area, String mass);

  /// No description provided for @fitTip.
  ///
  /// In en, this message translates to:
  /// **'Show the garment in plain grey, or where it is tight'**
  String get fitTip;

  /// No description provided for @fitOff.
  ///
  /// In en, this message translates to:
  /// **'Fabric colours'**
  String get fitOff;

  /// No description provided for @viewGrey.
  ///
  /// In en, this message translates to:
  /// **'Plain grey'**
  String get viewGrey;

  /// No description provided for @fitStrain.
  ///
  /// In en, this message translates to:
  /// **'Strain'**
  String get fitStrain;

  /// No description provided for @fitGap.
  ///
  /// In en, this message translates to:
  /// **'Gap to the body'**
  String get fitGap;

  /// No description provided for @fitStrainTitle.
  ///
  /// In en, this message translates to:
  /// **'Strain: stretch beyond the pattern'**
  String get fitStrainTitle;

  /// No description provided for @fitGapTitle.
  ///
  /// In en, this message translates to:
  /// **'Gap to the body'**
  String get fitGapTitle;

  /// No description provided for @fitLoose.
  ///
  /// In en, this message translates to:
  /// **'loose'**
  String get fitLoose;

  /// No description provided for @fitTight.
  ///
  /// In en, this message translates to:
  /// **'tight'**
  String get fitTight;

  /// No description provided for @fitTightest.
  ///
  /// In en, this message translates to:
  /// **'Tightest: {value} on {piece}'**
  String fitTightest(String value, String piece);

  /// No description provided for @toolTape.
  ///
  /// In en, this message translates to:
  /// **'Tape measure'**
  String get toolTape;

  /// No description provided for @toolTapeHint.
  ///
  /// In en, this message translates to:
  /// **'Click on the 3D garment: its circumference there, the body\'s and the ease; or a length between two points'**
  String get toolTapeHint;

  /// No description provided for @hintTape.
  ///
  /// In en, this message translates to:
  /// **'Tape measure: click on the 3D garment to measure around it there, or two points for a length · drag to turn the view · V to stop'**
  String get hintTape;

  /// No description provided for @tapeHint.
  ///
  /// In en, this message translates to:
  /// **'Click on the draped garment.'**
  String get tapeHint;

  /// No description provided for @tapeClose.
  ///
  /// In en, this message translates to:
  /// **'Put the tape away'**
  String get tapeClose;

  /// No description provided for @tapeHeight.
  ///
  /// In en, this message translates to:
  /// **'Height'**
  String get tapeHeight;

  /// No description provided for @tapeGarment.
  ///
  /// In en, this message translates to:
  /// **'Garment'**
  String get tapeGarment;

  /// No description provided for @tapeBody.
  ///
  /// In en, this message translates to:
  /// **'Body'**
  String get tapeBody;

  /// No description provided for @tapeEase.
  ///
  /// In en, this message translates to:
  /// **'Ease'**
  String get tapeEase;

  /// No description provided for @tapeGap.
  ///
  /// In en, this message translates to:
  /// **'Gap here'**
  String get tapeGap;

  /// No description provided for @tapeOpen.
  ///
  /// In en, this message translates to:
  /// **'The garment does not go all round here: no ease.'**
  String get tapeOpen;

  /// No description provided for @tapeRound.
  ///
  /// In en, this message translates to:
  /// **'Round'**
  String get tapeRound;

  /// No description provided for @tapeLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get tapeLength;

  /// No description provided for @tapeFirstPoint.
  ///
  /// In en, this message translates to:
  /// **'Click the first point on the draped garment.'**
  String get tapeFirstPoint;

  /// No description provided for @tapeSecondPoint.
  ///
  /// In en, this message translates to:
  /// **'Click the second point.'**
  String get tapeSecondPoint;

  /// No description provided for @tapeAlong.
  ///
  /// In en, this message translates to:
  /// **'Along the cloth'**
  String get tapeAlong;

  /// No description provided for @tapeTaut.
  ///
  /// In en, this message translates to:
  /// **'Tape pulled taut'**
  String get tapeTaut;

  /// No description provided for @tapeStraight.
  ///
  /// In en, this message translates to:
  /// **'Straight'**
  String get tapeStraight;

  /// No description provided for @tapeNotJoined.
  ///
  /// In en, this message translates to:
  /// **'The cloth does not join these points: straight only.'**
  String get tapeNotJoined;

  /// No description provided for @printTitle.
  ///
  /// In en, this message translates to:
  /// **'Print'**
  String get printTitle;

  /// No description provided for @printHint.
  ///
  /// In en, this message translates to:
  /// **'Lies along each piece\'s grainline, at its real size.'**
  String get printHint;

  /// No description provided for @printNone.
  ///
  /// In en, this message translates to:
  /// **'No print'**
  String get printNone;

  /// No description provided for @printStripes.
  ///
  /// In en, this message translates to:
  /// **'Stripes'**
  String get printStripes;

  /// No description provided for @printGingham.
  ///
  /// In en, this message translates to:
  /// **'Gingham'**
  String get printGingham;

  /// No description provided for @printDots.
  ///
  /// In en, this message translates to:
  /// **'Dots'**
  String get printDots;

  /// No description provided for @printTwill.
  ///
  /// In en, this message translates to:
  /// **'Twill'**
  String get printTwill;

  /// No description provided for @printImage.
  ///
  /// In en, this message translates to:
  /// **'Your image (PNG, JPEG)…'**
  String get printImage;

  /// No description provided for @printImages.
  ///
  /// In en, this message translates to:
  /// **'Images'**
  String get printImages;

  /// No description provided for @printMissing.
  ///
  /// In en, this message translates to:
  /// **'The image cannot be read: the plain colour is shown.'**
  String get printMissing;

  /// No description provided for @printWidth.
  ///
  /// In en, this message translates to:
  /// **'Repeat width'**
  String get printWidth;

  /// No description provided for @printAngle.
  ///
  /// In en, this message translates to:
  /// **'Angle to the grain'**
  String get printAngle;

  /// No description provided for @laceTitle.
  ///
  /// In en, this message translates to:
  /// **'Lace motif'**
  String get laceTitle;

  /// No description provided for @laceHint.
  ///
  /// In en, this message translates to:
  /// **'Open where the motif is: the skin or the lining shows there. Your image is open where it is transparent, or else where it is black.'**
  String get laceHint;

  /// No description provided for @laceFloral.
  ///
  /// In en, this message translates to:
  /// **'Flowers'**
  String get laceFloral;

  /// No description provided for @reliefTitle.
  ///
  /// In en, this message translates to:
  /// **'Relief'**
  String get reliefTitle;

  /// No description provided for @reliefHint.
  ///
  /// In en, this message translates to:
  /// **'The threads\' bumps, seen up close and in photos.'**
  String get reliefHint;

  /// No description provided for @reliefFabric.
  ///
  /// In en, this message translates to:
  /// **'Fabric\'s ({weave})'**
  String reliefFabric(String weave);

  /// No description provided for @reliefPlain.
  ///
  /// In en, this message translates to:
  /// **'Plain weave'**
  String get reliefPlain;

  /// No description provided for @reliefTwill.
  ///
  /// In en, this message translates to:
  /// **'Twill'**
  String get reliefTwill;

  /// No description provided for @reliefSatin.
  ///
  /// In en, this message translates to:
  /// **'Satin'**
  String get reliefSatin;

  /// No description provided for @reliefKnit.
  ///
  /// In en, this message translates to:
  /// **'Knit'**
  String get reliefKnit;

  /// No description provided for @reliefCorduroy.
  ///
  /// In en, this message translates to:
  /// **'Ribs'**
  String get reliefCorduroy;

  /// No description provided for @reliefFineGrain.
  ///
  /// In en, this message translates to:
  /// **'Fine grain'**
  String get reliefFineGrain;

  /// No description provided for @reliefPebbled.
  ///
  /// In en, this message translates to:
  /// **'Pebbled'**
  String get reliefPebbled;

  /// No description provided for @reliefNone.
  ///
  /// In en, this message translates to:
  /// **'Smooth'**
  String get reliefNone;

  /// No description provided for @reliefImages.
  ///
  /// In en, this message translates to:
  /// **'Your maps…'**
  String get reliefImages;

  /// No description provided for @reliefNormalPick.
  ///
  /// In en, this message translates to:
  /// **'Normal map (PNG, JPEG)'**
  String get reliefNormalPick;

  /// No description provided for @reliefRoughnessPick.
  ///
  /// In en, this message translates to:
  /// **'Roughness map (optional)'**
  String get reliefRoughnessPick;

  /// No description provided for @reliefStrength.
  ///
  /// In en, this message translates to:
  /// **'Strength'**
  String get reliefStrength;

  /// No description provided for @piecePrint.
  ///
  /// In en, this message translates to:
  /// **'Print on this piece'**
  String get piecePrint;

  /// No description provided for @piecePrintAcross.
  ///
  /// In en, this message translates to:
  /// **'Shift across'**
  String get piecePrintAcross;

  /// No description provided for @piecePrintUp.
  ///
  /// In en, this message translates to:
  /// **'Shift up'**
  String get piecePrintUp;

  /// No description provided for @piecePrintTurn.
  ///
  /// In en, this message translates to:
  /// **'Turn'**
  String get piecePrintTurn;

  /// No description provided for @pieceImages.
  ///
  /// In en, this message translates to:
  /// **'Images'**
  String get pieceImages;

  /// No description provided for @pieceImagesHint.
  ///
  /// In en, this message translates to:
  /// **'A logo or a motif on this piece only. A PNG\'s transparent parts show the cloth.'**
  String get pieceImagesHint;

  /// No description provided for @imageAdd.
  ///
  /// In en, this message translates to:
  /// **'Add an image…'**
  String get imageAdd;

  /// No description provided for @imageRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove this image'**
  String get imageRemove;

  /// No description provided for @imageWidth.
  ///
  /// In en, this message translates to:
  /// **'Width'**
  String get imageWidth;

  /// No description provided for @imageHeight.
  ///
  /// In en, this message translates to:
  /// **'Height'**
  String get imageHeight;

  /// No description provided for @imageAcross.
  ///
  /// In en, this message translates to:
  /// **'Middle, across'**
  String get imageAcross;

  /// No description provided for @imageUp.
  ///
  /// In en, this message translates to:
  /// **'Middle, up'**
  String get imageUp;

  /// No description provided for @imageMissing.
  ///
  /// In en, this message translates to:
  /// **'The image cannot be read: it is not shown.'**
  String get imageMissing;

  /// No description provided for @errTextureFormat.
  ///
  /// In en, this message translates to:
  /// **'This file is not a PNG or JPEG image.'**
  String get errTextureFormat;

  /// No description provided for @errTextureBad.
  ///
  /// In en, this message translates to:
  /// **'This image cannot be read.'**
  String get errTextureBad;

  /// No description provided for @errTextureTooLarge.
  ///
  /// In en, this message translates to:
  /// **'This image is too large (16384 pixels a side at most).'**
  String get errTextureTooLarge;

  /// No description provided for @toolTrims.
  ///
  /// In en, this message translates to:
  /// **'Trims'**
  String get toolTrims;

  /// No description provided for @toolButton.
  ///
  /// In en, this message translates to:
  /// **'Button'**
  String get toolButton;

  /// No description provided for @toolButtonHint.
  ///
  /// In en, this message translates to:
  /// **'Click where the button goes, then where it buttons: the end of the buttonhole, on the piece that laps over'**
  String get toolButtonHint;

  /// No description provided for @toolZipper.
  ///
  /// In en, this message translates to:
  /// **'Zipper'**
  String get toolZipper;

  /// No description provided for @toolZipperHint.
  ///
  /// In en, this message translates to:
  /// **'Pick one side of the opening, then the other: one edge, or several across seams'**
  String get toolZipperHint;

  /// No description provided for @zipperSide.
  ///
  /// In en, this message translates to:
  /// **'One side'**
  String get zipperSide;

  /// No description provided for @zipperOtherSide.
  ///
  /// In en, this message translates to:
  /// **'Other side'**
  String get zipperOtherSide;

  /// No description provided for @zipperBottomLow.
  ///
  /// In en, this message translates to:
  /// **'Bottom stop below'**
  String get zipperBottomLow;

  /// No description provided for @zipperBottomHigh.
  ///
  /// In en, this message translates to:
  /// **'Bottom stop above'**
  String get zipperBottomHigh;

  /// No description provided for @zipperHint.
  ///
  /// In en, this message translates to:
  /// **'One side after the other. To run the zipper over several pieces, pick each edge it goes along: the pieces must be sewn together there, and stay so.'**
  String get zipperHint;

  /// No description provided for @zipperJoin.
  ///
  /// In en, this message translates to:
  /// **'Join with the zipper above'**
  String get zipperJoin;

  /// No description provided for @zipperUneven.
  ///
  /// In en, this message translates to:
  /// **'The seams are {gap} apart at the zipper.'**
  String zipperUneven(String gap);

  /// No description provided for @errZipperCloses.
  ///
  /// In en, this message translates to:
  /// **'This side goes all the way round: a zipper needs a bottom and a top.'**
  String get errZipperCloses;

  /// No description provided for @errZipperTwice.
  ///
  /// In en, this message translates to:
  /// **'The same edge is picked twice.'**
  String get errZipperTwice;

  /// No description provided for @errZippersApart.
  ///
  /// In en, this message translates to:
  /// **'These zippers are not end to end.'**
  String get errZippersApart;

  /// No description provided for @toastButtonAdded.
  ///
  /// In en, this message translates to:
  /// **'Button added.'**
  String get toastButtonAdded;

  /// No description provided for @toastZipperAdded.
  ///
  /// In en, this message translates to:
  /// **'Zipper added.'**
  String get toastZipperAdded;

  /// No description provided for @buttonClickPiece.
  ///
  /// In en, this message translates to:
  /// **'Click on a piece.'**
  String get buttonClickPiece;

  /// No description provided for @trimsTitle.
  ///
  /// In en, this message translates to:
  /// **'Buttons and zippers'**
  String get trimsTitle;

  /// No description provided for @trimButton.
  ///
  /// In en, this message translates to:
  /// **'Button · {size}'**
  String trimButton(String size);

  /// No description provided for @trimButtonhole.
  ///
  /// In en, this message translates to:
  /// **'Buttonhole · {size} button on {piece}'**
  String trimButtonhole(String size, String piece);

  /// No description provided for @trimButtoned.
  ///
  /// In en, this message translates to:
  /// **'Buttoned'**
  String get trimButtoned;

  /// No description provided for @trimZipper.
  ///
  /// In en, this message translates to:
  /// **'Zipper · {length}'**
  String trimZipper(String length);

  /// No description provided for @trimOpen.
  ///
  /// In en, this message translates to:
  /// **'Open'**
  String get trimOpen;

  /// No description provided for @buttonAll.
  ///
  /// In en, this message translates to:
  /// **'Button all'**
  String get buttonAll;

  /// No description provided for @unbuttonAll.
  ///
  /// In en, this message translates to:
  /// **'Unbutton all'**
  String get unbuttonAll;

  /// No description provided for @trimRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get trimRemove;

  /// No description provided for @tpTrim.
  ///
  /// In en, this message translates to:
  /// **'Trim'**
  String get tpTrim;

  /// No description provided for @tpTrimSize.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get tpTrimSize;

  /// No description provided for @tpQuantity.
  ///
  /// In en, this message translates to:
  /// **'Quantity'**
  String get tpQuantity;

  /// No description provided for @tpPlacement.
  ///
  /// In en, this message translates to:
  /// **'On'**
  String get tpPlacement;

  /// No description provided for @tpButton.
  ///
  /// In en, this message translates to:
  /// **'Button'**
  String get tpButton;

  /// No description provided for @tpZipper.
  ///
  /// In en, this message translates to:
  /// **'Zipper'**
  String get tpZipper;

  /// No description provided for @errOutsidePiece.
  ///
  /// In en, this message translates to:
  /// **'Put it inside the piece.'**
  String get errOutsidePiece;

  /// No description provided for @bodyMenuImport.
  ///
  /// In en, this message translates to:
  /// **'Import body…'**
  String get bodyMenuImport;

  /// No description provided for @bodyMenuCheck.
  ///
  /// In en, this message translates to:
  /// **'Check body…'**
  String get bodyMenuCheck;

  /// No description provided for @bodyMenuPoints.
  ///
  /// In en, this message translates to:
  /// **'Show arrangement points'**
  String get bodyMenuPoints;

  /// No description provided for @bodyMenuBuiltin.
  ///
  /// In en, this message translates to:
  /// **'Use the built-in body'**
  String get bodyMenuBuiltin;

  /// No description provided for @bodyFiles.
  ///
  /// In en, this message translates to:
  /// **'3D bodies (OBJ, glTF, GLB, PLY, STL)'**
  String get bodyFiles;

  /// No description provided for @bodyImported.
  ///
  /// In en, this message translates to:
  /// **'Body imported: check it before draping.'**
  String get bodyImported;

  /// No description provided for @bodyBuiltinBack.
  ///
  /// In en, this message translates to:
  /// **'Back to the built-in body.'**
  String get bodyBuiltinBack;

  /// No description provided for @bodyCheckTitle.
  ///
  /// In en, this message translates to:
  /// **'Check body'**
  String get bodyCheckTitle;

  /// No description provided for @bodyCheckSummary.
  ///
  /// In en, this message translates to:
  /// **'{file} · {triangles} triangles · {height} m tall'**
  String bodyCheckSummary(String file, String triangles, String height);

  /// No description provided for @bodyCheckReady.
  ///
  /// In en, this message translates to:
  /// **'It can be draped.'**
  String get bodyCheckReady;

  /// No description provided for @bodyCheckNotReady.
  ///
  /// In en, this message translates to:
  /// **'It cannot be draped yet: see below.'**
  String get bodyCheckNotReady;

  /// No description provided for @bodyCheckAllGood.
  ///
  /// In en, this message translates to:
  /// **'Nothing to fix.'**
  String get bodyCheckAllGood;

  /// No description provided for @bodyReading.
  ///
  /// In en, this message translates to:
  /// **'How the file is read'**
  String get bodyReading;

  /// No description provided for @bodyUnits.
  ///
  /// In en, this message translates to:
  /// **'Units'**
  String get bodyUnits;

  /// No description provided for @unitMetres.
  ///
  /// In en, this message translates to:
  /// **'Metres'**
  String get unitMetres;

  /// No description provided for @unitCentimetres.
  ///
  /// In en, this message translates to:
  /// **'Centimetres'**
  String get unitCentimetres;

  /// No description provided for @unitMillimetres.
  ///
  /// In en, this message translates to:
  /// **'Millimetres'**
  String get unitMillimetres;

  /// No description provided for @unitInches.
  ///
  /// In en, this message translates to:
  /// **'Inches'**
  String get unitInches;

  /// No description provided for @unitOther.
  ///
  /// In en, this message translates to:
  /// **'{metres} m per unit'**
  String unitOther(String metres);

  /// No description provided for @bodyUp.
  ///
  /// In en, this message translates to:
  /// **'Up axis'**
  String get bodyUp;

  /// No description provided for @bodyTurn.
  ///
  /// In en, this message translates to:
  /// **'Turn'**
  String get bodyTurn;

  /// No description provided for @bodyPoints.
  ///
  /// In en, this message translates to:
  /// **'Arrangement points'**
  String get bodyPoints;

  /// No description provided for @bodyPointsHint.
  ///
  /// In en, this message translates to:
  /// **'Inside the body, in {unit}: across (left +), height, depth (front +). Drag them in the 3D view with Show arrangement points, in the body\'s ⋯ menu.'**
  String bodyPointsHint(String unit);

  /// No description provided for @bodyGuessAgain.
  ///
  /// In en, this message translates to:
  /// **'Guess again'**
  String get bodyGuessAgain;

  /// No description provided for @bodyHasWarnings.
  ///
  /// In en, this message translates to:
  /// **'The body has things to check.'**
  String get bodyHasWarnings;

  /// No description provided for @pointChest.
  ///
  /// In en, this message translates to:
  /// **'Chest'**
  String get pointChest;

  /// No description provided for @pointWaist.
  ///
  /// In en, this message translates to:
  /// **'Waist'**
  String get pointWaist;

  /// No description provided for @pointHips.
  ///
  /// In en, this message translates to:
  /// **'Hips'**
  String get pointHips;

  /// No description provided for @pointCrotch.
  ///
  /// In en, this message translates to:
  /// **'Crotch'**
  String get pointCrotch;

  /// No description provided for @pointLeftShoulder.
  ///
  /// In en, this message translates to:
  /// **'Left shoulder'**
  String get pointLeftShoulder;

  /// No description provided for @pointLeftElbow.
  ///
  /// In en, this message translates to:
  /// **'Left elbow'**
  String get pointLeftElbow;

  /// No description provided for @pointLeftWrist.
  ///
  /// In en, this message translates to:
  /// **'Left wrist'**
  String get pointLeftWrist;

  /// No description provided for @pointRightShoulder.
  ///
  /// In en, this message translates to:
  /// **'Right shoulder'**
  String get pointRightShoulder;

  /// No description provided for @pointRightElbow.
  ///
  /// In en, this message translates to:
  /// **'Right elbow'**
  String get pointRightElbow;

  /// No description provided for @pointRightWrist.
  ///
  /// In en, this message translates to:
  /// **'Right wrist'**
  String get pointRightWrist;

  /// No description provided for @pointLeftThigh.
  ///
  /// In en, this message translates to:
  /// **'Left thigh'**
  String get pointLeftThigh;

  /// No description provided for @pointLeftShin.
  ///
  /// In en, this message translates to:
  /// **'Left shin'**
  String get pointLeftShin;

  /// No description provided for @pointRightThigh.
  ///
  /// In en, this message translates to:
  /// **'Right thigh'**
  String get pointRightThigh;

  /// No description provided for @pointRightShin.
  ///
  /// In en, this message translates to:
  /// **'Right shin'**
  String get pointRightShin;

  /// No description provided for @checkFileUnavailable.
  ///
  /// In en, this message translates to:
  /// **'The body\'s file {file} is missing or was changed: import it again.'**
  String checkFileUnavailable(String file);

  /// No description provided for @checkMeshOpen.
  ///
  /// In en, this message translates to:
  /// **'{holes, plural, =1{1 hole} other{{holes} holes}} in the surface ({edges} open edges): closed for the cloth as well as possible.'**
  String checkMeshOpen(int holes, int edges);

  /// No description provided for @checkMeshNonManifold.
  ///
  /// In en, this message translates to:
  /// **'{edges} edges are shared by more than two triangles.'**
  String checkMeshNonManifold(String edges);

  /// No description provided for @checkMeshPieces.
  ///
  /// In en, this message translates to:
  /// **'{pieces} loose parts besides the body.'**
  String checkMeshPieces(String pieces);

  /// No description provided for @checkMeshHeavy.
  ///
  /// In en, this message translates to:
  /// **'{triangles} triangles: the views and the drape will be slower.'**
  String checkMeshHeavy(String triangles);

  /// No description provided for @checkMeshCoarse.
  ///
  /// In en, this message translates to:
  /// **'Only {triangles} triangles: the body will look faceted.'**
  String checkMeshCoarse(String triangles);

  /// No description provided for @checkMeshReoriented.
  ///
  /// In en, this message translates to:
  /// **'{triangles} triangles were turned to face out like their neighbours.'**
  String checkMeshReoriented(String triangles);

  /// No description provided for @checkMeshInsideOut.
  ///
  /// In en, this message translates to:
  /// **'The surface faced inward: it was turned.'**
  String get checkMeshInsideOut;

  /// No description provided for @checkMeshDegenerate.
  ///
  /// In en, this message translates to:
  /// **'{triangles} flat triangles are ignored.'**
  String checkMeshDegenerate(String triangles);

  /// No description provided for @checkScaleHeight.
  ///
  /// In en, this message translates to:
  /// **'{height} m tall: are the units right?'**
  String checkScaleHeight(String height);

  /// No description provided for @checkOrientationUp.
  ///
  /// In en, this message translates to:
  /// **'The body is wider than it is tall: is the up axis right?'**
  String get checkOrientationUp;

  /// No description provided for @checkOrientationFacing.
  ///
  /// In en, this message translates to:
  /// **'The feet point backwards: turn the body 180°.'**
  String get checkOrientationFacing;

  /// No description provided for @checkPointsOutside.
  ///
  /// In en, this message translates to:
  /// **'{point} is outside the body.'**
  String checkPointsOutside(String point);

  /// No description provided for @checkPointsSide.
  ///
  /// In en, this message translates to:
  /// **'{point} is on the wrong side of the body.'**
  String checkPointsSide(String point);

  /// No description provided for @checkMeasurementsClamped.
  ///
  /// In en, this message translates to:
  /// **'A measurement ({measurement}) was out of range and was brought into it.'**
  String checkMeasurementsClamped(String measurement);

  /// No description provided for @checkMotionFileSkeleton.
  ///
  /// In en, this message translates to:
  /// **'Moves with the file\'s own skeleton.'**
  String get checkMotionFileSkeleton;

  /// No description provided for @checkMotionPoints.
  ///
  /// In en, this message translates to:
  /// **'Moves with a skeleton placed by the arrangement points: move them if a limb bends in the wrong place.'**
  String get checkMotionPoints;

  /// No description provided for @errModelMalformed.
  ///
  /// In en, this message translates to:
  /// **'This {format} file cannot be read: {detail}'**
  String errModelMalformed(String format, String detail);

  /// No description provided for @errModelExternalBuffers.
  ///
  /// In en, this message translates to:
  /// **'This glTF keeps its data in separate files: save it as a single .glb.'**
  String get errModelExternalBuffers;

  /// No description provided for @errModelCompressed.
  ///
  /// In en, this message translates to:
  /// **'This glTF is compressed ({extension}): save it without compression.'**
  String errModelCompressed(String extension);

  /// No description provided for @errModelEmpty.
  ///
  /// In en, this message translates to:
  /// **'This file holds no triangles.'**
  String get errModelEmpty;

  /// No description provided for @errModelTooLarge.
  ///
  /// In en, this message translates to:
  /// **'This body has {triangles} triangles, more than {limit}: simplify it first.'**
  String errModelTooLarge(String triangles, String limit);

  /// No description provided for @errBodyUnavailable.
  ///
  /// In en, this message translates to:
  /// **'The body\'s file {file} is missing or was changed: import it again.'**
  String errBodyUnavailable(String file);

  /// No description provided for @errNoImportedBody.
  ///
  /// In en, this message translates to:
  /// **'The avatar has no imported body.'**
  String get errNoImportedBody;

  /// No description provided for @exportModel.
  ///
  /// In en, this message translates to:
  /// **'For 3D software…'**
  String get exportModel;

  /// No description provided for @modelTitle.
  ///
  /// In en, this message translates to:
  /// **'Export the garment in 3D'**
  String get modelTitle;

  /// No description provided for @modelIntro.
  ///
  /// In en, this message translates to:
  /// **'The garment as the 3D view shows it, for Blender, Maya, 3ds Max and other 3D programs.'**
  String get modelIntro;

  /// No description provided for @modelGltfHint.
  ///
  /// In en, this message translates to:
  /// **'One .glb file with the pieces, colours, print and the fabric\'s relief. The best choice for Blender.'**
  String get modelGltfHint;

  /// No description provided for @modelProtected.
  ///
  /// In en, this message translates to:
  /// **'Keep the pattern out of the file'**
  String get modelProtected;

  /// No description provided for @modelProtectedHint.
  ///
  /// In en, this message translates to:
  /// **'To show the garment on a web page: no flat pieces, no seams, no names. Someone skilled could still flatten the 3D shape.'**
  String get modelProtectedHint;

  /// No description provided for @modelUsdHint.
  ///
  /// In en, this message translates to:
  /// **'The open format of film and 3D studios, for Maya, 3ds Max, Blender and Unreal. One .usdz file with the pieces, colours, print and relief.'**
  String get modelUsdHint;

  /// No description provided for @modelObjHint.
  ///
  /// In en, this message translates to:
  /// **'Read almost everywhere. Pieces, colours and print; the material file and the images are saved beside it.'**
  String get modelObjHint;

  /// No description provided for @modelStlHint.
  ///
  /// In en, this message translates to:
  /// **'Triangles only, in millimetres, for 3D printing: no colours, no hair. The cloth has no thickness.'**
  String get modelStlHint;

  /// No description provided for @modelFbxHint.
  ///
  /// In en, this message translates to:
  /// **'For programs that read nothing better. Converted by the Blender installed on this computer, in a few seconds.'**
  String get modelFbxHint;

  /// No description provided for @modelMovement.
  ///
  /// In en, this message translates to:
  /// **'Movement'**
  String get modelMovement;

  /// No description provided for @modelFps.
  ///
  /// In en, this message translates to:
  /// **'pictures a second'**
  String get modelFps;

  /// No description provided for @modelMovementHint.
  ///
  /// In en, this message translates to:
  /// **'The cloth is simulated while the body moves, from the drape you see: count about a minute for a few seconds of movement, and 10 to 20 MB a second.'**
  String get modelMovementHint;

  /// No description provided for @errBlenderMissing.
  ///
  /// In en, this message translates to:
  /// **'FBX needs Blender, which was not found on this computer. Install it for free from blender.org, or export as glTF.'**
  String get errBlenderMissing;

  /// No description provided for @errBlenderFailed.
  ///
  /// In en, this message translates to:
  /// **'Blender could not convert the garment: {detail}'**
  String errBlenderFailed(String detail);

  /// No description provided for @exportGame.
  ///
  /// In en, this message translates to:
  /// **'For a game engine (glTF)…'**
  String get exportGame;

  /// No description provided for @gameTitle.
  ///
  /// In en, this message translates to:
  /// **'Export for a game engine'**
  String get gameTitle;

  /// No description provided for @gameIntro.
  ///
  /// In en, this message translates to:
  /// **'The garment as the 3D view shows it, in one GLB file: lighter levels of detail, its wrinkles baked into normal maps, and moving with the body\'s skeleton.'**
  String get gameIntro;

  /// No description provided for @gameEngine.
  ///
  /// In en, this message translates to:
  /// **'Engine'**
  String get gameEngine;

  /// No description provided for @gameGeneric.
  ///
  /// In en, this message translates to:
  /// **'Generic'**
  String get gameGeneric;

  /// No description provided for @gameLods.
  ///
  /// In en, this message translates to:
  /// **'Levels of detail'**
  String get gameLods;

  /// No description provided for @gameLodsHint.
  ///
  /// In en, this message translates to:
  /// **'Percentages of the triangles, the first 100: for example 100, 50, 20. The edges of the pieces never move.'**
  String get gameLodsHint;

  /// No description provided for @gameNormalMap.
  ///
  /// In en, this message translates to:
  /// **'Normal map'**
  String get gameNormalMap;

  /// No description provided for @gameNoMap.
  ///
  /// In en, this message translates to:
  /// **'None'**
  String get gameNoMap;

  /// No description provided for @gameNormalMapHint.
  ///
  /// In en, this message translates to:
  /// **'The full garment\'s wrinkles, baked for each lighter level.'**
  String get gameNormalMapHint;

  /// No description provided for @gameSides.
  ///
  /// In en, this message translates to:
  /// **'Back faces'**
  String get gameSides;

  /// No description provided for @gameDoubleSided.
  ///
  /// In en, this message translates to:
  /// **'Double-sided'**
  String get gameDoubleSided;

  /// No description provided for @gameThickness.
  ///
  /// In en, this message translates to:
  /// **'Thickness'**
  String get gameThickness;

  /// No description provided for @gameThicknessMm.
  ///
  /// In en, this message translates to:
  /// **'Thickness'**
  String get gameThicknessMm;

  /// No description provided for @gameSkin.
  ///
  /// In en, this message translates to:
  /// **'Skin to the body\'s skeleton'**
  String get gameSkin;

  /// No description provided for @gameSkinHint.
  ///
  /// In en, this message translates to:
  /// **'The garment moves with the body, with the built-in motions and the project\'s captured motions as animations.'**
  String get gameSkinHint;

  /// No description provided for @gameAvatar.
  ///
  /// In en, this message translates to:
  /// **'Include the body'**
  String get gameAvatar;

  /// No description provided for @gameExport.
  ///
  /// In en, this message translates to:
  /// **'Export…'**
  String get gameExport;

  /// No description provided for @mm.
  ///
  /// In en, this message translates to:
  /// **'mm'**
  String get mm;

  /// No description provided for @errLods.
  ///
  /// In en, this message translates to:
  /// **'Levels of detail: start at 100 and go down, each above 0, at most five.'**
  String get errLods;

  /// No description provided for @errTextureSize.
  ///
  /// In en, this message translates to:
  /// **'Choose no map, or a power of two from 256 to 4096.'**
  String get errTextureSize;

  /// No description provided for @errNoSkeleton.
  ///
  /// In en, this message translates to:
  /// **'There is no avatar to skin the garment to: export without skinning.'**
  String get errNoSkeleton;

  /// No description provided for @errNoBodyToMove.
  ///
  /// In en, this message translates to:
  /// **'This project has no body that can move: export the garment still.'**
  String get errNoBodyToMove;

  /// No description provided for @motionImport.
  ///
  /// In en, this message translates to:
  /// **'Import a captured motion…'**
  String get motionImport;

  /// No description provided for @motionFiles.
  ///
  /// In en, this message translates to:
  /// **'Motion captures (BVH)'**
  String get motionFiles;

  /// No description provided for @errMotionFormat.
  ///
  /// In en, this message translates to:
  /// **'This BVH file cannot be read: {detail}'**
  String errMotionFormat(String detail);

  /// No description provided for @errMotionSkeleton.
  ///
  /// In en, this message translates to:
  /// **'The skeleton of this motion has no joint for the {bone}.'**
  String errMotionSkeleton(String bone);

  /// No description provided for @errMotionTooShort.
  ///
  /// In en, this message translates to:
  /// **'This motion is too short: it needs at least {seconds} s.'**
  String errMotionTooShort(String seconds);

  /// No description provided for @motionLibrary.
  ///
  /// In en, this message translates to:
  /// **'Motion library'**
  String get motionLibrary;

  /// No description provided for @motionLibraryMenu.
  ///
  /// In en, this message translates to:
  /// **'Motion library…'**
  String get motionLibraryMenu;

  /// No description provided for @motionLibrarySubtitle.
  ///
  /// In en, this message translates to:
  /// **'Captured motions (BVH files) you can use in every project.'**
  String get motionLibrarySubtitle;

  /// No description provided for @motionLibraryEmpty.
  ///
  /// In en, this message translates to:
  /// **'No motion yet: add BVH files here, or add a motion to the library when you import it.'**
  String get motionLibraryEmpty;

  /// No description provided for @motionLibraryAdd.
  ///
  /// In en, this message translates to:
  /// **'Add files…'**
  String get motionLibraryAdd;

  /// No description provided for @motionLibraryPlay.
  ///
  /// In en, this message translates to:
  /// **'Play on the avatar'**
  String get motionLibraryPlay;

  /// No description provided for @motionLibraryDeleteConfirm.
  ///
  /// In en, this message translates to:
  /// **'Delete “{name}” from the library? Projects that use it keep their copy.'**
  String motionLibraryDeleteConfirm(String name);

  /// No description provided for @motionImported.
  ///
  /// In en, this message translates to:
  /// **'Motion imported into the project.'**
  String get motionImported;

  /// No description provided for @motionAddToLibrary.
  ///
  /// In en, this message translates to:
  /// **'Add to library'**
  String get motionAddToLibrary;

  /// No description provided for @motionAddedToLibrary.
  ///
  /// In en, this message translates to:
  /// **'Added to the library: {name}'**
  String motionAddedToLibrary(String name);

  /// No description provided for @errLibraryName.
  ///
  /// In en, this message translates to:
  /// **'“{name}” cannot name a motion: avoid / \\ : * ? \" < > | and a leading or trailing dot.'**
  String errLibraryName(String name);

  /// No description provided for @errLibraryExists.
  ///
  /// In en, this message translates to:
  /// **'The library already has a motion named “{name}”.'**
  String errLibraryExists(String name);

  /// No description provided for @errLibraryMissing.
  ///
  /// In en, this message translates to:
  /// **'The library has no motion named “{name}” any more.'**
  String errLibraryMissing(String name);

  /// No description provided for @errLibraryIo.
  ///
  /// In en, this message translates to:
  /// **'The motion library cannot be read or written: {detail}'**
  String errLibraryIo(String detail);

  /// No description provided for @barElastic.
  ///
  /// In en, this message translates to:
  /// **'Elastic'**
  String get barElastic;

  /// No description provided for @barElasticHint.
  ///
  /// In en, this message translates to:
  /// **'Sew an elastic along edges: they gather when draped.'**
  String get barElasticHint;

  /// No description provided for @barShirring.
  ///
  /// In en, this message translates to:
  /// **'Shirring'**
  String get barShirring;

  /// No description provided for @barOffsetLine.
  ///
  /// In en, this message translates to:
  /// **'Offset line'**
  String get barOffsetLine;

  /// No description provided for @barOffsetLineHint.
  ///
  /// In en, this message translates to:
  /// **'Draw a line parallel to each edge, inside the piece: a hem’s fold, a facing, a placement'**
  String get barOffsetLineHint;

  /// No description provided for @offsetLineDistance.
  ///
  /// In en, this message translates to:
  /// **'Distance from the edge'**
  String get offsetLineDistance;

  /// No description provided for @errOffsetTooFar.
  ///
  /// In en, this message translates to:
  /// **'The edge curves too tightly for a line this far from it.'**
  String get errOffsetTooFar;

  /// No description provided for @barShirringHint.
  ///
  /// In en, this message translates to:
  /// **'Rows of elastic across the piece, parallel to an edge.'**
  String get barShirringHint;

  /// No description provided for @barFlounce.
  ///
  /// In en, this message translates to:
  /// **'Flounce'**
  String get barFlounce;

  /// No description provided for @barFlounceHint.
  ///
  /// In en, this message translates to:
  /// **'Add a flounce to edges, cut, sewn and placed. Click a hem’s front and back to go round.'**
  String get barFlounceHint;

  /// No description provided for @flounceTitle.
  ///
  /// In en, this message translates to:
  /// **'Flounce'**
  String get flounceTitle;

  /// No description provided for @flounceGathered.
  ///
  /// In en, this message translates to:
  /// **'Gathered'**
  String get flounceGathered;

  /// No description provided for @flounceCircular.
  ///
  /// In en, this message translates to:
  /// **'Circular'**
  String get flounceCircular;

  /// No description provided for @flounceDepth.
  ///
  /// In en, this message translates to:
  /// **'Depth'**
  String get flounceDepth;

  /// No description provided for @flounceFullness.
  ///
  /// In en, this message translates to:
  /// **'Fullness'**
  String get flounceFullness;

  /// No description provided for @flounceFlare.
  ///
  /// In en, this message translates to:
  /// **'Flare'**
  String get flounceFlare;

  /// No description provided for @flounceHint.
  ///
  /// In en, this message translates to:
  /// **'Fullness: how much longer a gathered flounce is than its edge. Flare: how far round a circular one turns, all its edges together. Off a hem, a flounce lies over the cloth: a gathered one stands up there unless very full, a circular one lies flat.'**
  String get flounceHint;

  /// No description provided for @flounceTogether.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{One flounce} other{{count} flounces made together}}'**
  String flounceTogether(int count);

  /// No description provided for @errNotAFlounce.
  ///
  /// In en, this message translates to:
  /// **'This piece is no longer a flounce: its outline was changed. Reshape it like any piece.'**
  String get errNotAFlounce;

  /// No description provided for @barStrap.
  ///
  /// In en, this message translates to:
  /// **'Strap'**
  String get barStrap;

  /// No description provided for @barStrapHint.
  ///
  /// In en, this message translates to:
  /// **'Add a strap from a point of the front’s edge to a point of the back’s. It is cut to the body, and made in pairs when both pieces are symmetric.'**
  String get barStrapHint;

  /// No description provided for @barInterfacingBand.
  ///
  /// In en, this message translates to:
  /// **'Interfacing band'**
  String get barInterfacingBand;

  /// No description provided for @strapFront.
  ///
  /// In en, this message translates to:
  /// **'Front'**
  String get strapFront;

  /// No description provided for @strapBack.
  ///
  /// In en, this message translates to:
  /// **'Back'**
  String get strapBack;

  /// No description provided for @strapDialogHint.
  ///
  /// In en, this message translates to:
  /// **'Its length is measured over the shoulder; you can change it afterwards on the strap.'**
  String get strapDialogHint;

  /// No description provided for @pieceKept.
  ///
  /// In en, this message translates to:
  /// **'Piece kept'**
  String get pieceKept;

  /// No description provided for @pieceOther.
  ///
  /// In en, this message translates to:
  /// **'Other piece'**
  String get pieceOther;

  /// No description provided for @pickedEdgesLabel.
  ///
  /// In en, this message translates to:
  /// **'Edges'**
  String get pickedEdgesLabel;

  /// No description provided for @pickedEdgeLabel.
  ///
  /// In en, this message translates to:
  /// **'Edge'**
  String get pickedEdgeLabel;

  /// No description provided for @pickedPiecesLabel.
  ///
  /// In en, this message translates to:
  /// **'Pieces'**
  String get pickedPiecesLabel;

  /// No description provided for @pickedSpotLabel.
  ///
  /// In en, this message translates to:
  /// **'Place'**
  String get pickedSpotLabel;

  /// No description provided for @pickEdges.
  ///
  /// In en, this message translates to:
  /// **'Click edges on the pattern'**
  String get pickEdges;

  /// No description provided for @pickEdge.
  ///
  /// In en, this message translates to:
  /// **'Click an edge on the pattern'**
  String get pickEdge;

  /// No description provided for @pickPieces.
  ///
  /// In en, this message translates to:
  /// **'Click pieces on the pattern'**
  String get pickPieces;

  /// No description provided for @pickPiece.
  ///
  /// In en, this message translates to:
  /// **'Click a piece on the pattern'**
  String get pickPiece;

  /// No description provided for @pickSpot.
  ///
  /// In en, this message translates to:
  /// **'Click a point on an edge'**
  String get pickSpot;

  /// No description provided for @pickedEdges.
  ///
  /// In en, this message translates to:
  /// **'{count} selected'**
  String pickedEdges(int count);

  /// No description provided for @pickedPieces.
  ///
  /// In en, this message translates to:
  /// **'{count} selected'**
  String pickedPieces(int count);

  /// No description provided for @pickClear.
  ///
  /// In en, this message translates to:
  /// **'Clear'**
  String get pickClear;

  /// No description provided for @strapTitle.
  ///
  /// In en, this message translates to:
  /// **'Strap'**
  String get strapTitle;

  /// No description provided for @strapPair.
  ///
  /// In en, this message translates to:
  /// **'Pair of straps'**
  String get strapPair;

  /// No description provided for @strapHint.
  ///
  /// In en, this message translates to:
  /// **'The strap is sewn at its two ends. Its length was measured over the shoulder; shorten it to lift the garment.'**
  String get strapHint;

  /// No description provided for @strapWidth.
  ///
  /// In en, this message translates to:
  /// **'Width at the front'**
  String get strapWidth;

  /// No description provided for @strapBackWidth.
  ///
  /// In en, this message translates to:
  /// **'Width at the back'**
  String get strapBackWidth;

  /// No description provided for @strapLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get strapLength;

  /// No description provided for @strapOnBody.
  ///
  /// In en, this message translates to:
  /// **'Measure on the body'**
  String get strapOnBody;

  /// No description provided for @strapOnBodyTip.
  ///
  /// In en, this message translates to:
  /// **'Cut the strap again to the length between its two ends over the shoulder, where the garment starts on the body.'**
  String get strapOnBodyTip;

  /// No description provided for @barBinding.
  ///
  /// In en, this message translates to:
  /// **'Binding'**
  String get barBinding;

  /// No description provided for @barBindingHint.
  ///
  /// In en, this message translates to:
  /// **'Finish free edges with a bias strip folded over them, in the fabric you choose; one edge is enough for a whole neckline or armhole.'**
  String get barBindingHint;

  /// No description provided for @bindingTitle.
  ///
  /// In en, this message translates to:
  /// **'Bias binding'**
  String get bindingTitle;

  /// No description provided for @bindingDouble.
  ///
  /// In en, this message translates to:
  /// **'Double fold'**
  String get bindingDouble;

  /// No description provided for @bindingSingle.
  ///
  /// In en, this message translates to:
  /// **'Single fold'**
  String get bindingSingle;

  /// No description provided for @bindingWidth.
  ///
  /// In en, this message translates to:
  /// **'Finished width'**
  String get bindingWidth;

  /// No description provided for @bindingLength.
  ///
  /// In en, this message translates to:
  /// **'Strip’s length'**
  String get bindingLength;

  /// No description provided for @bindingFollow.
  ///
  /// In en, this message translates to:
  /// **'Follow the outline over the seams'**
  String get bindingFollow;

  /// No description provided for @bindingHint.
  ///
  /// In en, this message translates to:
  /// **'Double fold: it shows on both faces. Single fold: turned inside, a row of stitches shows outside. A strip shorter than the edge pulls it in, so that a neckline lies flat.'**
  String get bindingHint;

  /// No description provided for @bindingStrip.
  ///
  /// In en, this message translates to:
  /// **'Strip to cut, on the bias'**
  String get bindingStrip;

  /// No description provided for @bindingAdd.
  ///
  /// In en, this message translates to:
  /// **'Add'**
  String get bindingAdd;

  /// No description provided for @errHasBinding.
  ///
  /// In en, this message translates to:
  /// **'This stretch already has a bias binding: remove it first.'**
  String get errHasBinding;

  /// No description provided for @errNotAContour.
  ///
  /// In en, this message translates to:
  /// **'These edges do not follow each other: pick edges that meet, on one piece or across a seam.'**
  String get errNotAContour;

  /// No description provided for @tpBindings.
  ///
  /// In en, this message translates to:
  /// **'Bias bindings (cut at 45° to the grain)'**
  String get tpBindings;

  /// No description provided for @tpBindingFold.
  ///
  /// In en, this message translates to:
  /// **'Fold'**
  String get tpBindingFold;

  /// No description provided for @tpFoldDouble.
  ///
  /// In en, this message translates to:
  /// **'double'**
  String get tpFoldDouble;

  /// No description provided for @tpFoldSingle.
  ///
  /// In en, this message translates to:
  /// **'single'**
  String get tpFoldSingle;

  /// No description provided for @tpStripLength.
  ///
  /// In en, this message translates to:
  /// **'Strip (cm)'**
  String get tpStripLength;

  /// No description provided for @elasticTitle.
  ///
  /// In en, this message translates to:
  /// **'Elastic'**
  String get elasticTitle;

  /// No description provided for @elasticRatio.
  ///
  /// In en, this message translates to:
  /// **'Relaxed length'**
  String get elasticRatio;

  /// No description provided for @elasticWidth.
  ///
  /// In en, this message translates to:
  /// **'Width'**
  String get elasticWidth;

  /// No description provided for @shirringTitle.
  ///
  /// In en, this message translates to:
  /// **'Shirring'**
  String get shirringTitle;

  /// No description provided for @shirringRows.
  ///
  /// In en, this message translates to:
  /// **'Rows'**
  String get shirringRows;

  /// No description provided for @shirringFirst.
  ///
  /// In en, this message translates to:
  /// **'First row from the edge'**
  String get shirringFirst;

  /// No description provided for @shirringGap.
  ///
  /// In en, this message translates to:
  /// **'Between rows'**
  String get shirringGap;

  /// No description provided for @detailsTitle.
  ///
  /// In en, this message translates to:
  /// **'Construction details'**
  String get detailsTitle;

  /// No description provided for @detailElastic.
  ///
  /// In en, this message translates to:
  /// **'Elastic · {length}, {width} wide'**
  String detailElastic(String length, String width);

  /// No description provided for @tpElastic.
  ///
  /// In en, this message translates to:
  /// **'Elastic'**
  String get tpElastic;

  /// No description provided for @tpElasticBySize.
  ///
  /// In en, this message translates to:
  /// **'Elastic per garment by size (cm)'**
  String get tpElasticBySize;

  /// No description provided for @errHasElastic.
  ///
  /// In en, this message translates to:
  /// **'This stretch already has an elastic.'**
  String get errHasElastic;

  /// No description provided for @barTopstitch.
  ///
  /// In en, this message translates to:
  /// **'Topstitch'**
  String get barTopstitch;

  /// No description provided for @barTopstitchHint.
  ///
  /// In en, this message translates to:
  /// **'Rows of stitches along edges, seen on the right side.'**
  String get barTopstitchHint;

  /// No description provided for @topstitchTitle.
  ///
  /// In en, this message translates to:
  /// **'Topstitch'**
  String get topstitchTitle;

  /// No description provided for @topstitchRows.
  ///
  /// In en, this message translates to:
  /// **'Rows'**
  String get topstitchRows;

  /// No description provided for @topstitchDistance.
  ///
  /// In en, this message translates to:
  /// **'From the edge'**
  String get topstitchDistance;

  /// No description provided for @topstitchGap.
  ///
  /// In en, this message translates to:
  /// **'Between rows'**
  String get topstitchGap;

  /// No description provided for @topstitchStitch.
  ///
  /// In en, this message translates to:
  /// **'Stitch length'**
  String get topstitchStitch;

  /// No description provided for @threadNormal.
  ///
  /// In en, this message translates to:
  /// **'Sewing thread'**
  String get threadNormal;

  /// No description provided for @threadHeavy.
  ///
  /// In en, this message translates to:
  /// **'Topstitching thread'**
  String get threadHeavy;

  /// No description provided for @barBone.
  ///
  /// In en, this message translates to:
  /// **'Bone'**
  String get barBone;

  /// No description provided for @barBoneHint.
  ///
  /// In en, this message translates to:
  /// **'A stiff strip in a stitched channel along edges: the cloth stays up and does not fold there.'**
  String get barBoneHint;

  /// No description provided for @boneTitle.
  ///
  /// In en, this message translates to:
  /// **'Bone'**
  String get boneTitle;

  /// No description provided for @boneEnd.
  ///
  /// In en, this message translates to:
  /// **'Free at each end'**
  String get boneEnd;

  /// No description provided for @bonePlastic.
  ///
  /// In en, this message translates to:
  /// **'Plastic'**
  String get bonePlastic;

  /// No description provided for @boneSteel.
  ///
  /// In en, this message translates to:
  /// **'Steel'**
  String get boneSteel;

  /// No description provided for @detailBone.
  ///
  /// In en, this message translates to:
  /// **'{material} bone · {length}'**
  String detailBone(String material, String length);

  /// No description provided for @errHasBone.
  ///
  /// In en, this message translates to:
  /// **'There is already a bone there, on this piece or on the one sewn to it.'**
  String get errHasBone;

  /// No description provided for @hoopTape.
  ///
  /// In en, this message translates to:
  /// **'Cotton tape'**
  String get hoopTape;

  /// No description provided for @hoopOpen.
  ///
  /// In en, this message translates to:
  /// **'It no longer goes all around: it holds nothing. Its ends must meet at the side seams, on points sewn to each other.'**
  String get hoopOpen;

  /// No description provided for @errNotARing.
  ///
  /// In en, this message translates to:
  /// **'The pieces chosen must go all the way around the garment, sewn to each other at the same height.'**
  String get errNotARing;

  /// No description provided for @errHasHoop.
  ///
  /// In en, this message translates to:
  /// **'There is already a hoop there, or a bone.'**
  String get errHasHoop;

  /// No description provided for @errNoHoops.
  ///
  /// In en, this message translates to:
  /// **'Only a hoop skirt has hoops to choose.'**
  String get errNoHoops;

  /// No description provided for @detailHoop.
  ///
  /// In en, this message translates to:
  /// **'{material} hoop · {length} around'**
  String detailHoop(String material, String length);

  /// No description provided for @errTooShortForBone.
  ///
  /// In en, this message translates to:
  /// **'That is too short for a bone with this much free at each end.'**
  String get errTooShortForBone;

  /// No description provided for @detailTopstitch.
  ///
  /// In en, this message translates to:
  /// **'{rows, plural, =1{1 row} other{{rows} rows}} · {distance} from the edge, {stitch} stitches'**
  String detailTopstitch(int rows, String distance, String stitch);

  /// No description provided for @errOtherKind.
  ///
  /// In en, this message translates to:
  /// **'That is another kind of detail.'**
  String get errOtherKind;

  /// No description provided for @tpTopstitching.
  ///
  /// In en, this message translates to:
  /// **'Topstitching'**
  String get tpTopstitching;

  /// No description provided for @tpRows.
  ///
  /// In en, this message translates to:
  /// **'Rows'**
  String get tpRows;

  /// No description provided for @tpRowDistance.
  ///
  /// In en, this message translates to:
  /// **'From the edge (mm)'**
  String get tpRowDistance;

  /// No description provided for @tpRowGap.
  ///
  /// In en, this message translates to:
  /// **'Between rows (mm)'**
  String get tpRowGap;

  /// No description provided for @tpStitch.
  ///
  /// In en, this message translates to:
  /// **'Stitch (mm)'**
  String get tpStitch;

  /// No description provided for @tpSpi.
  ///
  /// In en, this message translates to:
  /// **'Stitches per inch'**
  String get tpSpi;

  /// No description provided for @tpThread.
  ///
  /// In en, this message translates to:
  /// **'Thread'**
  String get tpThread;

  /// No description provided for @tpThreadNormal.
  ///
  /// In en, this message translates to:
  /// **'normal'**
  String get tpThreadNormal;

  /// No description provided for @tpThreadHeavy.
  ///
  /// In en, this message translates to:
  /// **'heavy'**
  String get tpThreadHeavy;

  /// No description provided for @tpElastics.
  ///
  /// In en, this message translates to:
  /// **'Elastics'**
  String get tpElastics;

  /// No description provided for @tpRatio.
  ///
  /// In en, this message translates to:
  /// **'Relaxed length (%)'**
  String get tpRatio;

  /// No description provided for @tpElasticWidth.
  ///
  /// In en, this message translates to:
  /// **'Width (mm)'**
  String get tpElasticWidth;

  /// No description provided for @tpRelaxed.
  ///
  /// In en, this message translates to:
  /// **'Relaxed (cm)'**
  String get tpRelaxed;

  /// No description provided for @tpBones.
  ///
  /// In en, this message translates to:
  /// **'Bones'**
  String get tpBones;

  /// No description provided for @tpHoops.
  ///
  /// In en, this message translates to:
  /// **'Hoops'**
  String get tpHoops;

  /// No description provided for @tpBoneMaterial.
  ///
  /// In en, this message translates to:
  /// **'Material'**
  String get tpBoneMaterial;

  /// No description provided for @tpStraps.
  ///
  /// In en, this message translates to:
  /// **'Straps'**
  String get tpStraps;

  /// No description provided for @tpStrapCut.
  ///
  /// In en, this message translates to:
  /// **'Cut width (mm)'**
  String get tpStrapCut;

  /// No description provided for @barInterfacing.
  ///
  /// In en, this message translates to:
  /// **'Interfacing'**
  String get barInterfacing;

  /// No description provided for @barInterfacingHint.
  ///
  /// In en, this message translates to:
  /// **'Fuse an interfacing on whole pieces: stiffer, they hold their shape.'**
  String get barInterfacingHint;

  /// No description provided for @barInterfacingBandHint.
  ///
  /// In en, this message translates to:
  /// **'Fuse an interfacing in a band along edges (a facing, a waistband).'**
  String get barInterfacingBandHint;

  /// No description provided for @interfacingTitle.
  ///
  /// In en, this message translates to:
  /// **'Interfacing'**
  String get interfacingTitle;

  /// No description provided for @interfacingWidth.
  ///
  /// In en, this message translates to:
  /// **'Band width'**
  String get interfacingWidth;

  /// No description provided for @interfacingLight.
  ///
  /// In en, this message translates to:
  /// **'light'**
  String get interfacingLight;

  /// No description provided for @interfacingMedium.
  ///
  /// In en, this message translates to:
  /// **'medium'**
  String get interfacingMedium;

  /// No description provided for @interfacingHeavy.
  ///
  /// In en, this message translates to:
  /// **'heavy'**
  String get interfacingHeavy;

  /// No description provided for @detailInterfacing.
  ///
  /// In en, this message translates to:
  /// **'Interfacing, {weight} · {area}'**
  String detailInterfacing(String weight, String area);

  /// No description provided for @errNotClosed.
  ///
  /// In en, this message translates to:
  /// **'Use a closed line on this piece.'**
  String get errNotClosed;

  /// No description provided for @tpInterfacing.
  ///
  /// In en, this message translates to:
  /// **'Interfacing'**
  String get tpInterfacing;

  /// No description provided for @tpInterfacingFabric.
  ///
  /// In en, this message translates to:
  /// **'Kind'**
  String get tpInterfacingFabric;

  /// No description provided for @tpInterfacingWeight.
  ///
  /// In en, this message translates to:
  /// **'Weight'**
  String get tpInterfacingWeight;

  /// No description provided for @tpInterfacingArea.
  ///
  /// In en, this message translates to:
  /// **'Area (m²)'**
  String get tpInterfacingArea;

  /// No description provided for @tpWoven.
  ///
  /// In en, this message translates to:
  /// **'woven'**
  String get tpWoven;

  /// No description provided for @tpNonWoven.
  ///
  /// In en, this message translates to:
  /// **'non-woven'**
  String get tpNonWoven;

  /// No description provided for @tpKnit.
  ///
  /// In en, this message translates to:
  /// **'knit'**
  String get tpKnit;

  /// No description provided for @barQuilting.
  ///
  /// In en, this message translates to:
  /// **'Quilting'**
  String get barQuilting;

  /// No description provided for @barQuiltingHint.
  ///
  /// In en, this message translates to:
  /// **'Quilt pieces over a padding: they puff between the stitched lines.'**
  String get barQuiltingHint;

  /// No description provided for @quiltingTitle.
  ///
  /// In en, this message translates to:
  /// **'Quilting'**
  String get quiltingTitle;

  /// No description provided for @quiltingSpacing.
  ///
  /// In en, this message translates to:
  /// **'Between lines'**
  String get quiltingSpacing;

  /// No description provided for @quiltingLoft.
  ///
  /// In en, this message translates to:
  /// **'Padding'**
  String get quiltingLoft;

  /// No description provided for @quiltingDiamonds.
  ///
  /// In en, this message translates to:
  /// **'diamonds'**
  String get quiltingDiamonds;

  /// No description provided for @quiltingChannels.
  ///
  /// In en, this message translates to:
  /// **'channels'**
  String get quiltingChannels;

  /// No description provided for @detailQuilting.
  ///
  /// In en, this message translates to:
  /// **'Quilted in {pattern} · {spacing} apart, {loft} padding'**
  String detailQuilting(String pattern, String spacing, String loft);

  /// No description provided for @tpPadding.
  ///
  /// In en, this message translates to:
  /// **'Padding'**
  String get tpPadding;

  /// No description provided for @tpLoft.
  ///
  /// In en, this message translates to:
  /// **'Loft (mm)'**
  String get tpLoft;

  /// No description provided for @tpPaddingWeight.
  ///
  /// In en, this message translates to:
  /// **'Weight (g/m²)'**
  String get tpPaddingWeight;

  /// No description provided for @tpQuilting.
  ///
  /// In en, this message translates to:
  /// **'Quilting'**
  String get tpQuilting;

  /// No description provided for @tpPatternKind.
  ///
  /// In en, this message translates to:
  /// **'Pattern'**
  String get tpPatternKind;

  /// No description provided for @tpAngle.
  ///
  /// In en, this message translates to:
  /// **'Angle (°)'**
  String get tpAngle;

  /// No description provided for @tpSpacing.
  ///
  /// In en, this message translates to:
  /// **'Spacing (mm)'**
  String get tpSpacing;

  /// No description provided for @tpPlacedImages.
  ///
  /// In en, this message translates to:
  /// **'Images on the pieces'**
  String get tpPlacedImages;

  /// No description provided for @tpImage.
  ///
  /// In en, this message translates to:
  /// **'Image'**
  String get tpImage;

  /// No description provided for @tpImageSize.
  ///
  /// In en, this message translates to:
  /// **'Size (cm)'**
  String get tpImageSize;

  /// No description provided for @tpFromLeft.
  ///
  /// In en, this message translates to:
  /// **'Middle from the left (cm)'**
  String get tpFromLeft;

  /// No description provided for @tpFromTop.
  ///
  /// In en, this message translates to:
  /// **'Middle from the top (cm)'**
  String get tpFromTop;

  /// No description provided for @templateJeans.
  ///
  /// In en, this message translates to:
  /// **'Jeans'**
  String get templateJeans;

  /// No description provided for @templateJeansBlurb.
  ///
  /// In en, this message translates to:
  /// **'Denim, five pockets, a back yoke, a fly and belt loops.'**
  String get templateJeansBlurb;

  /// No description provided for @templateShorts.
  ///
  /// In en, this message translates to:
  /// **'Shorts'**
  String get templateShorts;

  /// No description provided for @templateShortsBlurb.
  ///
  /// In en, this message translates to:
  /// **'The trousers\' block, ending a hand above the knee.'**
  String get templateShortsBlurb;

  /// No description provided for @libraryOpen.
  ///
  /// In en, this message translates to:
  /// **'From the library…'**
  String get libraryOpen;

  /// No description provided for @libraryManage.
  ///
  /// In en, this message translates to:
  /// **'Library'**
  String get libraryManage;

  /// No description provided for @libraryManageSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Your own patterns: rename, export or delete them, or import one. Save a garment here from its ⋯ menu in a project, and add a pattern to a project from there.'**
  String get libraryManageSubtitle;

  /// No description provided for @libraryTitle.
  ///
  /// In en, this message translates to:
  /// **'Pattern library'**
  String get libraryTitle;

  /// No description provided for @librarySubtitle.
  ///
  /// In en, this message translates to:
  /// **'Click a pattern to add it to this project, drafted for its body. Save your own garments here from their ⋯ menu.'**
  String get librarySubtitle;

  /// No description provided for @libraryKindTops.
  ///
  /// In en, this message translates to:
  /// **'Tops'**
  String get libraryKindTops;

  /// No description provided for @libraryKindBottoms.
  ///
  /// In en, this message translates to:
  /// **'Bottoms'**
  String get libraryKindBottoms;

  /// No description provided for @libraryKindDresses.
  ///
  /// In en, this message translates to:
  /// **'Dresses and skirts'**
  String get libraryKindDresses;

  /// No description provided for @libraryKindAccessories.
  ///
  /// In en, this message translates to:
  /// **'Accessories'**
  String get libraryKindAccessories;

  /// No description provided for @libraryMine.
  ///
  /// In en, this message translates to:
  /// **'My patterns'**
  String get libraryMine;

  /// No description provided for @libraryMineEmpty.
  ///
  /// In en, this message translates to:
  /// **'None yet: save a garment from its ⋯ menu in the list of garments to add it to other projects.'**
  String get libraryMineEmpty;

  /// No description provided for @libraryImport.
  ///
  /// In en, this message translates to:
  /// **'Import…'**
  String get libraryImport;

  /// No description provided for @libraryTabMine.
  ///
  /// In en, this message translates to:
  /// **'Library'**
  String get libraryTabMine;

  /// No description provided for @libraryTabOnline.
  ///
  /// In en, this message translates to:
  /// **'Online'**
  String get libraryTabOnline;

  /// No description provided for @libraryOnlineSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Patterns from the Rustle3D site, free to use. Click one to add it: it stays in My patterns and works offline.'**
  String get libraryOnlineSubtitle;

  /// No description provided for @libraryOnlineManageSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Patterns from the Rustle3D site, free to use. Click one to download it to My patterns, where it works offline.'**
  String get libraryOnlineManageSubtitle;

  /// No description provided for @libraryOnlineEmpty.
  ///
  /// In en, this message translates to:
  /// **'No patterns online yet.'**
  String get libraryOnlineEmpty;

  /// No description provided for @libraryOnlineRetry.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get libraryOnlineRetry;

  /// No description provided for @libraryOnlineNewer.
  ///
  /// In en, this message translates to:
  /// **'Needs a newer Rustle3D'**
  String get libraryOnlineNewer;

  /// No description provided for @libraryOnlineAdded.
  ///
  /// In en, this message translates to:
  /// **'In My patterns'**
  String get libraryOnlineAdded;

  /// No description provided for @libraryOnlineUpdate.
  ///
  /// In en, this message translates to:
  /// **'Update available'**
  String get libraryOnlineUpdate;

  /// No description provided for @libraryExport.
  ///
  /// In en, this message translates to:
  /// **'Export…'**
  String get libraryExport;

  /// No description provided for @libraryPatternFiles.
  ///
  /// In en, this message translates to:
  /// **'Rustle3D patterns (.r3dp)'**
  String get libraryPatternFiles;

  /// No description provided for @libraryDeleteConfirm.
  ///
  /// In en, this message translates to:
  /// **'Delete “{name}” from the library? Projects it was added to keep their garments.'**
  String libraryDeleteConfirm(String name);

  /// No description provided for @libraryReplaceConfirm.
  ///
  /// In en, this message translates to:
  /// **'The library already has a pattern called “{name}”. Replace it?'**
  String libraryReplaceConfirm(String name);

  /// No description provided for @libraryReplace.
  ///
  /// In en, this message translates to:
  /// **'Replace'**
  String get libraryReplace;

  /// No description provided for @librarySave.
  ///
  /// In en, this message translates to:
  /// **'Save to library'**
  String get librarySave;

  /// No description provided for @librarySaveTitle.
  ///
  /// In en, this message translates to:
  /// **'Save to the pattern library'**
  String get librarySaveTitle;

  /// No description provided for @librarySaveName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get librarySaveName;

  /// No description provided for @librarySaveKind.
  ///
  /// In en, this message translates to:
  /// **'Kind'**
  String get librarySaveKind;

  /// No description provided for @librarySaved.
  ///
  /// In en, this message translates to:
  /// **'Saved to the library as “{name}”.'**
  String librarySaved(String name);

  /// No description provided for @busyLibraryAdd.
  ///
  /// In en, this message translates to:
  /// **'Adding the pattern'**
  String get busyLibraryAdd;

  /// No description provided for @errLibraryNone.
  ///
  /// In en, this message translates to:
  /// **'No pattern library is set up.'**
  String get errLibraryNone;

  /// No description provided for @errPatternExists.
  ///
  /// In en, this message translates to:
  /// **'The library already has a pattern called “{name}”.'**
  String errPatternExists(String name);

  /// No description provided for @errPatternMissing.
  ///
  /// In en, this message translates to:
  /// **'The library has no pattern called “{name}” any more.'**
  String errPatternMissing(String name);

  /// No description provided for @templateSweatshirt.
  ///
  /// In en, this message translates to:
  /// **'Sweatshirt'**
  String get templateSweatshirt;

  /// No description provided for @templateSweatshirtBlurb.
  ///
  /// In en, this message translates to:
  /// **'The hoodie without its hood: a crew neck, gathered wrists and hem.'**
  String get templateSweatshirtBlurb;

  /// No description provided for @templateBodysuit.
  ///
  /// In en, this message translates to:
  /// **'Baby bodysuit'**
  String get templateBodysuit;

  /// No description provided for @templateBodysuitBlurb.
  ///
  /// In en, this message translates to:
  /// **'Jersey, short sleeves, closed under the crotch, with leg openings.'**
  String get templateBodysuitBlurb;

  /// No description provided for @templatePyjama.
  ///
  /// In en, this message translates to:
  /// **'Pyjamas'**
  String get templatePyjama;

  /// No description provided for @templatePyjamaBlurb.
  ///
  /// In en, this message translates to:
  /// **'Top and bottoms in jersey, the top worn over the bottoms.'**
  String get templatePyjamaBlurb;

  /// No description provided for @templatePyjamaTop.
  ///
  /// In en, this message translates to:
  /// **'Pyjama top'**
  String get templatePyjamaTop;

  /// No description provided for @templatePyjamaTopBlurb.
  ///
  /// In en, this message translates to:
  /// **'Loose, long sleeves gathered at the wrists.'**
  String get templatePyjamaTopBlurb;

  /// No description provided for @templatePyjamaBottoms.
  ///
  /// In en, this message translates to:
  /// **'Pyjama bottoms'**
  String get templatePyjamaBottoms;

  /// No description provided for @templatePyjamaBottomsBlurb.
  ///
  /// In en, this message translates to:
  /// **'Loose, pulled on: an elastic waist, open at the ankles.'**
  String get templatePyjamaBottomsBlurb;

  /// No description provided for @templateJoggingSuit.
  ///
  /// In en, this message translates to:
  /// **'Jogging suit'**
  String get templateJoggingSuit;

  /// No description provided for @templateJoggingSuitBlurb.
  ///
  /// In en, this message translates to:
  /// **'Joggers and a sweatshirt worn over them: two garments.'**
  String get templateJoggingSuitBlurb;

  /// No description provided for @bodyAdult.
  ///
  /// In en, this message translates to:
  /// **'Adult'**
  String get bodyAdult;

  /// No description provided for @bodyChild.
  ///
  /// In en, this message translates to:
  /// **'Child'**
  String get bodyChild;

  /// No description provided for @bodyAge.
  ///
  /// In en, this message translates to:
  /// **'Age'**
  String get bodyAge;

  /// No description provided for @bodyAgeYears.
  ///
  /// In en, this message translates to:
  /// **'years'**
  String get bodyAgeYears;

  /// No description provided for @bodyGirl.
  ///
  /// In en, this message translates to:
  /// **'Girl'**
  String get bodyGirl;

  /// No description provided for @bodyBoy.
  ///
  /// In en, this message translates to:
  /// **'Boy'**
  String get bodyBoy;

  /// No description provided for @chartGirls.
  ///
  /// In en, this message translates to:
  /// **'Girls'**
  String get chartGirls;

  /// No description provided for @chartBoys.
  ///
  /// In en, this message translates to:
  /// **'Boys'**
  String get chartBoys;

  /// No description provided for @chartBabies.
  ///
  /// In en, this message translates to:
  /// **'Babies'**
  String get chartBabies;

  /// No description provided for @libraryKindChildren.
  ///
  /// In en, this message translates to:
  /// **'Babies and children'**
  String get libraryKindChildren;

  /// No description provided for @presetGirls.
  ///
  /// In en, this message translates to:
  /// **'Girls {size} y'**
  String presetGirls(String size);

  /// No description provided for @presetBoys.
  ///
  /// In en, this message translates to:
  /// **'Boys {size} y'**
  String presetBoys(String size);

  /// No description provided for @presetBaby.
  ///
  /// In en, this message translates to:
  /// **'Baby {months} months'**
  String presetBaby(String months);

  /// No description provided for @newProjectTitle.
  ///
  /// In en, this message translates to:
  /// **'New project'**
  String get newProjectTitle;

  /// No description provided for @kindWorn.
  ///
  /// In en, this message translates to:
  /// **'Garment'**
  String get kindWorn;

  /// No description provided for @kindWornBlurb.
  ///
  /// In en, this message translates to:
  /// **'Worn: draped on a body'**
  String get kindWornBlurb;

  /// No description provided for @kindObject.
  ///
  /// In en, this message translates to:
  /// **'Object'**
  String get kindObject;

  /// No description provided for @kindObjectBlurb.
  ///
  /// In en, this message translates to:
  /// **'No body: a bag, a cushion, an accessory'**
  String get kindObjectBlurb;

  /// No description provided for @garmentSizes.
  ///
  /// In en, this message translates to:
  /// **'Garment measurements'**
  String get garmentSizes;

  /// No description provided for @templateCushion.
  ///
  /// In en, this message translates to:
  /// **'Cushion'**
  String get templateCushion;

  /// No description provided for @templateCushionBlurb.
  ///
  /// In en, this message translates to:
  /// **'Two squares sewn all around, stuffed.'**
  String get templateCushionBlurb;

  /// No description provided for @templateChoker.
  ///
  /// In en, this message translates to:
  /// **'Choker'**
  String get templateChoker;

  /// No description provided for @templateChokerBlurb.
  ///
  /// In en, this message translates to:
  /// **'A velvet band around the neck, closed behind.'**
  String get templateChokerBlurb;

  /// No description provided for @templateBeret.
  ///
  /// In en, this message translates to:
  /// **'Beret'**
  String get templateBeret;

  /// No description provided for @templateBeretBlurb.
  ///
  /// In en, this message translates to:
  /// **'Eight gores on a band, sitting on the hair.'**
  String get templateBeretBlurb;

  /// No description provided for @templateBucketHat.
  ///
  /// In en, this message translates to:
  /// **'Bucket hat'**
  String get templateBucketHat;

  /// No description provided for @templateBucketHatBlurb.
  ///
  /// In en, this message translates to:
  /// **'Eight stiffened gores with their brim.'**
  String get templateBucketHatBlurb;

  /// No description provided for @sizeYears.
  ///
  /// In en, this message translates to:
  /// **'{age} years'**
  String sizeYears(String age);

  /// No description provided for @sizeMonths.
  ///
  /// In en, this message translates to:
  /// **'{months} months'**
  String sizeMonths(String months);

  /// No description provided for @bodySize.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get bodySize;

  /// No description provided for @silhouette.
  ///
  /// In en, this message translates to:
  /// **'Silhouette'**
  String get silhouette;

  /// No description provided for @silhouetteBalanced.
  ///
  /// In en, this message translates to:
  /// **'Standard'**
  String get silhouetteBalanced;

  /// No description provided for @silhouetteBalancedHint.
  ///
  /// In en, this message translates to:
  /// **'The size chart\'s proportions'**
  String get silhouetteBalancedHint;

  /// No description provided for @silhouetteHourglass.
  ///
  /// In en, this message translates to:
  /// **'Hourglass'**
  String get silhouetteHourglass;

  /// No description provided for @silhouetteHourglassHint.
  ///
  /// In en, this message translates to:
  /// **'A marked waist'**
  String get silhouetteHourglassHint;

  /// No description provided for @silhouettePear.
  ///
  /// In en, this message translates to:
  /// **'Pear'**
  String get silhouettePear;

  /// No description provided for @silhouettePearHint.
  ///
  /// In en, this message translates to:
  /// **'Hips fuller than the bust'**
  String get silhouettePearHint;

  /// No description provided for @silhouetteStraight.
  ///
  /// In en, this message translates to:
  /// **'Straight'**
  String get silhouetteStraight;

  /// No description provided for @silhouetteStraightHint.
  ///
  /// In en, this message translates to:
  /// **'Little waist shaping, narrower hips'**
  String get silhouetteStraightHint;

  /// No description provided for @silhouetteRound.
  ///
  /// In en, this message translates to:
  /// **'Round'**
  String get silhouetteRound;

  /// No description provided for @silhouetteRoundHint.
  ///
  /// In en, this message translates to:
  /// **'Fuller at the waist'**
  String get silhouetteRoundHint;

  /// No description provided for @silhouetteInverted.
  ///
  /// In en, this message translates to:
  /// **'Inverted triangle'**
  String get silhouetteInverted;

  /// No description provided for @silhouetteInvertedHint.
  ///
  /// In en, this message translates to:
  /// **'Narrower hips under a broad chest'**
  String get silhouetteInvertedHint;

  /// No description provided for @silhouetteSlim.
  ///
  /// In en, this message translates to:
  /// **'Slim'**
  String get silhouetteSlim;

  /// No description provided for @silhouetteSlimHint.
  ///
  /// In en, this message translates to:
  /// **'Slimmer than the chart for this age'**
  String get silhouetteSlimHint;

  /// No description provided for @silhouetteSturdy.
  ///
  /// In en, this message translates to:
  /// **'Sturdy'**
  String get silhouetteSturdy;

  /// No description provided for @silhouetteSturdyHint.
  ///
  /// In en, this message translates to:
  /// **'Fuller than the chart for this age'**
  String get silhouetteSturdyHint;

  /// No description provided for @myBodies.
  ///
  /// In en, this message translates to:
  /// **'My bodies'**
  String get myBodies;

  /// No description provided for @myBodiesTip.
  ///
  /// In en, this message translates to:
  /// **'Start from one of your saved bodies'**
  String get myBodiesTip;

  /// No description provided for @chartMeasurements.
  ///
  /// In en, this message translates to:
  /// **'The {chart} size chart\'s measurements: change them if you like.'**
  String chartMeasurements(String chart);

  /// No description provided for @typedMeasurements.
  ///
  /// In en, this message translates to:
  /// **'Your measurements.'**
  String get typedMeasurements;

  /// No description provided for @typedNearestSize.
  ///
  /// In en, this message translates to:
  /// **'Your measurements make a size {size}.'**
  String typedNearestSize(String size);

  /// No description provided for @nearestSizeOn.
  ///
  /// In en, this message translates to:
  /// **'Nearest size: {size} ({chart})'**
  String nearestSizeOn(String size, String chart);

  /// No description provided for @stuffing.
  ///
  /// In en, this message translates to:
  /// **'Stuffing'**
  String get stuffing;

  /// No description provided for @stuffingNone.
  ///
  /// In en, this message translates to:
  /// **'None'**
  String get stuffingNone;

  /// No description provided for @stuffingFirm.
  ///
  /// In en, this message translates to:
  /// **'Firm'**
  String get stuffingFirm;

  /// No description provided for @stuffingHint.
  ///
  /// In en, this message translates to:
  /// **'Only parts closed all around are stuffed (a cushion, a toy); an open bag keeps the shape of its seams.'**
  String get stuffingHint;

  /// No description provided for @objectTitle.
  ///
  /// In en, this message translates to:
  /// **'Object'**
  String get objectTitle;

  /// No description provided for @objectSubtitle.
  ///
  /// In en, this message translates to:
  /// **'No body: in 3D the object floats without weight, in the shape its seams give it.'**
  String get objectSubtitle;

  /// No description provided for @objectWear.
  ///
  /// In en, this message translates to:
  /// **'Wear it on a body'**
  String get objectWear;

  /// No description provided for @objectMade.
  ///
  /// In en, this message translates to:
  /// **'The project is now an object: no body, no weight in 3D.'**
  String get objectMade;

  /// No description provided for @bodyMenuObject.
  ///
  /// In en, this message translates to:
  /// **'Make it an object (no body)'**
  String get bodyMenuObject;

  /// No description provided for @errObject.
  ///
  /// In en, this message translates to:
  /// **'This project is an object, without a body: wear it on a body first.'**
  String get errObject;

  /// No description provided for @inch.
  ///
  /// In en, this message translates to:
  /// **'in'**
  String get inch;

  /// No description provided for @metre.
  ///
  /// In en, this message translates to:
  /// **'m'**
  String get metre;

  /// No description provided for @yard.
  ///
  /// In en, this message translates to:
  /// **'yd'**
  String get yard;

  /// No description provided for @sizeSystemEu.
  ///
  /// In en, this message translates to:
  /// **'EU'**
  String get sizeSystemEu;

  /// No description provided for @sizeSystemUs.
  ///
  /// In en, this message translates to:
  /// **'US'**
  String get sizeSystemUs;

  /// No description provided for @sizeSystemUk.
  ///
  /// In en, this message translates to:
  /// **'UK'**
  String get sizeSystemUk;

  /// No description provided for @sizeSystemLetters.
  ///
  /// In en, this message translates to:
  /// **'S·M·L'**
  String get sizeSystemLetters;

  /// No description provided for @sizeSystemTip.
  ///
  /// In en, this message translates to:
  /// **'How sizes are written: European (38), American (6), British (10) or letters (M). Remembered for next time.'**
  String get sizeSystemTip;

  /// No description provided for @unitsTip.
  ///
  /// In en, this message translates to:
  /// **'Lengths in centimetres or inches. Remembered for next time.'**
  String get unitsTip;

  /// No description provided for @versions.
  ///
  /// In en, this message translates to:
  /// **'Versions'**
  String get versions;

  /// No description provided for @versionsTip.
  ///
  /// In en, this message translates to:
  /// **'Save the project as it is now, or go back to a saved version'**
  String get versionsTip;

  /// No description provided for @versionsHint.
  ///
  /// In en, this message translates to:
  /// **'Save a version before trying something new: one click brings the project back to it. Going back keeps the project as it is now as a version too.'**
  String get versionsHint;

  /// No description provided for @versionName.
  ///
  /// In en, this message translates to:
  /// **'Name (optional)'**
  String get versionName;

  /// No description provided for @versionSave.
  ///
  /// In en, this message translates to:
  /// **'Save a version'**
  String get versionSave;

  /// No description provided for @versionsNone.
  ///
  /// In en, this message translates to:
  /// **'No version yet.'**
  String get versionsNone;

  /// No description provided for @versionBefore.
  ///
  /// In en, this message translates to:
  /// **'Before going back to “{name}”'**
  String versionBefore(String name);

  /// No description provided for @versionRestore.
  ///
  /// In en, this message translates to:
  /// **'Go back'**
  String get versionRestore;

  /// No description provided for @versionRestoreConfirm.
  ///
  /// In en, this message translates to:
  /// **'Go back to “{name}”? The project as it is now is kept as a version, so nothing is lost.'**
  String versionRestoreConfirm(String name);

  /// No description provided for @versionRestored.
  ///
  /// In en, this message translates to:
  /// **'Back to “{name}”. The state you left is kept in Versions.'**
  String versionRestored(String name);

  /// No description provided for @errVersionMissing.
  ///
  /// In en, this message translates to:
  /// **'This project has no version {id}.'**
  String errVersionMissing(String id);

  /// No description provided for @measureFabric.
  ///
  /// In en, this message translates to:
  /// **'Measure my fabric…'**
  String get measureFabric;

  /// No description provided for @measuredFabricInUse.
  ///
  /// In en, this message translates to:
  /// **'Measured fabric'**
  String get measuredFabricInUse;

  /// No description provided for @measureFabricTitle.
  ///
  /// In en, this message translates to:
  /// **'My fabric, measured'**
  String get measureFabricTitle;

  /// No description provided for @measureFabricIntro.
  ///
  /// In en, this message translates to:
  /// **'All optional: what you leave empty keeps the fabric\'s value.'**
  String get measureFabricIntro;

  /// No description provided for @measureFitted.
  ///
  /// In en, this message translates to:
  /// **'In the drape: {values}'**
  String measureFitted(String values);

  /// No description provided for @measureWeighed.
  ///
  /// In en, this message translates to:
  /// **'Weight'**
  String get measureWeighed;

  /// No description provided for @measureWeighedHow.
  ///
  /// In en, this message translates to:
  /// **'Weigh a rectangle of 20 × 20 cm or more.'**
  String get measureWeighedHow;

  /// No description provided for @measureStretchWarp.
  ///
  /// In en, this message translates to:
  /// **'Stretch along the grain'**
  String get measureStretchWarp;

  /// No description provided for @measureStretchWeft.
  ///
  /// In en, this message translates to:
  /// **'Stretch across the grain'**
  String get measureStretchWeft;

  /// No description provided for @measureStretchBias.
  ///
  /// In en, this message translates to:
  /// **'Stretch on the bias'**
  String get measureStretchBias;

  /// No description provided for @measureStretchHow.
  ///
  /// In en, this message translates to:
  /// **'Hang a 5 cm wide strip with two marks 20 cm apart, then add weights at the bottom.'**
  String get measureStretchHow;

  /// No description provided for @measureBendWarp.
  ///
  /// In en, this message translates to:
  /// **'Bending along the grain'**
  String get measureBendWarp;

  /// No description provided for @measureBendWeft.
  ///
  /// In en, this message translates to:
  /// **'Bending across the grain'**
  String get measureBendWeft;

  /// No description provided for @measureBendHow.
  ///
  /// In en, this message translates to:
  /// **'Push a strip over a table edge until its tip drops about half the overhang.'**
  String get measureBendHow;

  /// No description provided for @measureLength.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get measureLength;

  /// No description provided for @measureWidth.
  ///
  /// In en, this message translates to:
  /// **'Width'**
  String get measureWidth;

  /// No description provided for @measureMass.
  ///
  /// In en, this message translates to:
  /// **'Mass'**
  String get measureMass;

  /// No description provided for @measureMarks.
  ///
  /// In en, this message translates to:
  /// **'Between marks'**
  String get measureMarks;

  /// No description provided for @measureMarksUnloaded.
  ///
  /// In en, this message translates to:
  /// **'Marks, no weight'**
  String get measureMarksUnloaded;

  /// No description provided for @measureLoad.
  ///
  /// In en, this message translates to:
  /// **'Weight {n}'**
  String measureLoad(int n);

  /// No description provided for @measureOverhang.
  ///
  /// In en, this message translates to:
  /// **'Overhang'**
  String get measureOverhang;

  /// No description provided for @measureDrop.
  ///
  /// In en, this message translates to:
  /// **'Tip drop'**
  String get measureDrop;

  /// No description provided for @measureFitStretch.
  ///
  /// In en, this message translates to:
  /// **'Stretch'**
  String get measureFitStretch;

  /// No description provided for @measureFitShear.
  ///
  /// In en, this message translates to:
  /// **'Shear'**
  String get measureFitShear;

  /// No description provided for @measureFitBending.
  ///
  /// In en, this message translates to:
  /// **'Bending'**
  String get measureFitBending;

  /// No description provided for @measureIncomplete.
  ///
  /// In en, this message translates to:
  /// **'Fill in every reading of these tests, or none: {tests}.'**
  String measureIncomplete(String tests);

  /// No description provided for @measureUse.
  ///
  /// In en, this message translates to:
  /// **'Use'**
  String get measureUse;

  /// No description provided for @measureForget.
  ///
  /// In en, this message translates to:
  /// **'Forget'**
  String get measureForget;

  /// No description provided for @errNotStretched.
  ///
  /// In en, this message translates to:
  /// **'The strip must stretch under at least one weight.'**
  String get errNotStretched;

  /// No description provided for @errFitted.
  ///
  /// In en, this message translates to:
  /// **'These readings give {value}, outside what a fabric can be ({min}–{max}): check them.'**
  String errFitted(String value, String min, String max);

  /// No description provided for @errBiasTooStiff.
  ///
  /// In en, this message translates to:
  /// **'The bias strip stretches less than the grain allows: check its readings.'**
  String get errBiasTooStiff;

  /// No description provided for @errTooLimp.
  ///
  /// In en, this message translates to:
  /// **'The strip hangs as if limp: push it less far over the edge.'**
  String get errTooLimp;

  /// No description provided for @garmentsFoldAll.
  ///
  /// In en, this message translates to:
  /// **'Fold all'**
  String get garmentsFoldAll;

  /// No description provided for @garmentsUnfoldAll.
  ///
  /// In en, this message translates to:
  /// **'Unfold all'**
  String get garmentsUnfoldAll;

  /// No description provided for @garmentBlank.
  ///
  /// In en, this message translates to:
  /// **'Blank garment'**
  String get garmentBlank;

  /// No description provided for @lineMenu.
  ///
  /// In en, this message translates to:
  /// **'Actions'**
  String get lineMenu;

  /// No description provided for @pieceMoveTo.
  ///
  /// In en, this message translates to:
  /// **'Move to {garment}'**
  String pieceMoveTo(String garment);

  /// No description provided for @settingsProject.
  ///
  /// In en, this message translates to:
  /// **'Project'**
  String get settingsProject;

  /// No description provided for @tabDrape.
  ///
  /// In en, this message translates to:
  /// **'Drape'**
  String get tabDrape;

  /// No description provided for @tabLook.
  ///
  /// In en, this message translates to:
  /// **'Look'**
  String get tabLook;

  /// No description provided for @colourTitle.
  ///
  /// In en, this message translates to:
  /// **'Colour'**
  String get colourTitle;

  /// No description provided for @colourOfFabric.
  ///
  /// In en, this message translates to:
  /// **'Fabric\'s own colour'**
  String get colourOfFabric;

  /// No description provided for @colourFromImage.
  ///
  /// In en, this message translates to:
  /// **'The image of the print gives the colour.'**
  String get colourFromImage;

  /// No description provided for @colourCode.
  ///
  /// In en, this message translates to:
  /// **'Colour code'**
  String get colourCode;

  /// No description provided for @colourShade.
  ///
  /// In en, this message translates to:
  /// **'Shade'**
  String get colourShade;

  /// No description provided for @colourHue.
  ///
  /// In en, this message translates to:
  /// **'Hue'**
  String get colourHue;

  /// No description provided for @colourName.
  ///
  /// In en, this message translates to:
  /// **'{colour, select, white{White} ivory{Ivory} beige{Beige} grey{Grey} black{Black} navy{Navy} blue{Blue} sky{Sky blue} teal{Teal} green{Green} khaki{Khaki} yellow{Yellow} orange{Orange} red{Red} burgundy{Burgundy} pink{Pink} lilac{Lilac} brown{Brown} other{{colour}}}'**
  String colourName(String colour);

  /// No description provided for @tabBuying.
  ///
  /// In en, this message translates to:
  /// **'Buying'**
  String get tabBuying;

  /// No description provided for @tabDetails.
  ///
  /// In en, this message translates to:
  /// **'Details'**
  String get tabDetails;

  /// No description provided for @tabPlacement.
  ///
  /// In en, this message translates to:
  /// **'Placement'**
  String get tabPlacement;

  /// No description provided for @pieceFigures.
  ///
  /// In en, this message translates to:
  /// **'Figures'**
  String get pieceFigures;

  /// No description provided for @fabricOfGarment.
  ///
  /// In en, this message translates to:
  /// **'Fabric of the whole garment: {garment}'**
  String fabricOfGarment(String garment);

  /// No description provided for @clothMain.
  ///
  /// In en, this message translates to:
  /// **'Main fabric'**
  String get clothMain;

  /// No description provided for @clothAsGarment.
  ///
  /// In en, this message translates to:
  /// **'As the garment'**
  String get clothAsGarment;

  /// No description provided for @clothNew.
  ///
  /// In en, this message translates to:
  /// **'New fabric'**
  String get clothNew;

  /// No description provided for @clothName.
  ///
  /// In en, this message translates to:
  /// **'Contrast {n}'**
  String clothName(int n);

  /// No description provided for @clothRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove this fabric: its pieces go back to the main one'**
  String get clothRemove;

  /// No description provided for @clothPieces.
  ///
  /// In en, this message translates to:
  /// **'{n, plural, =1{1 piece: {names}} other{{n} pieces: {names}}}'**
  String clothPieces(int n, String names);

  /// No description provided for @piecesTab.
  ///
  /// In en, this message translates to:
  /// **'Pieces'**
  String get piecesTab;

  /// No description provided for @tpTotal.
  ///
  /// In en, this message translates to:
  /// **'Total'**
  String get tpTotal;

  /// No description provided for @piecesPicked.
  ///
  /// In en, this message translates to:
  /// **'{count} pieces'**
  String piecesPicked(int count);

  /// No description provided for @tabSize.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get tabSize;

  /// No description provided for @tabMeasures.
  ///
  /// In en, this message translates to:
  /// **'Measurements'**
  String get tabMeasures;

  /// No description provided for @tabCheck.
  ///
  /// In en, this message translates to:
  /// **'Check'**
  String get tabCheck;

  /// No description provided for @items.
  ///
  /// In en, this message translates to:
  /// **'Items'**
  String get items;

  /// No description provided for @panelSettings.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get panelSettings;

  /// No description provided for @garmentsShowAll.
  ///
  /// In en, this message translates to:
  /// **'Show every garment in the 3D view'**
  String get garmentsShowAll;

  /// No description provided for @garmentsHideAll.
  ///
  /// In en, this message translates to:
  /// **'Hide every garment in the 3D view'**
  String get garmentsHideAll;

  /// No description provided for @easeTitle.
  ///
  /// In en, this message translates to:
  /// **'Ease'**
  String get easeTitle;

  /// No description provided for @easeButton.
  ///
  /// In en, this message translates to:
  /// **'Ease…'**
  String get easeButton;

  /// No description provided for @easeGarment.
  ///
  /// In en, this message translates to:
  /// **'Garment'**
  String get easeGarment;

  /// No description provided for @easeColumn.
  ///
  /// In en, this message translates to:
  /// **'Ease'**
  String get easeColumn;

  /// No description provided for @easeLevel.
  ///
  /// In en, this message translates to:
  /// **'{at, select, chest{Chest} waist{Waist} hips{Hips} upper_arm{Upper arm} thigh{Thigh} other{{at}}}'**
  String easeLevel(String at);

  /// No description provided for @easeHint.
  ///
  /// In en, this message translates to:
  /// **'Type the ease you want at one level: the new outline shows on the board.'**
  String get easeHint;

  /// No description provided for @easeKept.
  ///
  /// In en, this message translates to:
  /// **'{at, select, chest{The waist and the shoulders do not change.} waist{The chest and the hips do not change.} hips{The waist does not change.} hips_legs{The waist and the knees do not change.} upper_arm{The wrists do not change; the top of the sleeve still fits the armhole.} thigh{The hips and the knees do not change.} other{}}'**
  String easeKept(String at);

  /// No description provided for @easeKeepHem.
  ///
  /// In en, this message translates to:
  /// **'Keep the hem as wide as it is'**
  String get easeKeepHem;

  /// No description provided for @easeSeams.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{No seam takes it: click one.} =1{1 seam takes it, lit up on the board: click a seam to add it or leave it out.} other{{count} seams share it, lit up on the board: click a seam to add it or leave it out.}}'**
  String easeSeams(int count);

  /// No description provided for @easeInsideLeg.
  ///
  /// In en, this message translates to:
  /// **'That much on the side seam alone may throw the leg off its crease.'**
  String get easeInsideLeg;

  /// No description provided for @easeAddInsideLeg.
  ///
  /// In en, this message translates to:
  /// **'Use the inside leg too'**
  String get easeAddInsideLeg;

  /// No description provided for @easeDiffer.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 seam no longer matches as it did, by up to {length}.} other{{count} seams no longer match as they did, by up to {length}.}}'**
  String easeDiffer(int count, String length);

  /// No description provided for @easeTemplate.
  ///
  /// In en, this message translates to:
  /// **'Drafting this garment again for another body starts from its pattern as it was, without this change.'**
  String get easeTemplate;

  /// No description provided for @easeNone.
  ///
  /// In en, this message translates to:
  /// **'No piece of this garment goes around the body: place its pieces on the body first.'**
  String get easeNone;

  /// No description provided for @refitTitle.
  ///
  /// In en, this message translates to:
  /// **'Refit to another body'**
  String get refitTitle;

  /// No description provided for @refitButton.
  ///
  /// In en, this message translates to:
  /// **'Refit…'**
  String get refitButton;

  /// No description provided for @refitHint.
  ///
  /// In en, this message translates to:
  /// **'Choose the body to alter this garment for: it becomes the project’s. The pattern keeps its ease at the chest, the waist, the hips and the upper arm.'**
  String get refitHint;

  /// No description provided for @refitFile.
  ///
  /// In en, this message translates to:
  /// **'A body from a file…'**
  String get refitFile;

  /// No description provided for @refitApply.
  ///
  /// In en, this message translates to:
  /// **'Refit'**
  String get refitApply;

  /// No description provided for @refitDone.
  ///
  /// In en, this message translates to:
  /// **'Garment refitted'**
  String get refitDone;

  /// No description provided for @refitBefore.
  ///
  /// In en, this message translates to:
  /// **'Before'**
  String get refitBefore;

  /// No description provided for @refitAfter.
  ///
  /// In en, this message translates to:
  /// **'After'**
  String get refitAfter;

  /// No description provided for @refitRefused.
  ///
  /// In en, this message translates to:
  /// **'The pattern could not take back its ease everywhere: check the levels above.'**
  String get refitRefused;

  /// No description provided for @refitNoLevel.
  ///
  /// In en, this message translates to:
  /// **'This garment goes around the body at no level that can be measured: it was graded only.'**
  String get refitNoLevel;

  /// No description provided for @refitOthers.
  ///
  /// In en, this message translates to:
  /// **'The other garments keep their shape.'**
  String get refitOthers;

  /// No description provided for @refitCheck.
  ///
  /// In en, this message translates to:
  /// **'Simulate it to check the fit.'**
  String get refitCheck;

  /// No description provided for @busyRefit.
  ///
  /// In en, this message translates to:
  /// **'Refitting the garment'**
  String get busyRefit;

  /// No description provided for @errBodyOrFile.
  ///
  /// In en, this message translates to:
  /// **'Give a body or a file, not both.'**
  String get errBodyOrFile;

  /// No description provided for @errNotAround.
  ///
  /// In en, this message translates to:
  /// **'The garment does not go around the body there.'**
  String get errNotAround;

  /// No description provided for @errNoUprightSeam.
  ///
  /// In en, this message translates to:
  /// **'No upright seam can take it there: cut the piece in two, or click a seam.'**
  String get errNoUprightSeam;

  /// No description provided for @errNotUpright.
  ///
  /// In en, this message translates to:
  /// **'This seam does not run up the garment between two of its pieces.'**
  String get errNotUpright;

  /// No description provided for @errKeptLevel.
  ///
  /// In en, this message translates to:
  /// **'The level to change cannot be one of those kept.'**
  String get errKeptLevel;

  /// No description provided for @errHeldByConstraints.
  ///
  /// In en, this message translates to:
  /// **'Dimensions or constraints hold this outline: change or remove them first ({names}).'**
  String errHeldByConstraints(String names);

  /// No description provided for @barFacing.
  ///
  /// In en, this message translates to:
  /// **'Facing'**
  String get barFacing;

  /// No description provided for @barFacingHint.
  ///
  /// In en, this message translates to:
  /// **'Line an edge from inside with a piece cut along it (a front edge, a neckline); it follows the piece when you reshape it.'**
  String get barFacingHint;

  /// No description provided for @facingTitle.
  ///
  /// In en, this message translates to:
  /// **'Facing'**
  String get facingTitle;

  /// No description provided for @facingWidth.
  ///
  /// In en, this message translates to:
  /// **'Width'**
  String get facingWidth;

  /// No description provided for @facingNoInterfacing.
  ///
  /// In en, this message translates to:
  /// **'none'**
  String get facingNoInterfacing;

  /// No description provided for @facingHint.
  ///
  /// In en, this message translates to:
  /// **'The facing is cut along the edges, up to the ends of the piece, sewn to them and laid under it. The mirrored piece gets its own.'**
  String get facingHint;

  /// No description provided for @facingOf.
  ///
  /// In en, this message translates to:
  /// **'Facing of {piece}'**
  String facingOf(String piece);

  /// No description provided for @facingLinked.
  ///
  /// In en, this message translates to:
  /// **'Facing, follows its piece'**
  String get facingLinked;

  /// No description provided for @facingUnlinked.
  ///
  /// In en, this message translates to:
  /// **'{facing} no longer follows {piece}, which has no room for it any more: it stays as it was.'**
  String facingUnlinked(String facing, String piece);

  /// No description provided for @errLinkedFacing.
  ///
  /// In en, this message translates to:
  /// **'{panel} is a facing that follows its piece: edit that piece, or unlink it first.'**
  String errLinkedFacing(String panel);

  /// No description provided for @errTooNarrow.
  ///
  /// In en, this message translates to:
  /// **'The piece has no room for this width along these edges.'**
  String get errTooNarrow;

  /// No description provided for @errHasFacing.
  ///
  /// In en, this message translates to:
  /// **'These edges have a facing already.'**
  String get errHasFacing;

  /// No description provided for @errNotAFacing.
  ///
  /// In en, this message translates to:
  /// **'This piece is not a facing linked to another.'**
  String get errNotAFacing;

  /// No description provided for @tpFacingOf.
  ///
  /// In en, this message translates to:
  /// **'facing of'**
  String get tpFacingOf;

  /// No description provided for @barLapel.
  ///
  /// In en, this message translates to:
  /// **'Lapel'**
  String get barLapel;

  /// No description provided for @barLapelHint.
  ///
  /// In en, this message translates to:
  /// **'Fold a front back along a line, from its front edge to the neckline or the shoulder; its facing shows.'**
  String get barLapelHint;

  /// No description provided for @lapelTitle.
  ///
  /// In en, this message translates to:
  /// **'Lapel'**
  String get lapelTitle;

  /// No description provided for @lapelFrom.
  ///
  /// In en, this message translates to:
  /// **'Where the fold starts, on the front edge'**
  String get lapelFrom;

  /// No description provided for @lapelTo.
  ///
  /// In en, this message translates to:
  /// **'Where it ends, on the neckline or the shoulder'**
  String get lapelTo;

  /// No description provided for @lapelHint.
  ///
  /// In en, this message translates to:
  /// **'The front folds back outwards along the line between the two points. Face it first, wider than the lapel. The mirrored front folds too.'**
  String get lapelHint;

  /// No description provided for @lapelFolded.
  ///
  /// In en, this message translates to:
  /// **'Lapel folded back'**
  String get lapelFolded;

  /// No description provided for @errNoFlap.
  ///
  /// In en, this message translates to:
  /// **'The line folds nothing back: it must cross the piece from edge to edge.'**
  String get errNoFlap;

  /// No description provided for @errLapelPartlyFaced.
  ///
  /// In en, this message translates to:
  /// **'The facing is narrower than the lapel: widen it first.'**
  String get errLapelPartlyFaced;

  /// No description provided for @errLapelButtoned.
  ///
  /// In en, this message translates to:
  /// **'A closed button holds this lapel. Start the lapel at the top button, open the buttons above it, or lay it flat.'**
  String get errLapelButtoned;

  /// No description provided for @errNoLapel.
  ///
  /// In en, this message translates to:
  /// **'This piece has no lapel.'**
  String get errNoLapel;

  /// No description provided for @lapelRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove the lapel'**
  String get lapelRemove;

  /// No description provided for @printMatch.
  ///
  /// In en, this message translates to:
  /// **'Match the print'**
  String get printMatch;

  /// No description provided for @printMatchHint.
  ///
  /// In en, this message translates to:
  /// **'Shift the print of each piece so that it runs on across the seams, the most visible ones first.'**
  String get printMatchHint;

  /// No description provided for @printMatchAll.
  ///
  /// In en, this message translates to:
  /// **'The print runs on at every seam.'**
  String get printMatchAll;

  /// No description provided for @printMatchLeft.
  ///
  /// In en, this message translates to:
  /// **'The print does not run on at: {places}.'**
  String printMatchLeft(String places);

  /// No description provided for @printMatchNothing.
  ///
  /// In en, this message translates to:
  /// **'Nothing to match: the print is too fine to show, or no two pieces are sewn together in it.'**
  String get printMatchNothing;

  /// No description provided for @printFollows.
  ///
  /// In en, this message translates to:
  /// **'Goes on from the print of {piece}.'**
  String printFollows(String piece);

  /// No description provided for @printUnmatch.
  ///
  /// In en, this message translates to:
  /// **'Stop matching the print'**
  String get printUnmatch;

  /// No description provided for @printMarkHint.
  ///
  /// In en, this message translates to:
  /// **'The print is matched at the mark on this seam: drag it along the seam to match it elsewhere, or press here to stop matching.'**
  String get printMarkHint;

  /// No description provided for @barMatchPrintHint.
  ///
  /// In en, this message translates to:
  /// **'Shift the print so that it runs on between {piece} and {other} at this seam.'**
  String barMatchPrintHint(String piece, String other);

  /// No description provided for @markerMatched.
  ///
  /// In en, this message translates to:
  /// **'Prints are matched: allow more cloth than laid out here.'**
  String get markerMatched;

  /// No description provided for @markerMatchedBy.
  ///
  /// In en, this message translates to:
  /// **'Prints are matched: allow about {length} more cloth than laid out here.'**
  String markerMatchedBy(String length);

  /// No description provided for @tpPrintsMatched.
  ///
  /// In en, this message translates to:
  /// **'Prints are matched: allow more cloth'**
  String get tpPrintsMatched;

  /// No description provided for @errNoPrint.
  ///
  /// In en, this message translates to:
  /// **'This cloth has no print.'**
  String get errNoPrint;

  /// No description provided for @errNotLace.
  ///
  /// In en, this message translates to:
  /// **'This fabric is not lace.'**
  String get errNotLace;

  /// No description provided for @errIsLace.
  ///
  /// In en, this message translates to:
  /// **'Lace shows its motif, not a print.'**
  String get errIsLace;

  /// No description provided for @errOtherCloth.
  ///
  /// In en, this message translates to:
  /// **'The two pieces are not cut in the same cloth.'**
  String get errOtherCloth;

  /// No description provided for @errNotBeside.
  ///
  /// In en, this message translates to:
  /// **'The two pieces are neither sewn nor buttoned together there.'**
  String get errNotBeside;

  /// No description provided for @errPrintLoop.
  ///
  /// In en, this message translates to:
  /// **'That piece\'s print follows this one\'s already.'**
  String get errPrintLoop;

  /// No description provided for @barSpread.
  ///
  /// In en, this message translates to:
  /// **'Spread'**
  String get barSpread;

  /// No description provided for @barSpreadHint.
  ///
  /// In en, this message translates to:
  /// **'Open a piece from one edge to another: flare a hem, or add fullness for gathers.'**
  String get barSpreadHint;

  /// No description provided for @spreadTitle.
  ///
  /// In en, this message translates to:
  /// **'Slash and spread'**
  String get spreadTitle;

  /// No description provided for @spreadOpens.
  ///
  /// In en, this message translates to:
  /// **'Opens'**
  String get spreadOpens;

  /// No description provided for @spreadStays.
  ///
  /// In en, this message translates to:
  /// **'Stays'**
  String get spreadStays;

  /// No description provided for @spreadHinged.
  ///
  /// In en, this message translates to:
  /// **'Flare'**
  String get spreadHinged;

  /// No description provided for @spreadParallel.
  ///
  /// In en, this message translates to:
  /// **'Fullness'**
  String get spreadParallel;

  /// No description provided for @spreadOpening.
  ///
  /// In en, this message translates to:
  /// **'Opening'**
  String get spreadOpening;

  /// No description provided for @spreadCount.
  ///
  /// In en, this message translates to:
  /// **'Slashes'**
  String get spreadCount;

  /// No description provided for @spreadHingedHint.
  ///
  /// In en, this message translates to:
  /// **'Each slash opens by this much at one edge and turns about the other, which keeps its length: its seams still match.'**
  String get spreadHingedHint;

  /// No description provided for @spreadParallelHint.
  ///
  /// In en, this message translates to:
  /// **'Each slash opens by this much all along: both edges get longer, to be gathered or pleated.'**
  String get spreadParallelHint;

  /// No description provided for @errSameEdge.
  ///
  /// In en, this message translates to:
  /// **'Click another edge than the one that opens.'**
  String get errSameEdge;

  /// No description provided for @errOtherPanel.
  ///
  /// In en, this message translates to:
  /// **'Both edges must be on the same piece.'**
  String get errOtherPanel;

  /// No description provided for @exportDxfRules.
  ///
  /// In en, this message translates to:
  /// **'DXF-AAMA and rule table (grading software)'**
  String get exportDxfRules;

  /// No description provided for @exportedWithRules.
  ///
  /// In en, this message translates to:
  /// **'Exported {file} and its rule table (.rul).'**
  String exportedWithRules(String file);

  /// No description provided for @importSizes.
  ///
  /// In en, this message translates to:
  /// **'{count} sizes.'**
  String importSizes(int count);

  /// No description provided for @importOneSize.
  ///
  /// In en, this message translates to:
  /// **'In one size only: {reason}'**
  String importOneSize(String reason);

  /// No description provided for @importRulesAlone.
  ///
  /// In en, this message translates to:
  /// **'Pick the DXF file too: a rule table (.rul) only holds its sizes.'**
  String get importRulesAlone;

  /// No description provided for @errRulesMalformed.
  ///
  /// In en, this message translates to:
  /// **'its rule table cannot be read ({detail}).'**
  String errRulesMalformed(String detail);

  /// No description provided for @errRulesOneSize.
  ///
  /// In en, this message translates to:
  /// **'its rule table has a single size.'**
  String get errRulesOneSize;

  /// No description provided for @errRulesOtherTable.
  ///
  /// In en, this message translates to:
  /// **'it goes with the rule table “{wanted}”, not “{found}”.'**
  String errRulesOtherTable(String wanted, String found);

  /// No description provided for @errRulesMissingRule.
  ///
  /// In en, this message translates to:
  /// **'rule {rule} is missing from its table.'**
  String errRulesMissingRule(String rule);

  /// No description provided for @errRulesUnused.
  ///
  /// In en, this message translates to:
  /// **'no point of the pattern uses its rule table.'**
  String get errRulesUnused;

  /// No description provided for @errHasSizes.
  ///
  /// In en, this message translates to:
  /// **'the project already has a size range.'**
  String get errHasSizes;
}

class _LDelegate extends LocalizationsDelegate<L> {
  const _LDelegate();

  @override
  Future<L> load(Locale locale) {
    return SynchronousFuture<L>(lookupL(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en', 'es', 'fr', 'it', 'zh'].contains(locale.languageCode);

  @override
  bool shouldReload(_LDelegate old) => false;
}

L lookupL(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return LEn();
    case 'es':
      return LEs();
    case 'fr':
      return LFr();
    case 'it':
      return LIt();
    case 'zh':
      return LZh();
  }

  throw FlutterError(
    'L.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
