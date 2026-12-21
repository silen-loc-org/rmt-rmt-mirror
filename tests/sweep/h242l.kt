inline fun <reified T> filterType(items: List<Any>): List<T> {
    val out = mutableListOf<T>()
    for (x in items) {
        if (x is T) out.add(x)
    }
    return out
}

inline fun <T> measure(label: String, block: () -> T): T {
    val result = block()
    println("$label done")
    return result
}

inline fun guarded(crossinline action: () -> Unit): Runnable = Runnable { action() }

fun findPair(grid: List<List<Int>>, target: Int): Pair<Int, Int>? {
    var found: Pair<Int, Int>? = null
    outer@ for (r in grid.indices) {
        for (c in grid[r].indices) {
            if (grid[r][c] == target) {
                found = r to c
                break@outer
            }
        }
    }
    return found
}

fun firstNegative(rows: List<List<Int>>): String {
    rows.forEach { row ->
        row.forEach { v ->
            if (v < 0) return "neg $v"
        }
    }
    return "none"
}

fun oddsOnly(values: List<Int>): List<Int> {
    val out = mutableListOf<Int>()
    values.forEach { v ->
        if (v % 2 == 0) return@forEach
        out += v
    }
    return out
}

class Task(val name: String, val cost: Int)

fun runTasks(tasks: List<Task>, budget: Int): List<String> {
    val done = mutableListOf<String>()
    var left = budget
    tasks.forEach { t ->
        if (t.cost > left) return done
        left -= t.cost
        done += t.name
    }
    return done
}

fun main() {
    val mixed: List<Any> = listOf(1, "two", 3, "four", 5.0, 6)
    println(filterType<Int>(mixed))
    println(filterType<String>(mixed))
    println(filterType<Double>(mixed))

    val total = measure("sum") { mixed.filterIsInstance<Int>().sum() }
    println("total=$total")

    var hits = 0
    val r = guarded { hits++ }
    r.run()
    r.run()
    println("hits=$hits")

    val grid = listOf(listOf(1, 2, 3), listOf(4, 5, 6), listOf(7, 8, 9))
    println(findPair(grid, 5))
    println(findPair(grid, 10))
    println(firstNegative(listOf(listOf(1, 2), listOf(3, -4, -5))))
    println(firstNegative(listOf(listOf(1))))
    println(oddsOnly((1..9).toList()))
    println(runTasks(listOf(Task("a", 3), Task("b", 4), Task("c", 9), Task("d", 1)), 10))
}
