;; SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
;; SPDX-License-Identifier: GPL-3.0-or-later
;;
;; Builds the checked-out source:  guix build -f packaging/guix.scm
;; Before a release, replace the source with an origin for the tag and its
;; sha256 (Standard §5.5).

(use-modules (guix packages)
             (guix gexp)
             (guix utils)
             (guix git-download)
             (guix build-system cargo)
             (guix import crate)
             ((guix licenses) #:prefix license:)
             (gnu packages texinfo))

(define %root (dirname (current-source-directory)))

(package
  (name "calendar")
  (version "0.2.12+spacecraft.1")
  (source (local-file %root "calendar-source"
                      #:recursive? #t
                      #:select? (git-predicate %root)))
  (build-system cargo-build-system)
  (arguments
   (list #:install-source? #f
         #:cargo-build-flags ''("--release" "-p" "calendar")
         #:phases
         #~(modify-phases %standard-phases
             ;; Tests run in release here; keep overflow checks on (§3.2.2).
             (add-before 'build 'overflow-checks
               (lambda _
                 (setenv "CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS" "true")))
             (add-after 'install 'install-data
               (lambda _
                 (let ((share (string-append #$output "/share")))
                   (install-file "packaging/calendar.desktop"
                                 (string-append share "/applications"))
                   (install-file "docs/logo/calendar.svg"
                                 (string-append share "/icons/hicolor/scalable/apps"))
                   (install-file "LICENSE" (string-append share "/licenses/calendar"))
                   (copy-file "LICENSES/MIT.txt"
                              (string-append share "/licenses/calendar/LICENSE.MIT"))
                   (mkdir-p (string-append share "/info"))
                   (invoke "makeinfo" "doc/calendar.texi" "-o"
                           (string-append share "/info/calendar.info"))))))))
  (native-inputs (list texinfo))
  (inputs (cargo-inputs-from-lockfile (string-append %root "/Cargo.lock")))
  (synopsis "Terminal calendar with two-way sync")
  (description
   "Calendar is a calendar for the terminal.  It syncs with Google, Outlook,
iCloud and CalDAV servers, and has a command line for scripts and agents.")
  (home-page "https://github.com/Spacecraft-Software/Calendar")
  (license (list license:gpl3+ license:expat)))
