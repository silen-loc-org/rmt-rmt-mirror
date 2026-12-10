// A text adventure: an object singleton with mutable state, a room graph in a Map, commands parsed
// with split and when, local functions that mutate captured variables, and a vararg helper.
data class Room(val name: String, val exits: Map<String, String>, val items: MutableList<String>)

object World {
    val rooms: Map<String, Room> = linkedMapOf(
        "hall" to Room("hall", mapOf("north" to "library", "east" to "kitchen"), mutableListOf("lamp")),
        "library" to Room("library", mapOf("south" to "hall"), mutableListOf("book", "key")),
        "kitchen" to Room("kitchen", mapOf("west" to "hall"), mutableListOf()),
    )
    var here: String = "hall"
    var moves = 0
    val bag = mutableListOf<String>()

    fun room(): Room = rooms.getValue(here)
}

sealed class Outcome {
    data class Moved(val to: String) : Outcome()
    data class Took(val item: String) : Outcome()
    data class Blocked(val reason: String) : Outcome()
    object Idle : Outcome()
}

fun say(vararg parts: Any?): String = parts.joinToString(" ") { it.toString() }

fun act(line: String): Outcome {
    val words = line.trim().split(' ').filter { it.isNotEmpty() }
    if (words.isEmpty()) return Outcome.Idle
    val verb = words[0]
    val noun = words.getOrNull(1).orEmpty()
    return when (verb) {
        "go" -> {
            val target = World.room().exits[noun]
            if (target == null) {
                Outcome.Blocked("no exit $noun")
            } else {
                World.here = target
                World.moves++
                Outcome.Moved(target)
            }
        }
        "take" -> {
            val items = World.room().items
            if (noun in items) {
                items.remove(noun)
                World.bag.add(noun)
                Outcome.Took(noun)
            } else {
                Outcome.Blocked("no $noun here")
            }
        }
        "look" -> Outcome.Idle
        else -> Outcome.Blocked("unknown $verb")
    }
}

fun main() {
    val script = "look\ntake lamp\ngo north\ntake key\ntake sword\ngo west\ngo south\n  \ngo east\ndance\ngo west\ntake book"
    var taken = 0
    var blocked = 0
    fun tally(o: Outcome) {
        when (o) {
            is Outcome.Took -> taken++
            is Outcome.Blocked -> blocked++
            else -> Unit
        }
    }
    for (line in script.lines()) {
        val o = act(line)
        tally(o)
        val text = when (o) {
            is Outcome.Moved -> say("now in", o.to, "moves", World.moves)
            is Outcome.Took -> say("took", o.item)
            is Outcome.Blocked -> say("blocked:", o.reason)
            Outcome.Idle -> say("(nothing)")
        }
        println("${line.padEnd(10)}| $text")
    }
    println("taken=$taken blocked=$blocked bag=${World.bag}")
    println("here=${World.here} items=${World.room().items}")
    for ((name, room) in World.rooms) {
        println("$name exits=${room.exits.keys.sorted()} items=${room.items.size}")
    }
    println(say(1, null, 'c', 2.5, true))
    println(say())
    println((Outcome.Moved("x") == Outcome.Moved("x")) to (Outcome.Idle === Outcome.Idle))
}
