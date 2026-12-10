// Text adventure map: a graph of rooms with object singletons, a Map of lists, and a labelled loop with break and continue.
object World {
    private val exits = linkedMapOf(
        "hall" to mapOf("north" to "library", "east" to "kitchen"),
        "library" to mapOf("south" to "hall"),
        "kitchen" to mapOf("west" to "hall", "down" to "cellar"),
        "cellar" to mapOf("up" to "kitchen"),
    )
    var visits = 0
        private set

    fun exitsOf(room: String): Map<String, String> = exits[room].orEmpty()

    fun move(from: String, dir: String): String? {
        val to = exitsOf(from)[dir] ?: return null
        visits++
        return to
    }

    fun rooms(): List<String> = exits.keys.toList()
}

class Player(var room: String) {
    val inventory = mutableListOf<String>()
    private val path = mutableListOf(room)

    fun go(dir: String): Boolean {
        val next = World.move(room, dir) ?: return false
        room = next
        path += next
        return true
    }

    fun pathText(): String = path.joinToString(" -> ")
}

object Items {
    private val table = mapOf("hall" to "lamp", "library" to "book", "cellar" to "wine")

    fun pick(room: String): String? = table[room]
}

fun bfsDistance(start: String, goal: String): Int? {
    val dist = HashMap<String, Int>()
    val queue = ArrayDeque<String>()
    dist[start] = 0
    queue.addLast(start)
    while (queue.isNotEmpty()) {
        val r = queue.removeFirst()
        if (r == goal) return dist.getValue(r)
        for (n in World.exitsOf(r).values) {
            if (n !in dist) {
                dist[n] = dist.getValue(r) + 1
                queue.addLast(n)
            }
        }
    }
    return null
}

fun main() {
    val p = Player("hall")
    val script = listOf("north", "south", "east", "down", "up", "west", "west", "north")
    var moved = 0
    script@ for (cmd in script) {
        if (cmd == "west" && p.room == "hall") continue@script
        for (room in World.rooms()) {
            if (room == "cellar" && cmd == "north") break@script
        }
        if (p.go(cmd)) {
            moved++
            Items.pick(p.room)?.let { p.inventory += it }
        } else {
            println("no exit $cmd from ${p.room}")
        }
    }
    println("moved=$moved at=${p.room} visits=${World.visits}")
    println(p.pathText())
    println(p.inventory)
    println(World.rooms().map { it.length })
    println(World.exitsOf("kitchen").keys.sorted())
    println(World.exitsOf("nowhere").isEmpty())
    println(bfsDistance("cellar", "library"))
    println(bfsDistance("library", "cellar"))
    println(bfsDistance("hall", "hall"))
    println(bfsDistance("hall", "attic"))

    var found = ""
    search@ for (r in World.rooms()) {
        for (d in World.exitsOf(r).keys) {
            if (d == "down") {
                found = "$r:$d"
                break@search
            }
        }
    }
    println(found)
    println(World.visits)
}
