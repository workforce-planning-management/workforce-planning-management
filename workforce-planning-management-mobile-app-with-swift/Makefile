# Workforce Planning Management for iPhone and iPad (spec/mobile-apps.md, WPM-T638).
# Lily comes from a checkout of the Lily monorepo: set LILY_DESIGN_SYSTEM_DIR (WPM-D226).
SIMULATOR ?= generic/platform=iOS Simulator

# Where `coverage` builds, so that its figures are found.
XCODE = .build/xcode
PRODUCTS = $(XCODE)/Build/Products/Debug

.PHONY: build test coverage app clean
build:
	swift build
test:
	swift test
# The tests as CI runs them, then how many lines they run. xcodebuild, not `swift test`: only it compiles the .xcstrings words on every Xcode.
coverage:
	rm -rf $(XCODE)/Build/ProfileData
	xcodebuild test -scheme WorkforcePlanningManagementMobile-Package -destination 'platform=macOS' \
		-derivedDataPath $(XCODE) -enableCodeCoverage YES
	xcrun llvm-cov export -summary-only -instr-profile $$(find $(XCODE)/Build/ProfileData -name Coverage.profdata) \
		$(PRODUCTS)/WPMCore.o -object $(PRODUCTS)/WPMUI.o > .build/coverage.json
	python3 ../scripts/mobile-coverage.py .build/coverage.json
app:
	xcodebuild -project App/WorkforcePlanningManagement.xcodeproj -scheme WorkforcePlanningManagement \
		-destination '$(SIMULATOR)' build
clean:
	rm -rf .build
