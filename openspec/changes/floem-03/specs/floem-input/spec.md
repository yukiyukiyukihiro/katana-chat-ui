## ADDED Requirements

### Requirement: Paste uses the current key event
The Floem adapter SHALL use the current key event to distinguish paste from ordinary text.

#### Scenario: First paste and ordinary typing
- **WHEN** the focused composer receives Control+V, plain v, then Control+V after a focus round trip
- **THEN** the draft contains the clipboard text twice and exactly one typed v
- **AND** no chat submission occurs

#### Scenario: Input menu while composing
- **WHEN** the window loses focus during composition
- **THEN** the committed draft is retained and the preedit is cleared
- **AND** a view that actually lost focus does not resume composition on window activation alone
