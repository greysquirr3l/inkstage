=== verdict ===
# scene: tavern
# enter: stranger seat
# enter: hero table
The fire has burned low. Your tankard is somehow full again.
stranger: "Last one. Don't turn around. Three people in this room mean to kill you." # shot: close # pose: stranger stern
*   [Stand up, slowly, and draw]
    ~ might += 3
    ~ flaw = "I reach for my weapon before I reach for the facts."
    Chairs scrape. Nobody else stands. # shot: hero # pose: hero guard # wait: 0.4
*   [Drop a coin, and count boots under the tables]
    ~ cunning += 3
    ~ flaw = "If a purse is easy to take, I have probably taken it."
    Three pairs, and one of them has your purse. Had your purse.
*   [Finish the word you've been drawing in spilled ale]
    ~ lore += 3
    ~ flaw = "I will touch the glowing thing. I always touch the glowing thing."
    It glows, very faintly. The room gets quiet. # fx: flash
*   [Ask her which of them needs help the most]
    ~ faith += 3
    ~ flaw = "I trust people long after I should have stopped."
    At the bar, somebody starts to cry.
*   [Whistle for whatever is waiting outside]
    ~ wild += 3
    ~ flaw = "I trust animals more than people, and I say so."
    Something large leans on the door. # fx: shake
-   stranger: "Good. They work for me. I had to know." # shot: close # pose: hero idle # pose: stranger amused
~ temp role = best_role("")
~ temp other = best_role(role)
stranger: "I've met your kind before. {calling(role)}"
stranger: "Do I have you right?" # pose: stranger idle
*   ["You do."]
*   ["Close. {calling_short(other)}"]
    ~ role = other
    stranger: "Ah. I did wonder."
-
~ class = role
stranger: "One thing I never found out, and the bag doesn't say. What do they call you?"
*   ["Mira."]
    ~ hero_name = "Mira"
*   ["Tobin."]
    ~ hero_name = "Tobin"
*   ["You'll have to write it down."]
    stranger: "Go on, then. Spell it for me." # ask: hero_name
-   stranger: "{hero_name}. Yes. That will look well on a gravestone. Or a statue, if anyone can carve a paper bag."
stranger: "Now look yourself over. Anything I have wrong, put right."
stranger: "There you are, then." # review
stranger: "Drink up. We leave at first light, and there are four more chairs to fill." # play: stranger toast # wait: 0.8
-> character_card

=== character_card ===
{hero_name} # card
{species} {class}, {background} # card
STR {strength}, DEX {dexterity}, CON {constitution}, INT {intelligence}, WIS {wisdom}, CHA {charisma} # card
Once broke out of a cell. Still owes a frog a favour. # card
Your sheet is ready. Bring it to the table. # shot: wide # sheet
-> END

// The highest score, leaving out one role so the stranger has a second guess.
=== function best_role(skip) ===
~ temp top = -1
~ temp found = ""
{ skip != "Fighter" and might > top:
    ~ top = might
    ~ found = "Fighter"
}
{ skip != "Rogue" and cunning > top:
    ~ top = cunning
    ~ found = "Rogue"
}
{ skip != "Wizard" and lore > top:
    ~ top = lore
    ~ found = "Wizard"
}
{ skip != "Cleric" and faith > top:
    ~ top = faith
    ~ found = "Cleric"
}
{ skip != "Ranger" and wild > top:
    ~ top = wild
    ~ found = "Ranger"
}
~ return found

=== function calling(role) ===
{ role:
- "Fighter": You're the one who stands in the doorway while the others run. A fighter.
- "Rogue": You were three moves ahead of me until you decided not to be. A rogue.
- "Wizard": You'd open the cursed box to see how the curse was spelled. A wizard.
- "Cleric": Something looks out for you, and you look out for everyone else. A cleric.
- "Ranger": You trust the dark between the trees more than the light in here. A ranger.
}

=== function calling_short(role) ===
{ role:
- "Fighter": I'm the one they hide behind.
- "Rogue": Check your pockets.
- "Wizard": I read the fine print of the universe.
- "Cleric": I serve something bigger.
- "Ranger": I belong out there.
}
