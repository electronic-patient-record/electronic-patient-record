# The rule wins: if the code and this file differ, the code is wrong, or the file is changed on purpose and reviewed.
# Steps are in electronic-patient-record-service-with-rust/tests/features.rs.

@H-006
Feature: A patient who refuses disclosure
  When a patient says no, nobody else reads the record, and an emergency does not change that.
  Whoever gives them care still writes down what they do.

  Scenario: A clinician who cares for the patient
    Given the reader is a clinician
    And the reader cares for the patient
    And the patient refuses disclosure
    When the reader asks for the patient's problems
    Then the reader is refused because the patient said no
    And opening the record in an emergency is not offered

  Scenario: A nurse who opened the record in an emergency
    Given the reader is a nurse
    And the reader has opened the record in an emergency
    And the patient refuses disclosure
    When the reader asks for the patient's problems
    Then the reader is refused because the patient said no
    And opening the record in an emergency is not offered

  Scenario: A nurse who would add an allergy
    Given the reader is a nurse
    And the reader cares for the patient
    And the patient refuses disclosure
    When the reader adds an allergy
    Then the entry is accepted
    And the access is written in the audit log

  Scenario: The patient
    Given the reader is the patient
    And the patient refuses disclosure
    When the reader asks for the patient's problems
    Then the record is shown
    And the access is written in the audit log

  Scenario: The patient agreed
    Given the reader is a clinician
    And the reader cares for the patient
    And the patient agrees to disclosure
    When the reader asks for the patient's problems
    Then the record is shown
    And the access is written in the audit log

  Scenario: The patient has not said, and the reader has no part in their care
    Given the reader is a clinician
    And the patient has not said
    When the reader asks for the patient's problems
    Then the reader is refused because they have no part in the patient's care
    And opening the record in an emergency is offered
