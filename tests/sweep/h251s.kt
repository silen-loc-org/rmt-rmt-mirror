import java.util.TreeMap

data class Job(val id: Int, val label: String, val weight: Int)

class JobQueue {
    private val byPriority = TreeMap<Int, MutableList<Job>>(Comparator.reverseOrder())
    private var nextId = 1
    private var size = 0

    fun enqueue(label: String, priority: Int, weight: Int = 1): Int {
        val job = Job(nextId++, label, weight)
        byPriority.getOrPut(priority) { mutableListOf() }.add(job)
        size++
        return job.id
    }

    fun dequeue(): Job? {
        val top = byPriority.firstEntry() ?: return null
        val jobs = top.value
        val job = jobs.removeAt(0)
        if (jobs.isEmpty()) byPriority.remove(top.key)
        size--
        return job
    }

    fun cancelBelow(priority: Int): List<Job> {
        val tail = byPriority.headMap(priority, false)
        val removed = tail.values.flatten()
        size -= removed.size
        tail.clear()
        return removed
    }

    fun peekLevels(): List<Pair<Int, Int>> = byPriority.map { (p, js) -> p to js.size }

    fun size(): Int = size
}

fun main() {
    val q = JobQueue()
    q.enqueue("compile", 5, 3)
    q.enqueue("lint", 2)
    q.enqueue("test", 5, 4)
    q.enqueue("docs", 1)
    q.enqueue("deploy", 9, 2)
    q.enqueue("bench", 2, 6)
    println("levels=${q.peekLevels()} size=${q.size()}")

    val first = q.dequeue()
    println("first=$first")
    println("levels=${q.peekLevels()}")
    println("cancelled=${q.cancelBelow(3).map { it.label }}")
    println("size=${q.size()} levels=${q.peekLevels()}")

    val order = generateSequence { q.dequeue() }.toList()
    println(order.map { it.label })
    println(q.dequeue())

    val index = TreeMap<String, Int>()
    for ((i, w) in "the quick brown fox jumps over the lazy dog".split(' ').withIndex()) {
        index[w] = index.getOrDefault(w, 0) + i
    }
    println(index)
    println("first=${index.firstKey()} last=${index.lastKey()}")
    println(index.ceilingKey("p"))
    println(index.floorEntry("m"))
    println(index.descendingMap().keys.take(3))
    println(index.subMap("d", "p").keys)
    println(index.tailMap("quick", true).size)
    val pollMe = TreeMap(mapOf(3 to "c", 1 to "a", 2 to "b"))
    println(pollMe.pollFirstEntry())
    println(pollMe.pollLastEntry().value + pollMe.size)
    println(pollMe)
}
