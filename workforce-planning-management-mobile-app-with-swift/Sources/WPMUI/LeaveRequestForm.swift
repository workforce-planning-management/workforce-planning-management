// Request leave (spec/mobile-apps.md, WPM-R283): a kind from the closed list, two dates, and a reason except for sick
// leave, which has no reason field. The days the dates span are shown before sending; the service still decides.
import LilyUI
import SwiftUI
import WPMCore

struct LeaveRequestForm: View {
    let model: TimeOffModel
    @Environment(\.dismiss) private var dismiss
    @State private var kind = LeaveRules.kinds[0]
    @State private var start = Date()
    @State private var end = Date()
    @State private var reason = ""
    @State private var problem: String?
    /// The part of the form the problem is about; `nil` when the service refused the request as a whole.
    @State private var part: LeaveDraft.Part?
    @AccessibilityFocusState private var spoken: LeaveDraft.Part?
    @FocusState private var typing: Bool

    var draft: LeaveDraft {
        let calendar = Calendar.current
        return LeaveDraft(kind: kind, startOn: CalendarDate(start, in: calendar), endOn: CalendarDate(end, in: calendar),
                          reason: reason)
    }

    var body: some View {
        NavigationStack {
            ScrollViewReader { proxy in
                Form {
                    if let problem, let part {
                        // Its entry goes to the part it is about (WPM-T825).
                        ErrorSummary(title: L("error.title"), problems: [.init(problem) {
                            proxy.scrollTo(part, anchor: .center)
                            spoken = part
                            typing = part == .reason
                        }])
                    } else if let problem {
                        RefusalText(text: problem)
                    }
                    Section {
                        Picker(L("request.kind"), selection: $kind) {
                            ForEach(LeaveRules.kinds, id: \.self) { Text(Words.kind($0)).tag($0) }
                        }
                        .id(LeaveDraft.Part.kind)
                        .accessibilityFocused($spoken, equals: .kind)
                        DatePicker(L("request.start"), selection: $start, displayedComponents: .date)
                        DatePicker(L("request.end"), selection: $end, displayedComponents: .date)
                            .id(LeaveDraft.Part.end)
                            .accessibilityFocused($spoken, equals: .end)
                        Text(draft.days.map(Words.days) ?? L("request.noSpan"))
                            .accessibilityLabel(L("request.spanLabel", draft.days.map(Words.days) ?? L("request.noSpan")))
                    }
                    if LeaveRules.reasonAllowed(kind) {
                        Section {
                            Field(label: L("request.reason"), description: L("request.reason.hint", LeaveRules.reasonMaxLength)) {
                                TextField("", text: $reason, axis: .vertical).lineLimit(3...6)
                                    .textFieldStyle(.roundedBorder)
                                    // A no-learning field: the keyboard adds none of these words to its suggestions (WPM-R286).
                                    .autocorrectionDisabled()
                                    .focused($typing)
                                    .accessibilityFocused($spoken, equals: .reason)
                            }
                            .id(LeaveDraft.Part.reason)
                        }
                    } else {
                        Section { InsetText { Text(L("request.sickNoReason")) } }
                    }
                    Section {
                        Button(L("request.send")) { Task { await send() } }
                            .disabled(model.sending)
                            .frame(minHeight: 44)
                    }
                }
            }
            .navigationTitle(L("request.title"))
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(L("action.cancel")) { dismiss() } }
            }
        }
    }

    func send() async {
        part = draft.problems.first?.part
        problem = await model.submit(draft)
        if problem == nil { dismiss() }
    }
}

/// What the service refused, in its words. It is about no one field, so it is read out and there is nothing to choose (WPM-T825).
struct RefusalText: View {
    let text: String

    var body: some View {
        WarningText(prefix: L("error.title"), text: text)
            .onAppear { AccessibilityNotification.Announcement(text).post() }
    }
}
