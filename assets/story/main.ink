// Session zero, told over a tankard.
// The answers quietly score five kinds of hero. verdict.ink turns the scores into a character.
INCLUDE verdict.ink

VAR might = 0
VAR cunning = 0
VAR lore = 0
VAR faith = 0
VAR wild = 0

VAR species = "Human"
VAR background = "Soldier"

// These go on the character sheet, so the app relies on their names. `# review` reads them, applies
// the rules, lets the reader make changes, and writes the final scores back.
VAR system = "dnd5e"
VAR hero_name = ""
VAR class = ""
VAR strength = 10
VAR dexterity = 10
VAR constitution = 10
VAR intelligence = 10
VAR wisdom = 10
VAR charisma = 10
VAR personality = ""
VAR ideal = ""
VAR bond = "A talking frog let me pass when I needed it. I owe it a favour."
VAR flaw = ""
VAR charge = ""
VAR escape = ""
VAR childhood = ""

-> tavern

=== tavern ===
# scene: tavern
# enter: stranger seat
The Drowned Rat. Rain on the shutters, smoke in the rafters, and one empty chair.
You cross the room to claim it. # enter: hero door # move: hero table 2.2
stranger: "Sit. I bought you a drink before you walked in, which should worry you more than it does." # shot: close
stranger: "There is a paper bag on your head. It is smiling at me."
stranger: "No, leave it on. We all have our reasons. Just tell me what's under it."
*   [A human face, mostly scars and optimism]
    ~ species = "Human"
*   [Pointed ears, and older eyes than you'd like]
    ~ species = "High Elf"
*   [A magnificent beard, or the makings of one]
    ~ species = "Hill Dwarf"
*   [You have to climb onto the chair first]
    ~ species = "Lightfoot Halfling"
-   stranger: "Hm. Taller in the stories, and nobody mentioned the bag." # pose: stranger amused
You lift the bag an inch and drink. It is terrible. You drink again. # shot: hero # play: hero drink # wait: 1.5
stranger: "I know a little about you already. I know about the cell, for instance." # shot: close # pose: stranger idle
-> cell

=== cell ===
# scene: cell
# enter: hero bench
Three winters ago. Four stone walls, and a smell you never quite lost.
guard: "On your feet! And wipe that smile off your... your bag." # enter: guard door # move: guard centre 1.6 # shot: close
guard: "Let's have the charge, then, in your own words."
*   ["I hit a man. He had friends. I hit them too."]
    ~ might += 2
    ~ charge = "for hitting a man, and then his friends"
    ~ personality = "I finish fights. I rarely start them. Rarely."
    guard: "Eleven of them. I had to borrow a second page."
*   ["You'll find I was never there."]
    ~ cunning += 2
    ~ charge = "for a theft nobody could prove"
    ~ personality = "I always know where the exits are, and who else is looking at them."
    guard: "Funny. That's my signature on your alibi." # pose: guard smug
*   ["Reading. In the wrong library."]
    ~ lore += 2
    ~ charge = "for reading the wrong book in the wrong library"
    ~ personality = "I ask questions most people would leave alone."
    guard: "The book bit the librarian, sunshine."
*   ["I healed someone your captain wanted dead."]
    ~ faith += 2
    ~ charge = "for healing someone the captain wanted dead"
    ~ personality = "I help whoever is hurt first, and ask whose side they are on later."
    guard: "He's very well, thank you. Sends his love. Still illegal."
*   ["I slept under the king's trees."]
    ~ wild += 2
    ~ charge = "for sleeping under the king's trees"
    ~ personality = "I sleep badly under a roof and well under a tree."
    guard: "And a wolf slept on you. We had to arrest it as well."
-   guard: "You'll hang at dawn, you will!" # play: guard shout # fx: shake
He stamps off, very pleased with himself. By dawn, though, the cell was empty. # exit: guard out 1.6 # shot: wide
How did you get out?
*   [Straight through the door]
    ~ might += 2
    ~ escape = "through the door, without opening it"
    It opened outwards. Then it opened flat. # play: hero swing # wait: 0.5 # fx: shake
*   [With a spoon, a hairpin and a borrowed voice]
    ~ cunning += 2
    ~ escape = "wearing the sergeant's spare helmet"
    You put the sergeant's own spare helmet on over the bag, walked out, and returned his salute.
*   [You had spotted the flaw in the lock's design]
    ~ lore += 2
    ~ escape = "by way of a flaw in the lock"
    Page forty of a very dull book. It paid for itself that night.
*   [You prayed, and something answered]
    ~ faith += 2
    ~ escape = "when the lock rusted away overnight"
    The lock wept rust until there was no lock. # fx: flash
*   [The rats showed you the way]
    ~ wild += 2
    ~ escape = "by following the rats"
    You still leave cheese out for them. A promise is a promise.
-   You ran until the road gave up and the trees began. # move: hero out 1.8 # wait: 1.4
-> woods

=== woods ===
# scene: woods
# enter: frog log
# enter: hero path
# move: hero clearing 2.2
Midnight, or near it. Something on a log was watching you.
frog: "Rrrrrp." # play: frog croak # shot: close # wait: 0.6
frog: "Yes, I talk. No, I am not a prince. Everyone asks. It's hurtful." # pose: frog unimpressed
frog: "You have a bag on your head. I am not going to ask. See how nice that is?"
frog: "You run like someone taught you to. Who raised you?" # pose: frog idle
*   [An army camp, one march to the next]
    ~ background = "Soldier"
    ~ childhood = "in an army camp, one march to the next"
*   [The back alleys, and whoever was hiring]
    ~ background = "Criminal"
    ~ childhood = "in the back alleys, by whoever was hiring"
*   [Old books, and older librarians]
    ~ background = "Sage"
    ~ childhood = "among old books and older librarians"
*   [A temple that left its kitchen door open]
    ~ background = "Acolyte"
    ~ childhood = "in a temple that left its kitchen door open"
-   frog: "That explains the boots."
frog: "One question, then you may pass. There is a heron. It has my cousin. What do you do?" # shot: low
*   [Charge the heron]
    ~ might += 2
    ~ ideal = "Courage. Someone has to go first."
    You show the frog exactly what you'd do. # play: hero swing # wait: 0.7
    frog: "Ah. Subtle."
*   [Sell the heron a better cousin]
    ~ cunning += 2
    ~ ideal = "Freedom. There is always a deal nobody has thought of."
    frog: "I have several I could spare, actually."
*   [Ask why herons fear their own reflections]
    ~ lore += 2
    ~ ideal = "Knowledge. The right question beats the sharpest sword."
    frog: "...Do they? They DO. Oh, this changes everything."
*   [Stand between them and refuse to move]
    ~ faith += 2
    ~ ideal = "Protection. Nobody gets eaten on my watch."
    frog: "It would eat you too." The frog thinks about that for some time.
*   [Ask the heron what it needs]
    ~ wild += 2
    ~ ideal = "Balance. Even the heron has its reasons."
    frog: "Nobody has ever asked the heron."
-   frog: "Go on, then. Someone is keeping a chair for you." # play: frog croak
-> verdict
