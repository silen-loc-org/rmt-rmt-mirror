// Scheduler: a PriorityQueue with a Comparator lambda, Pair and Triple chains, and `check` on invariants.
import java.util.PriorityQueue

data class Job(val name: String, val priority: Int, val cost: Int)

class Scheduler(private val budget: Int) {
    private val queue = PriorityQueue<Job>(compareBy<Job> { -it.priority }.thenBy { it.name })
    private val done = mutableListOf<Job>()
    private var spent = 0

    fun submit(vararg jobs: Job): Scheduler {
        for (j in jobs) queue.offer(j)
        return this
    }

    fun drain(): List<String> {
        val log = ArrayList<String>()
        while (queue.isNotEmpty()) {
            val job = queue.poll()
            if (spent + job.cost > budget) {
                log += "skip ${job.name}"
                continue
            }
            spent += job.cost
            done += job
            log += "run ${job.name}"
        }
        check(spent <= budget) { "overspent: $spent > $budget" }
        return log
    }

    fun spent(): Int = spent

    fun completed(): List<Job> = done
}

fun summarize(jobs: List<Job>): Triple<Int, Int, String> {
    val cost = jobs.sumOf { it.cost }
    val top = jobs.maxByOrNull { it.priority }?.name ?: "none"
    return Triple(jobs.size, cost, top)
}

fun pairwise(jobs: List<Job>): List<Pair<String, String>> =
    jobs.zipWithNext { a, b -> a.name to b.name }

fun main() {
    val s = Scheduler(20)
        .submit(
            Job("backup", 2, 8),
            Job("email", 5, 3),
            Job("index", 5, 7),
            Job("report", 1, 4),
            Job("cleanup", 3, 9),
        )
    val log = s.drain()
    log.forEach(::println)
    println("spent=${s.spent()}")

    val (count, cost, top) = summarize(s.completed())
    println("count=$count cost=$cost top=$top")
    println(pairwise(s.completed()))
    println(s.completed().map { it.name }.sorted())

    val pq = PriorityQueue<Int>(reverseOrder())
    pq.addAll(listOf(4, 9, 1, 7))
    val drained = mutableListOf<Int>()
    while (pq.isNotEmpty()) drained += pq.poll()
    println(drained)

    val minHeap = PriorityQueue(listOf("pear", "apple", "fig"))
    println(minHeap.poll())
    println(minHeap.peek())
    println(minHeap.size)

    val tiny = Scheduler(5).submit(Job("a", 1, 3), Job("b", 2, 3))
    println(tiny.drain())
    println(tiny.completed().map { it.priority })
    val result = runCatching { Scheduler(-1).submit(Job("c", 1, 0)).drain() }
    println(result.isSuccess)
    val empty = summarize(emptyList())
    println(empty)
    println(Job("x", 1, 1) == Job("x", 1, 1))
    println(Job("x", 1, 1).copy(cost = 2).cost)
}
