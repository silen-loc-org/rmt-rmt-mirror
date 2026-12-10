// A scheduler simulation with a sealed event hierarchy: a priority queue kept in a sorted list, a
// generic Queue class with bounded type parameter, when over sealed events, and a Clock as an object.
sealed class SimEvent(val at: Int) {
    class Arrive(at: Int, val job: String, val work: Int) : SimEvent(at)
    class Finish(at: Int, val job: String) : SimEvent(at)
    class Tick(at: Int) : SimEvent(at)

    override fun toString(): String = when (this) {
        is Arrive -> "arrive($job@$at,w=$work)"
        is Finish -> "finish($job@$at)"
        is Tick -> "tick@$at"
    }
}

object Clock {
    var now: Int = 0
        private set
    private val ticks = mutableListOf<Int>()

    fun advance(to: Int) {
        require(to >= now) { "time goes back: $to < $now" }
        ticks.add(to - now)
        now = to
    }

    fun history(): List<Int> = ticks.toList()
}

class SortedQueue<T : Comparable<T>> {
    private val items = ArrayList<T>()

    fun push(x: T) {
        var i = items.size
        while (i > 0 && items[i - 1] > x) i--
        items.add(i, x)
    }

    fun pop(): T? = if (items.isEmpty()) null else items.removeAt(0)

    fun peek(): T? = items.firstOrNull()

    val size: Int get() = items.size

    override fun toString(): String = items.joinToString(prefix = "Q(", postfix = ")")
}

data class Pending(val at: Int, val job: String) : Comparable<Pending> {
    override fun compareTo(other: Pending): Int {
        val byTime = at.compareTo(other.at)
        return if (byTime != 0) byTime else job.compareTo(other.job)
    }
}

class Simulator(private val workers: Int) {
    private val queue = SortedQueue<Pending>()
    private val waiting = ArrayDeque<SimEvent.Arrive>()
    private var busy = 0
    val log = StringBuilder()

    fun run(events: List<SimEvent>): Int {
        for (e in events.sortedBy { it.at }) {
            Clock.advance(e.at)
            when (e) {
                is SimEvent.Arrive -> {
                    if (busy < workers) start(e) else waiting.addLast(e)
                }
                is SimEvent.Finish -> {
                    busy--
                    log.append("done ${e.job};")
                    waiting.removeFirstOrNull()?.let { start(it) }
                }
                is SimEvent.Tick -> log.append("t${e.at};")
            }
            while (queue.size > 0 && queue.peek()!!.at <= Clock.now) {
                val p = queue.pop()!!
                log.append("pop ${p.job};")
            }
        }
        return busy
    }

    private fun start(e: SimEvent.Arrive) {
        busy++
        log.append("start ${e.job};")
        queue.push(Pending(Clock.now + e.work, e.job))
    }

    fun pending(): String = queue.toString()
}

fun main() {
    val events = listOf(
        SimEvent.Arrive(0, "a", 4),
        SimEvent.Arrive(1, "b", 2),
        SimEvent.Arrive(1, "c", 6),
        SimEvent.Tick(3),
        SimEvent.Arrive(3, "d", 1),
        SimEvent.Finish(4, "a"),
        SimEvent.Tick(5),
    )
    println(events)
    val sim = Simulator(workers = 2)
    val busy = sim.run(events)
    println(sim.log)
    println("busy=$busy now=${Clock.now}")
    println(Clock.history())
    println(sim.pending())
    val q = SortedQueue<Pending>()
    listOf(Pending(5, "x"), Pending(2, "z"), Pending(2, "y")).forEach { q.push(it) }
    println(q)
    println(q.pop())
    println(q.size)
    try {
        Clock.advance(1)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
}
