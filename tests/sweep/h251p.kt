enum class Dir { NORTH, EAST, SOUTH, WEST;
    fun turnRight(): Dir = entries[(ordinal + 1) % entries.size]
    fun turnLeft(): Dir = entries[(ordinal + entries.size - 1) % entries.size]
}

data class Command(val verb: String, val noun: String?)

class Room(val name: String, val description: String) {
    val exits = mutableMapOf<Dir, Room>()
    val items = mutableSetOf<String>()
}

class Game(start: Room) {
    var here: Room = start
        private set
    var facing: Dir = Dir.NORTH
    val inventory = sortedSetOf<String>()
    var moves = 0
        private set

    fun parse(line: String): Command? {
        val words = line.trim().lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (words.isEmpty()) return null
        val verb = ALIASES[words[0]] ?: words[0]
        val noun = if (words.size > 1) words.drop(1).joinToString(" ") else null
        return Command(verb, noun)
    }

    fun execute(cmd: Command): String {
        return when (cmd.verb) {
            "go" -> {
                val dir = cmd.noun?.let { parseDir(it) } ?: return "go where?"
                val next = here.exits[dir] ?: return "no exit ${dir.name.lowercase()}"
                here = next
                moves++
                "you enter ${here.name}: ${here.description}"
            }
            "take" -> {
                val item = cmd.noun ?: return "take what?"
                if (here.items.remove(item)) {
                    inventory += item
                    "taken $item"
                } else "no $item here"
            }
            "drop" -> {
                val item = cmd.noun
                when {
                    item == null -> "drop what?"
                    item !in inventory -> "you have no $item"
                    else -> {
                        inventory.remove(item)
                        here.items.add(item)
                        "dropped $item"
                    }
                }
            }
            "turn" -> {
                facing = when (cmd.noun) {
                    "left" -> facing.turnLeft()
                    "right" -> facing.turnRight()
                    else -> facing
                }
                "facing ${facing.name.lowercase()}"
            }
            "look" -> "${here.name}: items=${here.items.sorted()} exits=${here.exits.keys.map { it.name[0] }}"
            "inv" -> if (inventory.isEmpty()) "empty-handed" else "carrying ${inventory.joinToString()}"
            else -> "unknown verb '${cmd.verb}'"
        }
    }

    private fun parseDir(word: String): Dir? = when (word) {
        "n", "north" -> Dir.NORTH
        "e", "east" -> Dir.EAST
        "s", "south" -> Dir.SOUTH
        "w", "west" -> Dir.WEST
        else -> null
    }

    companion object {
        val ALIASES = mapOf("g" to "go", "t" to "take", "l" to "look", "i" to "inv")
    }
}

fun main() {
    val hall = Room("hall", "a long hall")
    val kitchen = Room("kitchen", "smells of bread")
    val cellar = Room("cellar", "damp and dark")
    hall.exits[Dir.EAST] = kitchen
    kitchen.exits[Dir.WEST] = hall
    kitchen.exits[Dir.SOUTH] = cellar
    cellar.exits[Dir.NORTH] = kitchen
    hall.items += "lamp"
    kitchen.items += setOf("bread", "knife")
    cellar.items.add("wine")

    val game = Game(hall)
    val script = listOf(
        "look", "g e", "t bread", "t bread", "go south", "g n", "drop bread",
        "turn right", "turn right", "go north", "i", "take", "dance", "", "  LOOK  ",
        "go w", "go w", "turn left", "go east",
    )
    for (line in script) {
        val cmd = game.parse(line)
        if (cmd == null) {
            println("(nothing)")
            continue
        }
        println("> ${cmd.verb}${cmd.noun?.let { " [$it]" } ?: ""}: ${game.execute(cmd)}")
    }
    println("moves=${game.moves} here=${game.here.name} facing=${game.facing}")
    println("inventory=${game.inventory}")
}
