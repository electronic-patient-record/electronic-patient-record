# The rule wins: if the code and this file differ, the code is wrong, or the file is changed on purpose and reviewed.
# Steps are in electronic-patient-record-service-with-rust/tests/features.rs.

@H-016
Feature: What the banner says about allergies
  A clinician must never read "no allergies" where nobody has asked.

  Scenario: Nobody has recorded anything
    Given nothing is recorded about allergies
    When the summary is read
    Then it says that allergies are not recorded

  Scenario: Someone asked, and there are none
    Given no known allergies was stated at 09:00
    When the summary is read
    Then it says that there are no known allergies

  Scenario: An active allergy is stronger than an earlier statement
    Given no known allergies was stated at 09:00
    And an active allergy to penicillin was recorded at 10:00
    When the summary is read
    Then it lists penicillin

  Scenario: An active allergy is stronger than a later statement
    Given an active allergy to penicillin was recorded at 09:00
    And no known allergies was stated at 10:00
    When the summary is read
    Then it lists penicillin

  Scenario: An allergy that ended after the statement puts the statement in doubt
    Given no known allergies was stated at 09:00
    And an ended allergy to nuts was recorded at 10:00
    When the summary is read
    Then it says that none is active and some have ended

  Scenario: An entry made in error is not an allergy
    Given an allergy to latex was entered in error at 09:00
    When the summary is read
    Then it says that allergies are not recorded
