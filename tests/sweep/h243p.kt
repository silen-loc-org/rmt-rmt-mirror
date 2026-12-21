import java.util.TreeMap
import java.util.PriorityQueue

class Inventory {
    private val stock = TreeMap<String, Int>()
    private val listeners = mutableListOf<(String, Int) -> Unit>()

    fun onChange(l: (String, Int) -> Unit) {
        listeners.add(l)
    }

    fun add(item: String, qty: Int) {
        val now = (stock[item] ?: 0) + qty
        stock[item] = now
        notify(item, now)
    }

    fun take(item: String, qty: Int): Int {
        val have = stock.getOrDefault(item, 0)
        val taken = minOf(have, qty)
        if (taken > 0) {
            stock[item] = have - taken
            notify(item, have - taken)
        }
        return taken
    }

    private fun notify(item: String, now: Int) {
        listeners.forEach { it(item, now) }
    }

    fun snapshot(): Map<String, Int> = stock.toMap()
    fun firstKey(): String? = if (stock.isEmpty()) null else stock.firstKey()
}

data class Task(val priority: Int, val name: String)

fun schedule(tasks: List<Task>): List<String> {
    val pq = PriorityQueue<Task>(compareBy<Task>({ -it.priority }, { it.name }))
    pq.addAll(tasks)
    val order = ArrayList<String>()
    while (pq.isNotEmpty()) order.add(pq.poll().name)
    return order
}

class Timeline(private val events: MutableList<Pair<Int, String>> = mutableListOf()) {
    fun at(t: Int, what: String): Timeline {
        events.add(t to what)
        return this
    }
    fun render(): String = events
        .sortedWith(compareBy({ it.first }, { it.second }))
        .joinToString(" | ") { "${it.first}:${it.second}" }
}

fun main() {
    val inv = Inventory()
    val log = mutableListOf<String>()
    inv.onChange { item, now -> log.add("$item=$now") }
    var changes = 0
    inv.onChange { _, _ -> changes++ }

    inv.add("bolt", 10)
    inv.add("nut", 4)
    println(inv.take("bolt", 3))
    println(inv.take("gear", 1))
    inv.add("bolt", 1)
    println(inv.snapshot())
    println(inv.firstKey())
    println(log)
    println("changes=$changes")

    println(schedule(listOf(Task(1, "low"), Task(5, "b"), Task(5, "a"), Task(3, "mid"))))

    val tl = Timeline().at(5, "wake").at(1, "boot").at(5, "coffee")
    println(tl.render())

    val tree = TreeMap<Int, String>()
    for (i in listOf(30, 10, 20)) tree[i] = "v$i"
    println(tree.firstEntry().value + " " + tree.lastKey())
    println(tree.headMap(25).keys)
    println(tree.ceilingKey(15))
    println(tree.descendingMap().values.toList())

    val pq = PriorityQueue<Int>(reverseOrder())
    pq.addAll(listOf(4, 1, 9, 7))
    val top = mutableListOf<Int>()
    repeat(2) { top.add(pq.poll()) }
    println(top to pq.size)
}
