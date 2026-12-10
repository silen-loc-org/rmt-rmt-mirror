// A task scheduler: a data class with a comparator built from compareBy and thenBy, sortedWith, a
// tailrec helper, a tiny dependency resolver over a Map, and a companion object with constants.
data class Task(val name: String, val priority: Int, val cost: Int, val deps: List<String> = emptyList()) {
    companion object {
        const val MAX_PRIORITY = 9
        val ORDER: Comparator<Task> = compareBy<Task> { -it.priority }.thenBy { it.cost }.thenBy { it.name }

        fun of(spec: String): Task {
            val parts = spec.split(':')
            val deps = if (parts.size > 3) parts[3].split(',') else emptyList()
            return Task(parts[0], parts[1].toInt(), parts[2].toInt(), deps)
        }
    }
}

tailrec fun gcd(a: Int, b: Int): Int = if (b == 0) a else gcd(b, a % b)

tailrec fun digitsSum(n: Long, acc: Int = 0): Int =
    if (n < 10) acc + n.toInt() else digitsSum(n / 10, acc + (n % 10).toInt())

class Scheduler(tasks: List<Task>) {
    private val byName = LinkedHashMap<String, Task>()

    init {
        for (t in tasks) byName[t.name] = t
    }

    fun order(): List<Task> {
        val done = LinkedHashSet<String>()
        val result = ArrayList<Task>()
        fun visit(t: Task, path: List<String>) {
            if (t.name in done) return
            require(t.name !in path) { "cycle: ${path + t.name}" }
            for (d in t.deps.sorted()) {
                val dep = byName[d] ?: throw IllegalStateException("missing $d for ${t.name}")
                visit(dep, path + t.name)
            }
            done.add(t.name)
            result.add(t)
        }
        for (t in byName.values.sortedWith(Task.ORDER)) visit(t, emptyList())
        return result
    }

    fun budget(limit: Int): Pair<List<String>, Int> {
        var spent = 0
        val picked = mutableListOf<String>()
        for (t in order()) {
            if (spent + t.cost <= limit) {
                spent += t.cost
                picked += t.name
            }
        }
        return picked to spent
    }
}

fun main() {
    val specs = listOf(
        "build:5:4:fetch", "fetch:2:3", "test:7:6:build,lint", "lint:7:1",
        "deploy:9:2:test", "docs:1:8", "notify:9:1:deploy",
    )
    val tasks = specs.map { Task.of(it) }
    println(tasks.sortedWith(Task.ORDER).map { it.name })
    val s = Scheduler(tasks)
    println(s.order().map { it.name })
    println(s.budget(12))
    println(s.budget(100).second)
    try {
        Scheduler(listOf(Task("a", 1, 1, listOf("b")), Task("b", 1, 1, listOf("a")))).order()
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    try {
        Scheduler(listOf(Task("c", 1, 1, listOf("zz")))).order()
    } catch (e: IllegalStateException) {
        println(e.message)
    }
    println(gcd(1071, 462))
    println(gcd(17, 5))
    println(digitsSum(9_876_543_210L))
    println(digitsSum(7))
    println(Task.MAX_PRIORITY - tasks.maxOf { it.priority })
    println(tasks.minWith(Task.ORDER))
    println(tasks.groupBy { it.priority }.mapValues { (_, v) -> v.sumOf { it.cost } }.toSortedMap())
}
