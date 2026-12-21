import java.util.PriorityQueue

data class Task(val priority: Int, val name: String, val cost: Int) : Comparable<Task> {
    override fun compareTo(other: Task): Int {
        val byPriority = other.priority.compareTo(priority)
        if (byPriority != 0) return byPriority
        return name.compareTo(other.name)
    }
}

class Scheduler(private val budget: Int) {
    private val queue = PriorityQueue<Task>()
    private val done = mutableListOf<Task>()
    private var spent = 0

    fun submit(vararg tasks: Task): Scheduler {
        for (t in tasks) queue.add(t)
        return this
    }

    fun runAll(): List<String> {
        val log = mutableListOf<String>()
        while (queue.isNotEmpty()) {
            val next = queue.peek()
            if (spent + next.cost > budget) {
                log += "stop before ${next.name} (spent=$spent)"
                break
            }
            queue.poll()
            spent += next.cost
            done += next
            log += "run ${next.name} p=${next.priority}"
        }
        return log
    }

    fun deferred(): List<String> = queue.sorted().map { it.name }
    fun completed(): List<Task> = done
    val spentSoFar: Int get() = spent
}

data class Slot(val start: Int, val end: Int) : Comparable<Slot> {
    init {
        require(end > start) { "empty slot $start..$end" }
    }
    override fun compareTo(other: Slot): Int = compareValuesBy(this, other, Slot::start, Slot::end)
    fun overlaps(o: Slot): Boolean = start < o.end && o.start < end
}

fun packSlots(requests: List<Slot>): List<Slot> {
    val chosen = mutableListOf<Slot>()
    for (r in requests.sorted()) {
        if (chosen.none { it.overlaps(r) }) chosen += r
    }
    return chosen
}

fun main() {
    val tasks = listOf(
        Task(2, "backup", 30),
        Task(5, "deploy", 40),
        Task(5, "alert", 10),
        Task(1, "cleanup", 5),
        Task(3, "report", 25),
        Task(5, "hotfix", 15),
    )
    val s = Scheduler(70).submit(*tasks.toTypedArray())
    s.runAll().forEach(::println)
    println("spent=${s.spentSoFar} done=${s.completed().map { it.name }}")
    println("deferred=${s.deferred()}")

    val sorted = tasks.sorted()
    println(sorted.map { "${it.priority}:${it.name}" })
    println(tasks.maxOrNull()?.name)
    println(tasks.minWithOrNull(compareBy<Task> { it.cost }.thenBy { it.name })?.name)

    val slots = listOf(Slot(9, 10), Slot(8, 12), Slot(10, 11), Slot(12, 13), Slot(0, 3), Slot(2, 5))
    println(packSlots(slots))
    println(Slot(1, 2) < Slot(1, 3))
    try {
        Slot(4, 4)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    val byCost = PriorityQueue<Task>(compareBy { it.cost })
    tasks.forEach { byCost.add(it) }
    val order = buildList {
        while (byCost.isNotEmpty()) add(byCost.poll().name)
    }
    println(order)
    println(tasks.sortedWith(compareBy({ -it.priority }, { it.cost })).take(3).map { it.name })
}
