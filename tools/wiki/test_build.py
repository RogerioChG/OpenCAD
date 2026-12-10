"""Tests for tools/wiki/build.py's readers of the Rust sources: the command
registrations and the default key bindings, on made-up sources and on the
real tree (so a refactor that moves them fails here, not on the wiki job).

    python3 tools/wiki/test_build.py
"""

import os
from pathlib import Path
import sys
import textwrap
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build  # noqa: E402


def src(**files):
    """{made-up path: dedented text}, the shape `build.sources()` returns."""
    return {os.path.join(build.ROOT, "x", name.replace("__", "/") + ".rs"): textwrap.dedent(text) for name, text in files.items()}


class RegisteredNames(unittest.TestCase):
    def test_literal_lists(self):
        names = build.registered_names(src(a='''
            inventory::submit!(CommandRegistration {
                names: &["LINE", "L", "-LINE"],
            });
            inventory::submit!(crate::command::CommandRegistration { names: &["MTP"] });
            pub struct CommandRegistration {
                pub names: &'static [&'static str],
            }
        '''))
        self.assertEqual(names, {"LINE", "L", "-LINE", "MTP"})

    def test_constant_in_the_same_file(self):
        names = build.registered_names(src(a='''
            /// Every command of the tab.
            pub const COMMANDS: &[&str] = &[
                "AELADDER",
                // Internal (no ribbon button).
                "AEASSIGNIDS",
            ];
            pub(crate) static OTHER: &'static [&'static str] = &["NOTREGISTERED"];
            inventory::submit!(crate::command::CommandRegistration { names: COMMANDS });
        '''))
        self.assertEqual(names, {"AELADDER", "AEASSIGNIDS"})

    def test_array_constant_and_path(self):
        names = build.registered_names(src(a='''
            const NAMES: [&str; 2] = ["ONE", "TWO"];
            inventory::submit!(CommandRegistration { names: &self::NAMES });
        '''))
        self.assertEqual(names, {"ONE", "TWO"})

    def test_imported_constant(self):
        names = build.registered_names(src(
            mod__names='pub const MECH: &[&str] = &["OCMBOM", "OCMBALLOON"];',
            mod__reg='''
                use super::names::MECH;
                inventory::submit!(CommandRegistration { names: MECH });
            ''',
        ))
        self.assertEqual(names, {"OCMBOM", "OCMBALLOON"})

    def test_unknown_constant_fails(self):
        with self.assertRaisesRegex(build.SourceLayoutError, "MISSING"):
            build.registered_names(src(a="inventory::submit!(CommandRegistration { names: MISSING });"))

    def test_ambiguous_constant_fails(self):
        with self.assertRaisesRegex(build.SourceLayoutError, "more than once"):
            build.registered_names(src(
                a='pub const NAMES: &[&str] = &["A"];',
                b='pub const NAMES: &[&str] = &["B"];',
                c="inventory::submit!(CommandRegistration { names: NAMES });",
            ))

    def test_other_shape_fails(self):
        with self.assertRaisesRegex(build.SourceLayoutError, "cannot read the names"):
            build.registered_names(src(a="inventory::submit!(CommandRegistration { names: names() });"))


BINDINGS = '''
    pub const ACCEL: &str = "CTRL";
    #[cfg(target_os = "macos")]
    pub const PLATFORM_BINDINGS: &[(&str, &str)] = &[("CMD+W", "CLOSE")];
    /// Ctrl+F4 closes the active drawing.
    #[cfg(not(target_os = "macos"))]
    pub const PLATFORM_BINDINGS: &[(&str, &str)] = &[
        ("CTRL+F4", "CLOSE"),
    ];

    pub fn default_bindings() -> BTreeMap<String, String> {
        [
            ("F1".to_string(), "HELP"),
            // a comment ("F9".to_string(), "SNAP"),
            (format!("{ACCEL}+S"), "SAVE"),
        ]
        .into_iter()
        .chain(PLATFORM_BINDINGS.iter().map(|(key, action)| (key.to_string(), *action)))
        .map(|(key, action)| (key, action.to_string()))
        .collect()
    }

    fn other() { ("F2".to_string(), "NOTADEFAULT"); }
'''


class DefaultBindings(unittest.TestCase):
    def test_list_and_non_macos_platform_bindings(self):
        self.assertEqual(
            build.default_bindings(src(shortcuts=BINDINGS)),
            [("F1", "HELP"), ("CTRL+S", "SAVE"), ("CTRL+F4", "CLOSE")],
        )

    def test_missing_function_fails(self):
        with self.assertRaisesRegex(build.SourceLayoutError, "exactly one `fn default_bindings`"):
            build.default_bindings(src(a="fn bindings() {}"))

    def test_unknown_entry_shape_fails(self):
        text = BINDINGS.replace('("F1".to_string(), "HELP")', '(String::from("F1"), "HELP")')
        with self.assertRaisesRegex(build.SourceLayoutError, "another shape"):
            build.default_bindings(src(shortcuts=text))


class RealTree(unittest.TestCase):
    """The readers on this checkout's sources."""

    def test_registry(self):
        names = build.registered_names(build.sources())
        self.assertTrue({"LINE", "AELADDER", "AEASSIGNIDS", "BESETTINGS", "APSTATE"} <= names)

    def test_shortcuts(self):
        keys = build.shortcuts()
        self.assertIn("Ctrl+S", keys["SAVE"])
        self.assertIn("F1", keys["HELP"])


if __name__ == "__main__":
    unittest.main()
